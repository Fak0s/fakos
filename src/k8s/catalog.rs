use std::collections::HashMap;
use std::time::Duration;

use futures::StreamExt;
use kube::api::{Api, ApiResource, DynamicObject};
use kube::discovery::{Discovery, Scope, verbs};
use kube::runtime::watcher::{
    Config as WatchConfig, Error as WatchError, Event as WatchEvent, watcher,
};
use kube::{Resource, ResourceExt};
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;

use super::convert::k8s_datetime;
use crate::model::{ApiKind, ApiObject, ApiWatch, K8sMsg};

pub fn spawn_discovery(client: kube::Client, tx: mpsc::Sender<K8sMsg>, cancel: CancellationToken) {
    tokio::spawn(async move {
        if cancel.is_cancelled() {
            return;
        }
        match discover(&client).await {
            Ok(rows) => {
                let _ = tx.send(K8sMsg::ApiCatalog(rows)).await;
            }
            Err(err) => {
                tracing::warn!(error = %err, "api discovery");
                let _ = tx.send(K8sMsg::Error(format!("api: {err}"))).await;
            }
        }
    });
}

pub fn spawn_watch(
    client: kube::Client,
    watch: ApiWatch,
    tx: mpsc::Sender<K8sMsg>,
    cancel: CancellationToken,
    session: CancellationToken,
) {
    tokio::spawn(async move {
        let key = watch.key();
        while !cancel.is_cancelled() && !session.is_cancelled() {
            match watch_once(&client, &watch, &tx, &cancel, &session).await {
                Ok(WatchStop::Done) => break,
                Ok(WatchStop::Gone) => {
                    let _ = tx
                        .send(K8sMsg::ApiObjects {
                            key: key.clone(),
                            rows: Vec::new(),
                        })
                        .await;
                    break;
                }
                Ok(WatchStop::Denied) => {
                    let _ = tx
                        .send(K8sMsg::Error(format!("api: cannot list {}", watch.kind)))
                        .await;
                    let _ = tx
                        .send(K8sMsg::ApiObjects {
                            key,
                            rows: Vec::new(),
                        })
                        .await;
                    break;
                }
                Ok(WatchStop::Retry) => {
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = session.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    }
                }
                Err(err) => {
                    tracing::warn!(error = %err, kind = %watch.kind, "api watch");
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = session.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(2)) => {}
                    }
                }
            }
        }
    });
}

async fn discover(client: &kube::Client) -> anyhow::Result<Vec<ApiKind>> {
    let discovery = Discovery::new(client.clone()).run().await?;
    let mut rows = Vec::new();
    for group in discovery.groups_alphabetical() {
        for (resource, caps) in group.recommended_resources() {
            if resource.kind.is_empty() || !caps.supports_operation(verbs::LIST) {
                continue;
            }
            rows.push(ApiKind {
                group: resource.group.clone(),
                version: resource.version.clone(),
                kind: resource.kind.clone(),
                plural: resource.plural.clone(),
                namespaced: caps.scope == Scope::Namespaced,
                crd: is_crd(&resource.group),
            });
        }
    }
    rows.sort_by_key(|left| left.key());
    rows.dedup_by(|right, left| right.key() == left.key());
    rows.sort_by(|left, right| {
        right
            .crd
            .cmp(&left.crd)
            .then(left.group.cmp(&right.group))
            .then(left.kind.cmp(&right.kind))
    });
    Ok(rows)
}

const BUILTIN_GROUPS: &[&str] = &[
    "admissionregistration.k8s.io",
    "apiextensions.k8s.io",
    "apiregistration.k8s.io",
    "apps",
    "authentication.k8s.io",
    "authorization.k8s.io",
    "autoscaling",
    "batch",
    "certificates.k8s.io",
    "coordination.k8s.io",
    "discovery.k8s.io",
    "events.k8s.io",
    "flowcontrol.apiserver.k8s.io",
    "internal.apiserver.k8s.io",
    "lifecycle.k8s.io",
    "networking.k8s.io",
    "node.k8s.io",
    "policy",
    "rbac.authorization.k8s.io",
    "resource.k8s.io",
    "scheduling.k8s.io",
    "storage.k8s.io",
    "storagemigration.k8s.io",
];

const AGGREGATED_GROUPS: &[&str] = &[
    "metrics.k8s.io",
    "custom.metrics.k8s.io",
    "external.metrics.k8s.io",
];

fn is_crd(group: &str) -> bool {
    !group.is_empty() && !BUILTIN_GROUPS.contains(&group) && !AGGREGATED_GROUPS.contains(&group)
}

enum WatchStop {
    Done,
    Gone,
    Denied,
    Retry,
}

async fn watch_once(
    client: &kube::Client,
    watch: &ApiWatch,
    tx: &mpsc::Sender<K8sMsg>,
    cancel: &CancellationToken,
    session: &CancellationToken,
) -> anyhow::Result<WatchStop> {
    let resource = ApiResource {
        group: watch.group.clone(),
        version: watch.version.clone(),
        api_version: if watch.group.is_empty() {
            watch.version.clone()
        } else {
            format!("{}/{}", watch.group, watch.version)
        },
        kind: watch.kind.clone(),
        plural: watch.plural.clone(),
    };
    let api: Api<DynamicObject> =
        if !watch.namespaced || watch.namespace == "*" || watch.namespace.is_empty() {
            Api::all_with(client.clone(), &resource)
        } else {
            Api::namespaced_with(client.clone(), &watch.namespace, &resource)
        };
    let mut stream = std::pin::pin!(watcher(api, WatchConfig::default()));
    let mut stable: HashMap<String, ApiObject> = HashMap::new();
    let mut init_buf: HashMap<String, ApiObject> = HashMap::new();
    let mut dirty = false;
    let mut pulse = interval(Duration::from_millis(80));
    pulse.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let key = watch.key();

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(WatchStop::Done),
            _ = session.cancelled() => return Ok(WatchStop::Done),
            event = stream.next() => {
                match event {
                    None => return Ok(WatchStop::Retry),
                    Some(Err(err)) => {
                        if is_missing(&err) {
                            return Ok(WatchStop::Gone);
                        }
                        if is_denied(&err) {
                            return Ok(WatchStop::Denied);
                        }
                        tracing::warn!(error = %err, "api watch event");
                        return Ok(WatchStop::Retry);
                    }
                    Some(Ok(WatchEvent::Init)) => init_buf.clear(),
                    Some(Ok(WatchEvent::InitApply(obj))) => {
                        if let Some(row) = object_row(&obj, watch.namespaced) {
                            init_buf.insert(row.key(), row);
                        }
                    }
                    Some(Ok(WatchEvent::InitDone)) => {
                        stable = std::mem::take(&mut init_buf);
                        dirty = true;
                    }
                    Some(Ok(WatchEvent::Apply(obj))) => {
                        if let Some(row) = object_row(&obj, watch.namespaced) {
                            stable.insert(row.key(), row);
                            dirty = true;
                        }
                    }
                    Some(Ok(WatchEvent::Delete(obj))) => {
                        if let Some(row) = object_row(&obj, watch.namespaced) {
                            stable.remove(&row.key());
                            dirty = true;
                        }
                    }
                }
            }
            _ = pulse.tick(), if dirty => {
                let mut rows: Vec<ApiObject> = stable.values().cloned().collect();
                rows.sort_by(|left, right| {
                    left.namespace.cmp(&right.namespace).then(left.name.cmp(&right.name))
                });
                match tx.try_send(K8sMsg::ApiObjects { key: key.clone(), rows }) {
                    Ok(()) => dirty = false,
                    Err(mpsc::error::TrySendError::Full(_)) => {}
                    Err(mpsc::error::TrySendError::Closed(_)) => return Ok(WatchStop::Done),
                }
            }
        }
    }
}

fn object_row(obj: &DynamicObject, namespaced: bool) -> Option<ApiObject> {
    let name = obj.name_any();
    if name.is_empty() {
        return None;
    }
    let namespace = if namespaced {
        obj.namespace().unwrap_or_default()
    } else {
        "-".into()
    };
    Some(ApiObject {
        namespace,
        name,
        status: object_status(&obj.data),
        created: obj
            .meta()
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
    })
}

fn object_status(data: &serde_json::Value) -> String {
    let Some(status) = data.get("status") else {
        return "-".into();
    };
    if let Some(phase) = status.get("phase").and_then(|value| value.as_str())
        && !phase.is_empty()
    {
        return phase.to_string();
    }
    if let Some(state) = status.get("state").and_then(|value| value.as_str())
        && !state.is_empty()
    {
        return title_word(state);
    }
    if let Some(conditions) = status.get("conditions").and_then(|value| value.as_array())
        && let Some(ready) = conditions
            .iter()
            .find(|item| item.get("type").and_then(|value| value.as_str()) == Some("Ready"))
    {
        let flag = ready
            .get("status")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if flag == "True" {
            return "Ready".into();
        }
        if let Some(reason) = ready.get("reason").and_then(|value| value.as_str())
            && !reason.is_empty()
        {
            return reason.to_string();
        }
        return "NotReady".into();
    }
    "-".into()
}

fn title_word(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn is_missing(err: &WatchError) -> bool {
    match err {
        WatchError::InitialListFailed(inner)
        | WatchError::WatchStartFailed(inner)
        | WatchError::WatchFailed(inner) => status_code(inner, 404),
        WatchError::WatchError(resp) => resp.is_not_found(),
        WatchError::NoResourceVersion => false,
    }
}

fn is_denied(err: &WatchError) -> bool {
    match err {
        WatchError::InitialListFailed(inner)
        | WatchError::WatchStartFailed(inner)
        | WatchError::WatchFailed(inner) => status_code(inner, 403),
        WatchError::WatchError(resp) => resp.is_forbidden(),
        WatchError::NoResourceVersion => false,
    }
}

fn status_code(err: &kube::Error, code: u16) -> bool {
    match err {
        kube::Error::Api(resp) => resp.code == code,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_groups_are_not_custom_resources() {
        for group in [
            "",
            "apps",
            "batch",
            "autoscaling",
            "policy",
            "networking.k8s.io",
            "rbac.authorization.k8s.io",
            "metrics.k8s.io",
        ] {
            assert!(!is_crd(group), "{group:?}");
        }
    }

    #[test]
    fn groups_added_by_a_crd_are_custom_resources() {
        for group in [
            "cert-manager.io",
            "gateway.networking.k8s.io",
            "snapshot.storage.k8s.io",
            "autoscaling.k8s.io",
        ] {
            assert!(is_crd(group), "{group:?}");
        }
    }
}
