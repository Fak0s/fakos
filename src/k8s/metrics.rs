use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Duration;

use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;
use k8s_openapi::{ClusterResourceScope, NamespaceResourceScope};
use kube::api::{Api, ListParams};
use kube::{Client, Resource, ResourceExt};
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;

use super::units::{parse_cpu_millicores, parse_memory_mib};
use crate::model::{K8sMsg, MetricSample, MetricsUpdate};

pub fn spawn(
    client: Client,
    namespace: String,
    tx: mpsc::Sender<K8sMsg>,
    cancel: CancellationToken,
) {
    tokio::spawn(async move {
        let mut tick = interval(Duration::from_secs(5));
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut announced = false;
        loop {
            tokio::select! {
                _ = cancel.cancelled() => break,
                _ = tick.tick() => {
                    match collect(&client, &namespace).await {
                        Ok(update) => {
                            announced = false;
                            if tx.send(K8sMsg::Metrics(update)).await.is_err() {
                                break;
                            }
                        }
                        Err(err) => {
                            if !announced {
                                announced = true;
                                if is_missing(&err) {
                                    tracing::info!("metrics-server is not available");
                                } else {
                                    tracing::warn!(error = %err, "metrics poll failed");
                                }
                                if tx.send(K8sMsg::Metrics(MetricsUpdate::unavailable())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}

async fn collect(client: &Client, namespace: &str) -> Result<MetricsUpdate, kube::Error> {
    let pods: Api<PodMetrics> = if namespace == "*" {
        Api::all(client.clone())
    } else {
        Api::namespaced(client.clone(), namespace)
    };
    let pod_list = pods.list(&ListParams::default()).await?;
    let nodes: Api<NodeMetrics> = Api::all(client.clone());
    let node_list = nodes.list(&ListParams::default()).await?;
    Ok(MetricsUpdate {
        available: true,
        pods: pod_list.items.iter().filter_map(pod_sample).collect(),
        nodes: node_list.items.iter().filter_map(node_sample).collect(),
    })
}

fn pod_sample(item: &PodMetrics) -> Option<MetricSample> {
    let name = item.metadata.name.clone()?;
    let namespace = item.metadata.namespace.clone().unwrap_or_default();
    let mut cpu_m = 0u64;
    let mut mem_mib = 0u64;
    for container in &item.containers {
        if let Some(quantity) = container.usage.get("cpu") {
            cpu_m = cpu_m.saturating_add(parse_cpu_millicores(&quantity.0).unwrap_or(0));
        }
        if let Some(quantity) = container.usage.get("memory") {
            mem_mib = mem_mib.saturating_add(parse_memory_mib(&quantity.0).unwrap_or(0));
        }
    }
    Some(MetricSample {
        namespace,
        name,
        cpu_m,
        mem_mib,
    })
}

fn node_sample(item: &NodeMetrics) -> Option<MetricSample> {
    let name = item.name_any();
    if name.is_empty() {
        return None;
    }
    Some(MetricSample {
        namespace: String::new(),
        name,
        cpu_m: item
            .usage
            .get("cpu")
            .and_then(|q| parse_cpu_millicores(&q.0))
            .unwrap_or(0),
        mem_mib: item
            .usage
            .get("memory")
            .and_then(|q| parse_memory_mib(&q.0))
            .unwrap_or(0),
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PodMetrics {
    #[serde(default)]
    metadata: ObjectMeta,
    #[serde(default)]
    containers: Vec<ContainerMetrics>,
}

#[derive(Clone, Debug, Deserialize)]
struct ContainerMetrics {
    #[serde(default)]
    usage: BTreeMap<String, Quantity>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NodeMetrics {
    #[serde(default)]
    metadata: ObjectMeta,
    #[serde(default)]
    usage: BTreeMap<String, Quantity>,
}

impl Resource for PodMetrics {
    type DynamicType = ();
    type Scope = NamespaceResourceScope;

    fn group(_: &Self::DynamicType) -> Cow<'_, str> {
        "metrics.k8s.io".into()
    }
    fn kind(_: &Self::DynamicType) -> Cow<'_, str> {
        "PodMetrics".into()
    }
    fn version(_: &Self::DynamicType) -> Cow<'_, str> {
        "v1beta1".into()
    }
    fn plural(_: &Self::DynamicType) -> Cow<'_, str> {
        "pods".into()
    }
    fn meta(&self) -> &ObjectMeta {
        &self.metadata
    }
    fn meta_mut(&mut self) -> &mut ObjectMeta {
        &mut self.metadata
    }
}

impl Resource for NodeMetrics {
    type DynamicType = ();
    type Scope = ClusterResourceScope;

    fn group(_: &Self::DynamicType) -> Cow<'_, str> {
        "metrics.k8s.io".into()
    }
    fn kind(_: &Self::DynamicType) -> Cow<'_, str> {
        "NodeMetrics".into()
    }
    fn version(_: &Self::DynamicType) -> Cow<'_, str> {
        "v1beta1".into()
    }
    fn plural(_: &Self::DynamicType) -> Cow<'_, str> {
        "nodes".into()
    }
    fn meta(&self) -> &ObjectMeta {
        &self.metadata
    }
    fn meta_mut(&mut self) -> &mut ObjectMeta {
        &mut self.metadata
    }
}

fn is_missing(err: &kube::Error) -> bool {
    match err {
        kube::Error::Api(resp) => matches!(resp.code, 401 | 403 | 404 | 503),
        other => {
            let text = other.to_string();
            text.contains("404") || text.contains("NotFound") || text.contains("metrics.k8s.io")
        }
    }
}
