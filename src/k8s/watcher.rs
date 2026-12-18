use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use futures::StreamExt;
use k8s_openapi::NamespaceResourceScope;
use k8s_openapi::api::apps::v1::{DaemonSet, Deployment, StatefulSet};
use k8s_openapi::api::certificates::v1::CertificateSigningRequest;
use k8s_openapi::api::core::v1::{
    Event, Namespace, Node, PersistentVolume, PersistentVolumeClaim, Secret, Service,
};
use k8s_openapi::api::storage::v1::{CSIDriver, StorageClass, VolumeAttachment};
use kube::runtime::watcher::{
    Config as WatchConfig, Error as WatchError, Event as WatchEvent, watcher,
};
use kube::{Api, Client, Resource};
use serde::de::DeserializeOwned;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;

use super::certman::{
    CmCertificate, CmCertificateRequest, CmChallenge, CmClusterIssuer, CmIssuer, CmOrder,
};
use super::convert;
use crate::model::K8sMsg;

pub fn spawn_all(
    client: Client,
    namespace: &str,
    tx: mpsc::Sender<K8sMsg>,
    session: CancellationToken,
) {
    spawn_watch(
        scoped(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::pod_item,
        convert::pod_msg,
    );
    spawn_watch(
        scoped::<Deployment>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::deployment_item,
        convert::workload_msg("Deploy".to_string()),
    );
    spawn_watch(
        scoped::<StatefulSet>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::stateful_item,
        convert::workload_msg("StatefulSet".to_string()),
    );
    spawn_watch(
        scoped::<DaemonSet>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::daemon_item,
        convert::workload_msg("DaemonSet".to_string()),
    );
    spawn_watch(
        Api::<Node>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::node_item,
        convert::node_msg,
    );
    spawn_watch(
        scoped::<Service>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::service_item,
        convert::service_msg,
    );
    spawn_watch(
        scoped::<Event>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::event_item,
        convert::event_msg,
    );
    spawn_watch(
        scoped::<PersistentVolumeClaim>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::pvc_item,
        convert::volume_msg("PVC".to_string()),
    );
    spawn_watch(
        Api::<PersistentVolume>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::pv_item,
        convert::volume_msg("PV".to_string()),
    );
    spawn_watch(
        Api::<StorageClass>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::storage_class_item,
        convert::volume_msg("Class".to_string()),
    );
    spawn_watch(
        Api::<VolumeAttachment>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::attachment_item,
        convert::volume_msg("Drive".to_string()),
    );
    spawn_watch(
        Api::<CSIDriver>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::csi_driver_item,
        convert::volume_msg("CSI".to_string()),
    );
    spawn_watch(
        Api::<CertificateSigningRequest>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::csr_item,
        convert::cert_msg("CSR".to_string()),
    );
    spawn_watch_cfg(
        scoped::<Secret>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::tls_secret_item,
        convert::cert_msg("TLS".to_string()),
        WatchConfig::default().fields("type=kubernetes.io/tls"),
        false,
    );
    spawn_optional(
        scoped::<CmCertificate>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::certificate_item,
        convert::cert_msg("Cert".to_string()),
    );
    spawn_optional(
        scoped::<CmCertificateRequest>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::certificate_request_item,
        convert::cert_msg("Request".to_string()),
    );
    spawn_optional(
        scoped::<CmIssuer>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::issuer_item,
        convert::cert_msg("Issuer".to_string()),
    );
    spawn_optional(
        Api::<CmClusterIssuer>::all(client.clone()),
        session.child_token(),
        tx.clone(),
        convert::cluster_issuer_item,
        convert::cert_msg("Cluster".to_string()),
    );
    spawn_optional(
        scoped::<CmOrder>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::order_item,
        convert::cert_msg("Order".to_string()),
    );
    spawn_optional(
        scoped::<CmChallenge>(client.clone(), namespace),
        session.child_token(),
        tx.clone(),
        convert::challenge_item,
        convert::cert_msg("Challenge".to_string()),
    );
    spawn_watch(
        Api::<Namespace>::all(client),
        session.child_token(),
        tx,
        convert::namespace_item,
        convert::namespace_msg,
    );
}

fn scoped<K>(client: Client, namespace: &str) -> Api<K>
where
    K: Resource<Scope = NamespaceResourceScope>,
    <K as Resource>::DynamicType: Default,
{
    if namespace == "*" {
        Api::all(client)
    } else {
        Api::namespaced(client, namespace)
    }
}

enum WatchOutcome {
    Stop,
    Retry,
    Missing,
}

fn spawn_watch<K, T, C, P>(
    api: Api<K>,
    cancel: CancellationToken,
    tx: mpsc::Sender<K8sMsg>,
    convert: C,
    publish: P,
) where
    K: Resource + Clone + DeserializeOwned + std::fmt::Debug + Send + Sync + 'static,
    <K as Resource>::DynamicType: Default + Eq + Hash + Clone,
    T: Clone + Send + 'static,
    C: Fn(&K) -> Option<(String, T)> + Send + Sync + 'static,
    P: Fn(Vec<T>) -> K8sMsg + Send + Sync + 'static,
{
    spawn_watch_cfg(
        api,
        cancel,
        tx,
        convert,
        publish,
        WatchConfig::default(),
        false,
    );
}

fn spawn_optional<K, T, C, P>(
    api: Api<K>,
    cancel: CancellationToken,
    tx: mpsc::Sender<K8sMsg>,
    convert: C,
    publish: P,
) where
    K: Resource + Clone + DeserializeOwned + std::fmt::Debug + Send + Sync + 'static,
    <K as Resource>::DynamicType: Default + Eq + Hash + Clone,
    T: Clone + Send + 'static,
    C: Fn(&K) -> Option<(String, T)> + Send + Sync + 'static,
    P: Fn(Vec<T>) -> K8sMsg + Send + Sync + 'static,
{
    spawn_watch_cfg(
        api,
        cancel,
        tx,
        convert,
        publish,
        WatchConfig::default(),
        true,
    );
}

fn spawn_watch_cfg<K, T, C, P>(
    api: Api<K>,
    cancel: CancellationToken,
    tx: mpsc::Sender<K8sMsg>,
    convert: C,
    publish: P,
    config: WatchConfig,
    optional: bool,
) where
    K: Resource + Clone + DeserializeOwned + std::fmt::Debug + Send + Sync + 'static,
    <K as Resource>::DynamicType: Default + Eq + Hash + Clone,
    T: Clone + Send + 'static,
    C: Fn(&K) -> Option<(String, T)> + Send + Sync + 'static,
    P: Fn(Vec<T>) -> K8sMsg + Send + Sync + 'static,
{
    tokio::spawn(async move {
        while !cancel.is_cancelled() {
            match watch_once(
                api.clone(),
                &cancel,
                &tx,
                &convert,
                &publish,
                &config,
                optional,
            )
            .await
            {
                Ok(WatchOutcome::Stop) => break,
                Ok(WatchOutcome::Missing) => {
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(30)) => {}
                    }
                }
                Ok(WatchOutcome::Retry) => {
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, "watch stopped");
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    }
                }
            }
        }
    });
}

async fn watch_once<K, T, C, P>(
    api: Api<K>,
    cancel: &CancellationToken,
    tx: &mpsc::Sender<K8sMsg>,
    convert: &C,
    publish: &P,
    config: &WatchConfig,
    optional: bool,
) -> anyhow::Result<WatchOutcome>
where
    K: Resource + Clone + DeserializeOwned + std::fmt::Debug + Send + Sync + 'static,
    <K as Resource>::DynamicType: Default + Eq + Hash + Clone,
    T: Clone + Send + 'static,
    C: Fn(&K) -> Option<(String, T)> + Send + Sync,
    P: Fn(Vec<T>) -> K8sMsg + Send + Sync,
{
    let mut stream = std::pin::pin!(watcher(api, config.clone()));
    let mut stable: HashMap<String, T> = HashMap::new();
    let mut init_buf: HashMap<String, T> = HashMap::new();
    let mut dirty = false;
    let mut pulse = interval(Duration::from_millis(80));
    pulse.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut last_error = Instant::now() - Duration::from_secs(30);

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(WatchOutcome::Stop),
            event = stream.next() => {
                match event {
                    None => return Ok(WatchOutcome::Retry),
                    Some(Err(err)) => {
                        if optional && is_missing(&err) {
                            tracing::debug!(error = %err, "optional watch is not installed");
                            let _ = tx.try_send(publish(Vec::new()));
                            return Ok(WatchOutcome::Missing);
                        }
                        if last_error.elapsed() > Duration::from_secs(8) {
                            tracing::warn!(error = %err, "watch event");
                            let _ = tx.try_send(K8sMsg::Error(format!("watch: {err}")));
                            last_error = Instant::now();
                        }
                    }
                    Some(Ok(WatchEvent::Init)) => init_buf.clear(),
                    Some(Ok(WatchEvent::InitApply(obj))) => {
                        if let Some((key, value)) = convert(&obj) {
                            init_buf.insert(key, value);
                        }
                    }
                    Some(Ok(WatchEvent::InitDone)) => {
                        stable = std::mem::take(&mut init_buf);
                        dirty = true;
                    }
                    Some(Ok(WatchEvent::Apply(obj))) => {
                        if let Some((key, value)) = convert(&obj) {
                            stable.insert(key, value);
                            dirty = true;
                        }
                    }
                    Some(Ok(WatchEvent::Delete(obj))) => {
                        if let Some((key, _)) = convert(&obj) {
                            stable.remove(&key);
                            dirty = true;
                        }
                    }
                }
            }
            _ = pulse.tick(), if dirty => {
                let items = stable.values().cloned().collect();
                match tx.try_send(publish(items)) {
                    Ok(()) => dirty = false,
                    Err(mpsc::error::TrySendError::Full(_)) => {}
                    Err(mpsc::error::TrySendError::Closed(_)) => return Ok(WatchOutcome::Stop),
                }
            }
        }
    }
}

fn is_missing(err: &WatchError) -> bool {
    match err {
        WatchError::InitialListFailed(inner)
        | WatchError::WatchStartFailed(inner)
        | WatchError::WatchFailed(inner) => api_missing(inner),
        WatchError::WatchError(resp) => resp.is_not_found(),
        WatchError::NoResourceVersion => false,
    }
}

fn api_missing(err: &kube::Error) -> bool {
    match err {
        kube::Error::Api(resp) => resp.is_not_found(),
        other => {
            let text = other.to_string();
            text.contains("404") || text.contains("NotFound") || text.contains("no matches for")
        }
    }
}
