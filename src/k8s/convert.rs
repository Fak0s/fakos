use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use k8s_openapi::api::apps::v1::{DaemonSet, Deployment, StatefulSet};
use k8s_openapi::api::certificates::v1::CertificateSigningRequest;
use k8s_openapi::api::core::v1::{
    Container, ContainerPort, ContainerState, ContainerStatus, EnvVar, Event, Node,
    PersistentVolume, PersistentVolumeClaim, Pod, Secret, Service, VolumeMount,
};
use k8s_openapi::api::storage::v1::{CSIDriver, StorageClass, VolumeAttachment};
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use k8s_openapi::apimachinery::pkg::util::intstr::IntOrString;
use kube::ResourceExt;

use super::certman::{
    CmCertificate, CmCertificateRequest, CmChallenge, CmClusterIssuer, CmIssuer, CmOrder, CmSpec,
    CmStatus,
};
use crate::k8s::units::{parse_cpu_millicores, parse_memory_mib};
use crate::model::{
    CertRow, ConditionLine, ContainerDetail, EventRow, K8sMsg, NodeRow, PodDetail, PodRow,
    PodSnapshot, ServiceRow, VolumeRow, WorkloadRow,
};

pub fn pod_item(pod: &Pod) -> Option<(String, (PodRow, PodDetail))> {
    let pair = pod_pair(pod)?;
    let key = pair.0.key();
    Some((key, pair))
}

pub fn pod_msg(items: Vec<(PodRow, PodDetail)>) -> K8sMsg {
    let mut rows = Vec::with_capacity(items.len());
    let mut details = Vec::with_capacity(items.len());
    for (row, detail) in items {
        rows.push(row);
        details.push(detail);
    }
    rows.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
    details.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
    K8sMsg::Pods(PodSnapshot { rows, details })
}

pub fn deployment_item(item: &Deployment) -> Option<(String, WorkloadRow)> {
    let row = workload(
        "Deploy",
        &item.namespace(),
        &item.name_any(),
        item.metadata
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
        Some(template_images(&item.spec.template)),
        WorkloadCounts {
            spec_replicas: item.spec.replicas,
            status_replicas: item.status.as_ref().and_then(|s| s.replicas),
            ready: item.status.as_ref().and_then(|s| s.ready_replicas),
            updated: item.status.as_ref().and_then(|s| s.updated_replicas),
            available: item.status.as_ref().and_then(|s| s.available_replicas),
        },
    )?;
    Some((row.key(), row))
}

pub fn stateful_item(item: &StatefulSet) -> Option<(String, WorkloadRow)> {
    let status_replicas = item.status.as_ref().map(|s| s.replicas);
    let row = workload(
        "StatefulSet",
        &item.namespace(),
        &item.name_any(),
        item.metadata
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
        Some(template_images(&item.spec.template)),
        WorkloadCounts {
            spec_replicas: item.spec.replicas.or(status_replicas),
            status_replicas,
            ready: item.status.as_ref().and_then(|s| s.ready_replicas),
            updated: item.status.as_ref().and_then(|s| s.updated_replicas),
            available: item.status.as_ref().and_then(|s| s.available_replicas),
        },
    )?;
    Some((row.key(), row))
}

pub fn daemon_item(item: &DaemonSet) -> Option<(String, WorkloadRow)> {
    let desired = item.status.as_ref().map(|s| s.desired_number_scheduled);
    let ready = item.status.as_ref().map(|s| s.number_ready);
    let row = workload(
        "DaemonSet",
        &item.namespace(),
        &item.name_any(),
        item.metadata
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
        Some(template_images(&item.spec.template)),
        WorkloadCounts {
            spec_replicas: desired,
            status_replicas: desired,
            ready,
            updated: item
                .status
                .as_ref()
                .and_then(|s| s.updated_number_scheduled),
            available: item.status.as_ref().and_then(|s| s.number_available),
        },
    )?;
    Some((row.key(), row))
}

pub fn workload_msg(kind: String) -> impl Fn(Vec<WorkloadRow>) -> K8sMsg {
    move |mut rows| {
        rows.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
        K8sMsg::Workloads {
            kind: kind.clone(),
            rows,
        }
    }
}

pub fn node_item(node: &Node) -> Option<(String, NodeRow)> {
    let name = node.name_any();
    if name.is_empty() {
        return None;
    }
    let row = NodeRow {
        status: node_status(node),
        roles: node_roles(&node.metadata.labels),
        version: node
            .status
            .as_ref()
            .and_then(|s| s.node_info.as_ref())
            .map(|info| info.kubelet_version.clone())
            .unwrap_or_default(),
        internal_ip: node
            .status
            .as_ref()
            .and_then(|s| s.addresses.as_ref())
            .and_then(|addrs| {
                addrs
                    .iter()
                    .find(|addr| addr.type_ == "InternalIP")
                    .map(|addr| addr.address.clone())
            })
            .unwrap_or_default(),
        cpu_alloc_m: alloc_qty(node, "cpu", parse_cpu_millicores),
        mem_alloc_mib: alloc_qty(node, "memory", parse_memory_mib),
        created: node
            .metadata
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
        name,
    };
    Some((row.name.clone(), row))
}

pub fn node_msg(mut rows: Vec<NodeRow>) -> K8sMsg {
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    K8sMsg::Nodes(rows)
}

pub fn service_item(svc: &Service) -> Option<(String, ServiceRow)> {
    let name = svc.name_any();
    if name.is_empty() {
        return None;
    }
    let namespace = svc.namespace().unwrap_or_default();
    let row = ServiceRow {
        type_: svc
            .spec
            .as_ref()
            .and_then(|s| s.type_.clone())
            .unwrap_or_else(|| "ClusterIP".to_string()),
        cluster_ip: svc
            .spec
            .as_ref()
            .and_then(|s| s.cluster_ip.clone())
            .unwrap_or_else(|| "-".to_string()),
        external: external_ips(svc),
        ports: service_ports(svc),
        created: svc
            .metadata
            .creation_timestamp
            .as_ref()
            .and_then(|time| k8s_datetime(&time.0)),
        namespace,
        name,
    };
    Some((row.key(), row))
}

pub fn service_msg(mut rows: Vec<ServiceRow>) -> K8sMsg {
    rows.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
    K8sMsg::Services(rows)
}

pub fn namespace_item(ns: &k8s_openapi::api::core::v1::Namespace) -> Option<(String, String)> {
    let name = ns.name_any();
    if name.is_empty() {
        return None;
    }
    Some((name.clone(), name))
}

pub fn namespace_msg(mut names: Vec<String>) -> K8sMsg {
    names.sort();
    names.dedup();
    K8sMsg::Namespaces(names)
}

pub fn event_item(ev: &Event) -> Option<(String, EventRow)> {
    let name = ev.name_any();
    if name.is_empty() {
        return None;
    }
    let namespace = ev
        .namespace()
        .or_else(|| ev.involved_object.namespace.clone())
        .unwrap_or_default();
    let involved_kind = ev
        .involved_object
        .kind
        .clone()
        .unwrap_or_else(|| "Object".to_string());
    let involved_name = ev.involved_object.name.clone().unwrap_or_default();
    let object = if involved_name.is_empty() {
        involved_kind.clone()
    } else {
        format!("{involved_kind}/{involved_name}")
    };
    let row = EventRow {
        type_: ev.type_.clone().unwrap_or_else(|| "Normal".to_string()),
        reason: ev.reason.clone().unwrap_or_else(|| "-".to_string()),
        message: ev
            .message
            .clone()
            .unwrap_or_default()
            .replace('\n', " ")
            .replace('\r', ""),
        count: ev
            .count
            .or_else(|| ev.series.as_ref().and_then(|series| series.count))
            .unwrap_or(1),
        created: event_time(ev),
        namespace,
        name,
        object,
        involved_kind,
        involved_name,
    };
    Some((row.key(), row))
}

pub fn event_msg(mut rows: Vec<EventRow>) -> K8sMsg {
    rows.sort_by(|a, b| a.created.cmp(&b.created).then(a.name.cmp(&b.name)));
    K8sMsg::Events(rows)
}

fn pod_pair(pod: &Pod) -> Option<(PodRow, PodDetail)> {
    let name = pod.name_any();
    if name.is_empty() {
        return None;
    }
    let namespace = pod.namespace().unwrap_or_default();
    let spec = pod.spec.as_ref();
    let containers = spec.map(|s| s.containers.as_slice()).unwrap_or(&[]);
    let (last_terminated, last_exit, crash_container) = last_termination(pod);
    let status = pod_reason(pod);
    let mut names = containers
        .iter()
        .map(|c| c.name.clone())
        .collect::<Vec<_>>();
    if let Some(ephemeral) = spec.and_then(|s| s.ephemeral_containers.as_ref()) {
        for container in ephemeral {
            if !names.iter().any(|existing| existing == &container.name) {
                names.push(container.name.clone());
            }
        }
    }
    let mut log_containers = spec
        .and_then(|s| s.init_containers.as_ref())
        .map(|list| list.iter().map(|c| c.name.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    for name in &names {
        if !log_containers.iter().any(|existing| existing == name) {
            log_containers.push(name.clone());
        }
    }
    let ports = containers
        .iter()
        .filter_map(|c| c.ports.as_ref())
        .flatten()
        .filter_map(|port| u16::try_from(port.container_port).ok())
        .collect::<Vec<_>>();
    let created = pod
        .metadata
        .creation_timestamp
        .as_ref()
        .and_then(|time| k8s_datetime(&time.0));
    let row = PodRow {
        status: status.clone(),
        ready: ready_counts(pod),
        restarts: restart_total(pod),
        last_terminated: last_terminated.clone(),
        last_exit,
        node: spec.and_then(|s| s.node_name.clone()).unwrap_or_default(),
        created,
        containers: names,
        log_containers,
        crash_container,
        cpu_req_m: sum_resource(containers, "cpu", false, parse_cpu_millicores),
        cpu_lim_m: sum_resource(containers, "cpu", true, parse_cpu_millicores),
        mem_req_mib: sum_resource(containers, "memory", false, parse_memory_mib),
        mem_lim_mib: sum_resource(containers, "memory", true, parse_memory_mib),
        ports,
        namespace: namespace.clone(),
        name: name.clone(),
    };
    let detail = PodDetail {
        status,
        phase: pod
            .status
            .as_ref()
            .and_then(|s| s.phase.clone())
            .unwrap_or_else(|| "Unknown".to_string()),
        node: row.node.clone(),
        pod_ip: pod
            .status
            .as_ref()
            .and_then(|s| s.pod_ip.clone())
            .unwrap_or_default(),
        host_ip: pod
            .status
            .as_ref()
            .and_then(|s| s.host_ip.clone())
            .unwrap_or_default(),
        qos: pod
            .status
            .as_ref()
            .and_then(|s| s.qos_class.clone())
            .unwrap_or_default(),
        service_account: spec
            .and_then(|s| s.service_account_name.clone())
            .unwrap_or_default(),
        created,
        labels: map_pairs(&pod.metadata.labels, 24, false),
        annotations: map_pairs(&pod.metadata.annotations, 16, true),
        conditions: pod
            .status
            .as_ref()
            .and_then(|s| s.conditions.as_ref())
            .map(|list| {
                list.iter()
                    .map(|c| ConditionLine {
                        type_: c.type_.clone(),
                        status: c.status.clone(),
                        reason: c.reason.clone().unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        containers: container_details(pod),
        volumes: spec
            .and_then(|s| s.volumes.as_ref())
            .map(|vols| vols.iter().map(|v| v.name.clone()).collect())
            .unwrap_or_default(),
        restarts: row.restarts,
        last_terminated,
        last_exit_code: last_exit,
        namespace,
        name,
    };
    Some((row, detail))
}

fn container_details(pod: &Pod) -> Vec<ContainerDetail> {
    let Some(spec) = pod.spec.as_ref() else {
        return Vec::new();
    };
    let mut details = Vec::new();
    if let Some(inits) = spec.init_containers.as_ref() {
        for container in inits {
            let mut detail = container_detail(pod, container);
            detail.init = true;
            details.push(detail);
        }
    }
    details.extend(
        spec.containers
            .iter()
            .map(|container| container_detail(pod, container)),
    );
    if let Some(ephemeral) = spec.ephemeral_containers.as_ref() {
        for container in ephemeral {
            details.push(ephemeral_detail(pod, container));
        }
    }
    details
}

fn container_detail(pod: &Pod, container: &Container) -> ContainerDetail {
    let status = find_status(pod, &container.name);
    detail_from_parts(
        &container.name,
        container.image.clone().unwrap_or_default(),
        &container.ports,
        &container.env,
        &container.volume_mounts,
        &container.resources,
        status,
    )
}

fn ephemeral_detail(
    pod: &Pod,
    container: &k8s_openapi::api::core::v1::EphemeralContainer,
) -> ContainerDetail {
    let status = find_status(pod, &container.name);
    detail_from_parts(
        &container.name,
        container.image.clone().unwrap_or_default(),
        &container.ports,
        &container.env,
        &container.volume_mounts,
        &container.resources,
        status,
    )
}

#[allow(clippy::too_many_arguments)]
fn detail_from_parts(
    name: &str,
    image: String,
    ports: &Option<Vec<ContainerPort>>,
    env: &Option<Vec<EnvVar>>,
    mounts: &Option<Vec<VolumeMount>>,
    resources: &Option<k8s_openapi::api::core::v1::ResourceRequirements>,
    status: Option<&ContainerStatus>,
) -> ContainerDetail {
    let (state, last_state, ready, restarts) = match status {
        Some(status) => (
            status
                .state
                .as_ref()
                .map(state_string)
                .unwrap_or_else(|| "Unknown".to_string()),
            status
                .last_state
                .as_ref()
                .map(state_string)
                .unwrap_or_default(),
            status.ready,
            status.restart_count,
        ),
        None => ("Pending".to_string(), String::new(), false, 0),
    };
    ContainerDetail {
        name: name.to_string(),
        image,
        ready,
        restarts,
        state,
        last_state,
        init: false,
        ports: port_strings(ports),
        env: env_pairs(env),
        mounts: mount_strings(mounts),
        cpu_req: resource_of(resources, "cpu", false, parse_cpu_millicores),
        cpu_lim: resource_of(resources, "cpu", true, parse_cpu_millicores),
        mem_req: resource_of(resources, "memory", false, parse_memory_mib),
        mem_lim: resource_of(resources, "memory", true, parse_memory_mib),
    }
}

struct WorkloadCounts {
    spec_replicas: Option<i32>,
    status_replicas: Option<i32>,
    ready: Option<i32>,
    updated: Option<i32>,
    available: Option<i32>,
}

fn workload(
    kind: &str,
    namespace: &Option<String>,
    name: &str,
    created: Option<DateTime<Utc>>,
    images: Option<String>,
    counts: WorkloadCounts,
) -> Option<WorkloadRow> {
    if name.is_empty() {
        return None;
    }
    let total = counts.spec_replicas.or(counts.status_replicas).unwrap_or(0);
    Some(WorkloadRow {
        kind: kind.to_string(),
        namespace: namespace.clone().unwrap_or_default(),
        name: name.to_string(),
        ready: format!("{}/{}", counts.ready.unwrap_or(0), total),
        updated: counts.updated.unwrap_or(0).to_string(),
        available: counts.available.unwrap_or(0).to_string(),
        created,
        images: images.unwrap_or_default(),
    })
}

fn template_images(template: &k8s_openapi::api::core::v1::PodTemplateSpec) -> String {
    template
        .spec
        .as_ref()
        .map(|spec| {
            spec.containers
                .iter()
                .filter_map(|c| c.image.clone())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn pod_reason(pod: &Pod) -> String {
    if pod.metadata.deletion_timestamp.is_some() {
        return "Terminating".to_string();
    }
    let phase = pod
        .status
        .as_ref()
        .and_then(|status| status.phase.clone())
        .unwrap_or_else(|| "Unknown".to_string());
    let Some(status) = pod.status.as_ref() else {
        return phase;
    };
    if let Some(inits) = status.init_container_statuses.as_ref() {
        for (index, container) in inits.iter().enumerate() {
            if let Some(state) = &container.state
                && let Some(waiting) = &state.waiting
            {
                let reason = waiting.reason.clone().unwrap_or_else(|| "Waiting".into());
                if reason != "PodInitializing" {
                    return format!("Init:{reason}");
                }
            }
            if let Some(state) = &container.state
                && let Some(terminated) = &state.terminated
                && terminated.reason.as_deref() != Some("Completed")
                && terminated.exit_code != 0
            {
                let reason = terminated
                    .reason
                    .clone()
                    .unwrap_or_else(|| format!("ExitCode:{}", terminated.exit_code));
                return format!("Init:{reason}");
            }
            if let Some(state) = &container.state
                && state.running.is_some()
                && !container.ready
            {
                return format!("Init:{}/{}", index, inits.len());
            }
        }
    }
    let mut creating = None;
    if let Some(containers) = status.container_statuses.as_ref() {
        for container in containers {
            if let Some(state) = &container.state
                && let Some(waiting) = &state.waiting
            {
                let reason = waiting.reason.clone().unwrap_or_else(|| "Waiting".into());
                if reason == "ContainerCreating" || reason == "PodInitializing" {
                    creating = Some(reason);
                } else {
                    return reason;
                }
            } else if let Some(state) = &container.state
                && let Some(terminated) = &state.terminated
                && terminated.reason.as_deref() != Some("Completed")
            {
                return terminated
                    .reason
                    .clone()
                    .unwrap_or_else(|| format!("ExitCode:{}", terminated.exit_code));
            }
        }
    }
    if let Some(reason) = status.reason.clone().filter(|reason| !reason.is_empty()) {
        return reason;
    }
    creating.unwrap_or(phase)
}

fn last_termination(pod: &Pod) -> (Option<String>, Option<i32>, Option<String>) {
    let Some(status) = pod.status.as_ref() else {
        return (None, None, None);
    };
    let groups = [
        status.init_container_statuses.as_deref(),
        status.container_statuses.as_deref(),
        status.ephemeral_container_statuses.as_deref(),
    ];
    for statuses in groups.into_iter().flatten() {
        for container in statuses {
            if waiting_crash(container) {
                let (reason, exit) = termination_reason(container);
                return (reason, exit, Some(container.name.clone()));
            }
        }
    }
    for statuses in groups.into_iter().flatten() {
        for container in statuses {
            if let Some(terminated) = container
                .last_state
                .as_ref()
                .and_then(|state| state.terminated.as_ref())
                && (terminated.reason.as_deref() != Some("Completed") || terminated.exit_code != 0)
            {
                let reason = terminated
                    .reason
                    .clone()
                    .or_else(|| Some(format!("ExitCode:{}", terminated.exit_code)));
                return (
                    reason,
                    Some(terminated.exit_code),
                    Some(container.name.clone()),
                );
            }
            if let Some(terminated) = container
                .state
                .as_ref()
                .and_then(|state| state.terminated.as_ref())
                && terminated.reason.as_deref() != Some("Completed")
                && terminated.exit_code != 0
            {
                let reason = terminated
                    .reason
                    .clone()
                    .or_else(|| Some(format!("ExitCode:{}", terminated.exit_code)));
                return (
                    reason,
                    Some(terminated.exit_code),
                    Some(container.name.clone()),
                );
            }
        }
    }
    (None, None, None)
}

fn waiting_crash(container: &ContainerStatus) -> bool {
    container
        .state
        .as_ref()
        .and_then(|state| state.waiting.as_ref())
        .and_then(|waiting| waiting.reason.as_deref())
        == Some("CrashLoopBackOff")
}

fn termination_reason(container: &ContainerStatus) -> (Option<String>, Option<i32>) {
    if let Some(terminated) = container
        .last_state
        .as_ref()
        .and_then(|state| state.terminated.as_ref())
    {
        let reason = terminated
            .reason
            .clone()
            .or_else(|| Some(format!("ExitCode:{}", terminated.exit_code)));
        return (reason, Some(terminated.exit_code));
    }
    (Some("CrashLoopBackOff".into()), None)
}

fn ready_counts(pod: &Pod) -> String {
    let total = pod.spec.as_ref().map(|s| s.containers.len()).unwrap_or(0);
    let ready = pod
        .status
        .as_ref()
        .and_then(|s| s.container_statuses.as_ref())
        .map(|list| list.iter().filter(|c| c.ready).count())
        .unwrap_or(0);
    format!("{ready}/{total}")
}

fn restart_total(pod: &Pod) -> i32 {
    let status = pod.status.as_ref();
    let main = status
        .and_then(|s| s.container_statuses.as_ref())
        .map(|list| list.iter().map(|c| c.restart_count).sum::<i32>())
        .unwrap_or(0);
    let init = status
        .and_then(|s| s.init_container_statuses.as_ref())
        .map(|list| list.iter().map(|c| c.restart_count).sum::<i32>())
        .unwrap_or(0);
    main.saturating_add(init)
}

fn find_status<'a>(pod: &'a Pod, name: &str) -> Option<&'a ContainerStatus> {
    let status = pod.status.as_ref()?;
    status
        .container_statuses
        .as_ref()
        .and_then(|list| list.iter().find(|c| c.name == name))
        .or_else(|| {
            status
                .init_container_statuses
                .as_ref()
                .and_then(|list| list.iter().find(|c| c.name == name))
        })
        .or_else(|| {
            status
                .ephemeral_container_statuses
                .as_ref()
                .and_then(|list| list.iter().find(|c| c.name == name))
        })
}

fn state_string(state: &ContainerState) -> String {
    if state.running.is_some() {
        return "Running".to_string();
    }
    if let Some(waiting) = &state.waiting {
        let reason = waiting.reason.clone().unwrap_or_else(|| "Waiting".into());
        return format!("Waiting {reason}");
    }
    if let Some(terminated) = &state.terminated {
        let reason = terminated
            .reason
            .clone()
            .unwrap_or_else(|| format!("ExitCode:{}", terminated.exit_code));
        return format!("Terminated {reason} ({})", terminated.exit_code);
    }
    "Unknown".to_string()
}

fn sum_resource(
    containers: &[Container],
    key: &str,
    limits: bool,
    parse: fn(&str) -> Option<u64>,
) -> Option<u64> {
    let mut total = 0u64;
    let mut any = false;
    for container in containers {
        if let Some(value) = resource_of(&container.resources, key, limits, parse) {
            total = total.saturating_add(value);
            any = true;
        }
    }
    any.then_some(total)
}

fn resource_of(
    resources: &Option<k8s_openapi::api::core::v1::ResourceRequirements>,
    key: &str,
    limits: bool,
    parse: fn(&str) -> Option<u64>,
) -> Option<u64> {
    let resources = resources.as_ref()?;
    let map = if limits {
        resources.limits.as_ref()
    } else {
        resources.requests.as_ref()
    }?;
    let quantity = map.get(key)?;
    parse(&quantity.0)
}

fn port_strings(ports: &Option<Vec<ContainerPort>>) -> Vec<String> {
    ports
        .as_ref()
        .map(|list| {
            list.iter()
                .map(|port| {
                    let proto = port.protocol.clone().unwrap_or_else(|| "TCP".into());
                    match &port.name {
                        Some(name) if !name.is_empty() => {
                            format!("{name}:{}/{}", port.container_port, proto)
                        }
                        _ => format!("{}/{}", port.container_port, proto),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn env_pairs(env: &Option<Vec<EnvVar>>) -> Vec<(String, String)> {
    let Some(env) = env else {
        return Vec::new();
    };
    env.iter()
        .take(40)
        .map(|item| {
            let value = if let Some(value) = &item.value {
                value.clone()
            } else if item.value_from.is_some() {
                "<valueFrom>".to_string()
            } else {
                String::new()
            };
            (item.name.clone(), value)
        })
        .collect()
}

fn mount_strings(mounts: &Option<Vec<VolumeMount>>) -> Vec<String> {
    mounts
        .as_ref()
        .map(|list| {
            list.iter()
                .map(|mount| {
                    if mount.read_only.unwrap_or(false) {
                        format!("{} → {} (ro)", mount.name, mount.mount_path)
                    } else {
                        format!("{} → {}", mount.name, mount.mount_path)
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn map_pairs(
    map: &Option<BTreeMap<String, String>>,
    limit: usize,
    skip_bulky: bool,
) -> Vec<(String, String)> {
    let Some(map) = map else {
        return Vec::new();
    };
    map.iter()
        .filter(|(key, value)| {
            !(skip_bulky && (key.contains("last-applied-configuration") || value.len() > 180))
        })
        .take(limit)
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn node_status(node: &Node) -> String {
    let unschedulable = node
        .spec
        .as_ref()
        .and_then(|spec| spec.unschedulable)
        .unwrap_or(false);
    let ready = node
        .status
        .as_ref()
        .and_then(|status| status.conditions.as_ref())
        .and_then(|conditions| conditions.iter().find(|c| c.type_ == "Ready"))
        .map(|condition| condition.status == "True")
        .unwrap_or(false);
    match (ready, unschedulable) {
        (true, false) => "Ready".to_string(),
        (true, true) => "Ready,SchedulingDisabled".to_string(),
        (false, true) => "NotReady,SchedulingDisabled".to_string(),
        (false, false) => "NotReady".to_string(),
    }
}

fn node_roles(labels: &Option<BTreeMap<String, String>>) -> String {
    let Some(labels) = labels else {
        return "<none>".to_string();
    };
    let mut roles = labels
        .keys()
        .filter_map(|key| key.strip_prefix("node-role.kubernetes.io/"))
        .filter(|role| !role.is_empty())
        .map(|role| role.to_string())
        .collect::<Vec<_>>();
    if let Some(role) = labels.get("kubernetes.io/role")
        && !role.is_empty()
    {
        roles.push(role.clone());
    }
    roles.sort();
    roles.dedup();
    if roles.is_empty() {
        "<none>".to_string()
    } else {
        roles.join(",")
    }
}

fn alloc_qty(node: &Node, key: &str, parse: fn(&str) -> Option<u64>) -> Option<u64> {
    let status = node.status.as_ref()?;
    let map = status.allocatable.as_ref().or(status.capacity.as_ref())?;
    parse(&map.get(key)?.0)
}

fn external_ips(svc: &Service) -> String {
    let mut parts = Vec::new();
    if let Some(ips) = svc.spec.as_ref().and_then(|spec| spec.external_ips.clone()) {
        parts.extend(ips);
    }
    if let Some(ingress) = svc
        .status
        .as_ref()
        .and_then(|status| status.load_balancer.as_ref())
        .and_then(|lb| lb.ingress.clone())
    {
        for item in ingress {
            if let Some(ip) = item.ip {
                parts.push(ip);
            } else if let Some(host) = item.hostname {
                parts.push(host);
            }
        }
    }
    if parts.is_empty() {
        "-".to_string()
    } else {
        parts.join(",")
    }
}

fn service_ports(svc: &Service) -> String {
    let Some(ports) = svc.spec.as_ref().and_then(|spec| spec.ports.as_ref()) else {
        return "-".to_string();
    };
    if ports.is_empty() {
        return "-".to_string();
    }
    ports
        .iter()
        .map(|port| {
            let proto = port.protocol.clone().unwrap_or_else(|| "TCP".into());
            let target = port.target_port.as_ref().map(|value| match value {
                IntOrString::Int(number) => number.to_string(),
                IntOrString::String(text) => text.clone(),
            });
            match target {
                Some(target) if target != port.port.to_string() => {
                    format!("{}:{target}/{proto}", port.port)
                }
                _ => format!("{}/{proto}", port.port),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn pvc_item(claim: &PersistentVolumeClaim) -> Option<(String, VolumeRow)> {
    let name = claim.name_any();
    if name.is_empty() {
        return None;
    }
    let spec = claim.spec.as_ref();
    let status = claim.status.as_ref();
    let capacity = status
        .and_then(|status| status.capacity.as_ref())
        .map(storage_qty)
        .filter(|value| value != "-")
        .or_else(|| {
            spec.and_then(|spec| spec.resources.as_ref())
                .and_then(|resources| resources.requests.as_ref())
                .map(storage_qty)
        })
        .unwrap_or_else(|| "-".into());
    let row = VolumeRow {
        kind: "PVC".into(),
        namespace: claim.namespace().unwrap_or_default(),
        name,
        status: status
            .and_then(|status| status.phase.clone())
            .unwrap_or_else(|| "Pending".into()),
        capacity,
        access: access_modes(spec.and_then(|spec| spec.access_modes.as_ref())),
        class_name: spec
            .and_then(|spec| spec.storage_class_name.clone())
            .unwrap_or_else(|| "-".into()),
        detail: spec
            .and_then(|spec| spec.volume_name.clone())
            .unwrap_or_else(|| "unbound".into()),
        created: created(&claim.metadata),
    };
    Some((row.key(), row))
}

pub fn pv_item(volume: &PersistentVolume) -> Option<(String, VolumeRow)> {
    let name = volume.name_any();
    if name.is_empty() {
        return None;
    }
    let spec = volume.spec.as_ref();
    let claim = spec.and_then(|spec| spec.claim_ref.as_ref()).map(|claim| {
        let namespace = claim.namespace.clone().unwrap_or_default();
        let name = claim.name.clone().unwrap_or_default();
        if namespace.is_empty() {
            name
        } else {
            format!("{namespace}/{name}")
        }
    });
    let row = VolumeRow {
        kind: "PV".into(),
        namespace: "-".into(),
        name,
        status: volume
            .status
            .as_ref()
            .and_then(|status| status.phase.clone())
            .unwrap_or_else(|| "Pending".into()),
        capacity: spec
            .and_then(|spec| spec.capacity.as_ref())
            .map(storage_qty)
            .unwrap_or_else(|| "-".into()),
        access: access_modes(spec.and_then(|spec| spec.access_modes.as_ref())),
        class_name: spec
            .and_then(|spec| spec.storage_class_name.clone())
            .unwrap_or_else(|| "-".into()),
        detail: claim.unwrap_or_else(|| {
            spec.and_then(|spec| spec.persistent_volume_reclaim_policy.clone())
                .unwrap_or_else(|| "-".into())
        }),
        created: created(&volume.metadata),
    };
    Some((row.key(), row))
}

pub fn storage_class_item(class: &StorageClass) -> Option<(String, VolumeRow)> {
    let name = class.name_any();
    if name.is_empty() {
        return None;
    }
    let default = class
        .metadata
        .annotations
        .as_ref()
        .and_then(|notes| {
            notes
                .get("storageclass.kubernetes.io/is-default-class")
                .or_else(|| notes.get("storageclass.beta.kubernetes.io/is-default-class"))
        })
        .is_some_and(|value| value == "true");
    let row = VolumeRow {
        kind: "Class".into(),
        namespace: "-".into(),
        name,
        status: if default {
            "Default".into()
        } else {
            "Class".into()
        },
        capacity: "-".into(),
        access: class
            .volume_binding_mode
            .clone()
            .unwrap_or_else(|| "Immediate".into()),
        class_name: class
            .reclaim_policy
            .clone()
            .unwrap_or_else(|| "Delete".into()),
        detail: class.provisioner.clone(),
        created: created(&class.metadata),
    };
    Some((row.key(), row))
}

pub fn attachment_item(attachment: &VolumeAttachment) -> Option<(String, VolumeRow)> {
    let name = attachment.name_any();
    if name.is_empty() {
        return None;
    }
    let status = match &attachment.status {
        Some(status) if status.attach_error.is_some() || status.detach_error.is_some() => "Error",
        Some(status) if status.attached => "Attached",
        Some(_) => "Detached",
        None => "Pending",
    };
    let volume = attachment
        .spec
        .source
        .persistent_volume_name
        .clone()
        .unwrap_or_else(|| "inline".into());
    let row = VolumeRow {
        kind: "Drive".into(),
        namespace: "-".into(),
        name,
        status: status.into(),
        capacity: "-".into(),
        access: "-".into(),
        class_name: attachment.spec.attacher.clone(),
        detail: format!("{} · {volume}", attachment.spec.node_name),
        created: created(&attachment.metadata),
    };
    Some((row.key(), row))
}

pub fn csi_driver_item(driver: &CSIDriver) -> Option<(String, VolumeRow)> {
    let name = driver.name_any();
    if name.is_empty() {
        return None;
    }
    let attach = driver.spec.attach_required.unwrap_or(true);
    let row = VolumeRow {
        kind: "CSI".into(),
        namespace: "-".into(),
        name,
        status: if attach { "Attach" } else { "Mount" }.into(),
        capacity: "-".into(),
        access: driver
            .spec
            .fs_group_policy
            .clone()
            .unwrap_or_else(|| "-".into()),
        class_name: "-".into(),
        detail: if driver.spec.pod_info_on_mount.unwrap_or(false) {
            "pod info on mount".into()
        } else {
            "driver".into()
        },
        created: created(&driver.metadata),
    };
    Some((row.key(), row))
}

pub fn certificate_item(cert: &CmCertificate) -> Option<(String, CertRow)> {
    cm_row(
        "Cert",
        &cert.metadata,
        &cert.spec,
        &cert.status,
        false,
        cert_names(&cert.spec),
        cert_issuer(&cert.spec),
    )
}

pub fn certificate_request_item(req: &CmCertificateRequest) -> Option<(String, CertRow)> {
    cm_row(
        "Request",
        &req.metadata,
        &req.spec,
        &req.status,
        false,
        cert_names(&req.spec),
        cert_issuer(&req.spec),
    )
}

pub fn issuer_item(issuer: &CmIssuer) -> Option<(String, CertRow)> {
    cm_row(
        "Issuer",
        &issuer.metadata,
        &issuer.spec,
        &issuer.status,
        false,
        String::new(),
        issuer_flavor(&issuer.spec),
    )
}

pub fn cluster_issuer_item(issuer: &CmClusterIssuer) -> Option<(String, CertRow)> {
    cm_row(
        "Cluster",
        &issuer.metadata,
        &issuer.spec,
        &issuer.status,
        true,
        String::new(),
        issuer_flavor(&issuer.spec),
    )
}

pub fn order_item(order: &CmOrder) -> Option<(String, CertRow)> {
    cm_row(
        "Order",
        &order.metadata,
        &order.spec,
        &order.status,
        false,
        cert_names(&order.spec),
        cert_issuer(&order.spec),
    )
}

pub fn challenge_item(challenge: &CmChallenge) -> Option<(String, CertRow)> {
    cm_row(
        "Challenge",
        &challenge.metadata,
        &challenge.spec,
        &challenge.status,
        false,
        if challenge.spec.dns_name.is_empty() {
            challenge.spec.common_name.clone()
        } else {
            challenge.spec.dns_name.clone()
        },
        cert_issuer(&challenge.spec),
    )
}

pub fn csr_item(csr: &CertificateSigningRequest) -> Option<(String, CertRow)> {
    let name = csr.name_any();
    if name.is_empty() {
        return None;
    }
    let usages = csr
        .spec
        .usages
        .as_ref()
        .map(|items| items.join(", "))
        .unwrap_or_default();
    let row = CertRow {
        kind: "CSR".into(),
        namespace: "-".into(),
        name,
        status: csr_status(csr),
        issuer: csr.spec.signer_name.clone(),
        secret: "-".into(),
        expires: "-".into(),
        names: if usages.is_empty() {
            "-".into()
        } else {
            usages
        },
        created: created(&csr.metadata),
    };
    Some((row.key(), row))
}

pub fn tls_secret_item(secret: &Secret) -> Option<(String, CertRow)> {
    if secret.type_.as_deref() != Some("kubernetes.io/tls") {
        return None;
    }
    let name = secret.name_any();
    if name.is_empty() {
        return None;
    }
    let notes = secret.metadata.annotations.as_ref();
    let names = notes
        .and_then(|notes| notes.get("cert-manager.io/alt-names"))
        .cloned()
        .or_else(|| {
            notes
                .and_then(|notes| notes.get("cert-manager.io/common-name"))
                .cloned()
        })
        .unwrap_or_else(|| "-".into());
    let issuer = notes
        .and_then(|notes| notes.get("cert-manager.io/issuer-name"))
        .cloned()
        .unwrap_or_else(|| "-".into());
    let row = CertRow {
        kind: "TLS".into(),
        namespace: secret.namespace().unwrap_or_default(),
        name,
        status: "Secret".into(),
        issuer,
        secret: "-".into(),
        expires: "-".into(),
        names,
        created: created(&secret.metadata),
    };
    Some((row.key(), row))
}

pub fn cert_msg(kind: String) -> impl Fn(Vec<CertRow>) -> K8sMsg {
    move |mut rows| {
        rows.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
        K8sMsg::Certs {
            kind: kind.clone(),
            rows,
        }
    }
}

fn cm_row(
    kind: &str,
    meta: &k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta,
    spec: &CmSpec,
    status: &CmStatus,
    cluster: bool,
    names: String,
    issuer: String,
) -> Option<(String, CertRow)> {
    let name = meta.name.clone().unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let namespace = if cluster {
        "-".into()
    } else {
        meta.namespace.clone().unwrap_or_default()
    };
    let secret = if spec.secret_name.is_empty() {
        "-".into()
    } else {
        spec.secret_name.clone()
    };
    let row = CertRow {
        kind: kind.into(),
        namespace,
        name,
        status: cm_status(status),
        issuer: if issuer.is_empty() {
            "-".into()
        } else {
            issuer
        },
        secret,
        expires: expiry(&status.not_after),
        names: if names.is_empty() { "-".into() } else { names },
        created: created(meta),
    };
    Some((row.key(), row))
}

fn cert_names(spec: &CmSpec) -> String {
    if !spec.dns_names.is_empty() {
        spec.dns_names.join(", ")
    } else if !spec.dns_name.is_empty() {
        spec.dns_name.clone()
    } else {
        spec.common_name.clone()
    }
}

fn cert_issuer(spec: &CmSpec) -> String {
    if spec.issuer_ref.name.is_empty() {
        return String::new();
    }
    if spec.issuer_ref.kind.is_empty() || spec.issuer_ref.kind == "Issuer" {
        spec.issuer_ref.name.clone()
    } else {
        format!("{} {}", spec.issuer_ref.kind, spec.issuer_ref.name)
    }
}

fn issuer_flavor(spec: &CmSpec) -> String {
    if spec.acme.is_some() {
        "ACME".into()
    } else if spec.ca.is_some() {
        "CA".into()
    } else if spec.self_signed.is_some() {
        "Self-signed".into()
    } else if spec.vault.is_some() {
        "Vault".into()
    } else if spec.venafi.is_some() {
        "Venafi".into()
    } else {
        "Issuer".into()
    }
}

fn cm_status(status: &CmStatus) -> String {
    if is_expired(&status.not_after) {
        return "Expired".into();
    }
    if !status.state.is_empty() {
        return title_word(&status.state);
    }
    match status.conditions.iter().find(|cond| cond.type_ == "Ready") {
        Some(cond) if cond.status == "True" => "Ready".into(),
        Some(cond) if !cond.reason.is_empty() => cond.reason.clone(),
        Some(_) => "NotReady".into(),
        None => "Pending".into(),
    }
}

fn csr_status(csr: &CertificateSigningRequest) -> String {
    let conditions = csr
        .status
        .as_ref()
        .and_then(|status| status.conditions.as_ref());
    let marked = |name: &str| {
        conditions
            .into_iter()
            .flatten()
            .any(|cond| cond.type_ == name && cond.status == "True")
    };
    if marked("Denied") {
        "Denied".into()
    } else if marked("Failed") {
        "Failed".into()
    } else if csr
        .status
        .as_ref()
        .and_then(|status| status.certificate.as_ref())
        .is_some()
    {
        "Issued".into()
    } else if marked("Approved") {
        "Approved".into()
    } else {
        "Pending".into()
    }
}

fn expiry(value: &str) -> String {
    value
        .split('T')
        .next()
        .filter(|part| !part.is_empty())
        .unwrap_or("-")
        .to_string()
}

fn is_expired(value: &str) -> bool {
    let Ok(time) = chrono::DateTime::parse_from_rfc3339(value) else {
        return false;
    };
    time < chrono::Utc::now()
}

fn title_word(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

pub fn volume_msg(kind: String) -> impl Fn(Vec<VolumeRow>) -> K8sMsg {
    move |mut rows| {
        rows.sort_by(|a, b| (&a.namespace, &a.name).cmp(&(&b.namespace, &b.name)));
        K8sMsg::Volumes {
            kind: kind.clone(),
            rows,
        }
    }
}

fn created(
    meta: &k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta,
) -> Option<DateTime<Utc>> {
    meta.creation_timestamp
        .as_ref()
        .and_then(|time| k8s_datetime(&time.0))
}

pub(crate) fn k8s_datetime(time: &impl std::fmt::Display) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(&time.to_string())
        .ok()
        .map(|parsed| parsed.with_timezone(&Utc))
}

fn storage_qty(map: &BTreeMap<String, Quantity>) -> String {
    map.get("storage")
        .map(|quantity| quantity.0.clone())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "-".into())
}

fn access_modes(modes: Option<&Vec<String>>) -> String {
    let Some(modes) = modes else {
        return "-".into();
    };
    if modes.is_empty() {
        return "-".into();
    }
    modes
        .iter()
        .map(|mode| match mode.as_str() {
            "ReadWriteOnce" => "RWO",
            "ReadOnlyMany" => "ROX",
            "ReadWriteMany" => "RWX",
            "ReadWriteOncePod" => "RWOP",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn event_time(ev: &Event) -> Option<DateTime<Utc>> {
    ev.last_timestamp
        .as_ref()
        .and_then(|time| k8s_datetime(&time.0))
        .or_else(|| {
            ev.event_time
                .as_ref()
                .and_then(|time| k8s_datetime(&time.0))
        })
        .or_else(|| {
            ev.metadata
                .creation_timestamp
                .as_ref()
                .and_then(|time| k8s_datetime(&time.0))
        })
        .or_else(|| {
            ev.first_timestamp
                .as_ref()
                .and_then(|time| k8s_datetime(&time.0))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use k8s_openapi::api::apps::v1::{
        DeploymentSpec, DeploymentStatus, StatefulSetSpec, StatefulSetStatus,
    };
    use k8s_openapi::api::core::v1::{
        ContainerStateTerminated, ContainerStateWaiting, PodSpec, PodStatus,
    };
    use k8s_openapi::apimachinery::pkg::apis::meta::v1::ObjectMeta;

    fn container(name: &str) -> Container {
        Container {
            name: name.into(),
            ..Default::default()
        }
    }

    fn named(name: &str) -> ObjectMeta {
        ObjectMeta {
            name: Some(name.into()),
            namespace: Some("shop".into()),
            ..Default::default()
        }
    }

    #[test]
    fn ready_counts_against_the_replicas_asked_for() {
        let deployment = Deployment {
            metadata: named("api"),
            spec: DeploymentSpec {
                replicas: Some(5),
                ..Default::default()
            },
            status: Some(DeploymentStatus {
                replicas: Some(2),
                ready_replicas: Some(2),
                ..Default::default()
            }),
        };
        let (_, row) = deployment_item(&deployment).expect("deployment");
        assert_eq!(row.ready, "2/5");

        let stateful = StatefulSet {
            metadata: named("db"),
            spec: StatefulSetSpec {
                replicas: Some(3),
                ..Default::default()
            },
            status: Some(StatefulSetStatus {
                replicas: 1,
                ready_replicas: Some(1),
                ..Default::default()
            }),
        };
        let (_, row) = stateful_item(&stateful).expect("statefulset");
        assert_eq!(row.ready, "1/3");
    }

    #[test]
    fn crash_restart_points_at_previous_container_logs() {
        let pod = Pod {
            metadata: ObjectMeta {
                name: Some("api-0".into()),
                namespace: Some("shop".into()),
                ..Default::default()
            },
            spec: Some(PodSpec {
                init_containers: Some(vec![container("migrate")]),
                containers: vec![container("api"), container("sidecar")],
                ..Default::default()
            }),
            status: Some(PodStatus {
                phase: Some("Running".into()),
                init_container_statuses: Some(vec![ContainerStatus {
                    name: "migrate".into(),
                    restart_count: 0,
                    ..Default::default()
                }]),
                container_statuses: Some(vec![
                    ContainerStatus {
                        name: "api".into(),
                        restart_count: 4,
                        state: Some(ContainerState {
                            waiting: Some(ContainerStateWaiting {
                                reason: Some("CrashLoopBackOff".into()),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        last_state: Some(ContainerState {
                            terminated: Some(ContainerStateTerminated {
                                exit_code: 137,
                                reason: Some("OOMKilled".into()),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    ContainerStatus {
                        name: "sidecar".into(),
                        restart_count: 0,
                        ..Default::default()
                    },
                ]),
                ..Default::default()
            }),
        };
        let (_, (row, detail)) = pod_item(&pod).expect("pod");
        assert_eq!(row.status, "CrashLoopBackOff");
        assert_eq!(row.crash_container.as_deref(), Some("api"));
        assert_eq!(row.default_log_container(), "api");
        assert!(row.prefers_previous_logs());
        assert_eq!(row.log_containers, vec!["migrate", "api", "sidecar"]);
        assert_eq!(row.containers, vec!["api", "sidecar"]);
        assert_eq!(row.last_terminated.as_deref(), Some("OOMKilled"));
        assert_eq!(row.last_exit, Some(137));
        assert!(
            detail
                .containers
                .iter()
                .any(|item| item.init && item.name == "migrate")
        );
    }
}
