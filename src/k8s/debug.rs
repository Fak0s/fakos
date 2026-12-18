use std::time::Duration;

use anyhow::Context;
use k8s_openapi::api::apps::v1::{DaemonSet, Deployment, StatefulSet};
use k8s_openapi::api::certificates::v1::CertificateSigningRequest;
use k8s_openapi::api::core::v1::{
    Node, PersistentVolume, PersistentVolumeClaim, Pod, Secret, Service,
};
use k8s_openapi::api::storage::v1::{CSIDriver, StorageClass, VolumeAttachment};
use kube::Client;
use kube::api::{Api, ApiResource, AttachParams, DynamicObject, Patch, PatchParams, TerminalSize};
use kube::core::GroupVersionKind;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::model::{
    DebugRequest, ExecRequest, Forward, ForwardRequest, K8sMsg, YamlKind, YamlRequest,
};

pub async fn exec_shell(client: Client, req: &ExecRequest) -> anyhow::Result<()> {
    let api: Api<Pod> = Api::namespaced(client, &req.namespace);
    let mut params = AttachParams::interactive_tty();
    if !req.container.is_empty() {
        params = params.container(req.container.clone());
    }
    println!(
        "\n  fakos shell  {}/{}  {}",
        req.namespace,
        req.pod,
        if req.container.is_empty() {
            "default container"
        } else {
            req.container.as_str()
        }
    );
    println!("  detach with Ctrl-] or exit\n");

    let script = "if command -v bash >/dev/null 2>&1; then exec bash; else exec sh; fi".to_string();
    let argv = vec!["sh".to_string(), "-c".to_string(), script];
    let mut attached = api.exec(&req.pod, argv, &params).await?;
    let mut remote_in = attached.stdin().context("container did not accept stdin")?;
    let mut remote_out = attached
        .stdout()
        .context("container did not return stdout")?;
    if let Some(mut size_tx) = attached.terminal_size()
        && let Ok((width, height)) = crossterm::terminal::size()
    {
        let _ = size_tx.try_send(TerminalSize { width, height });
    }

    let mut user_in = tokio::io::stdin();
    let mut user_out = tokio::io::stdout();
    let mut in_buf = [0u8; 1024];
    let mut out_buf = [0u8; 8192];
    loop {
        tokio::select! {
            read = remote_out.read(&mut out_buf) => {
                match read {
                    Ok(0) => break,
                    Ok(n) => {
                        user_out.write_all(&out_buf[..n]).await?;
                        user_out.flush().await?;
                    }
                    Err(err) => {
                        tracing::debug!(error = %err, "exec stdout");
                        break;
                    }
                }
            }
            read = user_in.read(&mut in_buf) => {
                match read {
                    Ok(0) => break,
                    Ok(n) => {
                        if in_buf[..n].contains(&0x1d) {
                            break;
                        }
                        if remote_in.write_all(&in_buf[..n]).await.is_err() {
                            break;
                        }
                        let _ = remote_in.flush().await;
                    }
                    Err(err) => {
                        tracing::debug!(error = %err, "exec stdin");
                        break;
                    }
                }
            }
        }
    }
    attached.abort();
    let _ = tokio::time::timeout(Duration::from_secs(2), attached.join()).await;
    println!("\n  back to fakos\n");
    Ok(())
}

pub async fn capture_command(
    client: Client,
    req: ExecRequest,
    cancel: CancellationToken,
    tx: mpsc::Sender<K8sMsg>,
) -> anyhow::Result<()> {
    let api: Api<Pod> = Api::namespaced(client, &req.namespace);
    let mut params = AttachParams::default()
        .stdin(false)
        .stdout(true)
        .stderr(true)
        .tty(false)
        .max_stdout_buf_size(64 * 1024)
        .max_stderr_buf_size(64 * 1024);
    if !req.container.is_empty() {
        params = params.container(req.container.clone());
    }
    let mut attached = api
        .exec(
            &req.pod,
            vec![
                "sh".to_string(),
                "-c".to_string(),
                req.command.trim().to_string(),
            ],
            &params,
        )
        .await?;
    let mut stdout = attached
        .stdout()
        .context("container did not return stdout")?;
    let mut stderr = attached
        .stderr()
        .context("container did not return stderr")?;
    let mut out_buf = [0u8; 8192];
    let mut err_buf = [0u8; 8192];
    let mut stdout_open = true;
    let mut stderr_open = true;
    let run_id = req.run_id;
    loop {
        if !stdout_open && !stderr_open {
            break;
        }
        tokio::select! {
            _ = cancel.cancelled() => {
                attached.abort();
                let _ = tx
                    .send(K8sMsg::CommandChunk {
                        id: run_id,
                        text: "\n(cancelled)\n".to_string(),
                    })
                    .await;
                return Ok(());
            }
            read = stdout.read(&mut out_buf), if stdout_open => {
                match read {
                    Ok(0) | Err(_) => stdout_open = false,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&out_buf[..n]).into_owned();
                        if tx.send(K8sMsg::CommandChunk { id: run_id, text }).await.is_err() {
                            attached.abort();
                            return Ok(());
                        }
                    }
                }
            }
            read = stderr.read(&mut err_buf), if stderr_open => {
                match read {
                    Ok(0) | Err(_) => stderr_open = false,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&err_buf[..n]).into_owned();
                        if tx.send(K8sMsg::CommandChunk { id: run_id, text }).await.is_err() {
                            attached.abort();
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
    let _ = attached.join().await;
    Ok(())
}

pub async fn inspect_yaml(client: Client, req: &YamlRequest) -> anyhow::Result<()> {
    let yaml = fetch_yaml(&client, req).await?;
    let path = yaml_temp_path(req.kind.as_str(), &req.name);
    write_private(&path, yaml.as_bytes())?;
    let editor = editor_command()?;
    let status = tokio::process::Command::new(&editor[0])
        .args(&editor[1..])
        .arg(&path)
        .status()
        .await;
    let _ = std::fs::remove_file(&path);
    let status = status.with_context(|| format!("launch {}", editor[0]))?;
    if !status.success() {
        anyhow::bail!("{} exited with {status}", editor[0]);
    }
    Ok(())
}

fn yaml_temp_path(kind: &str, name: &str) -> std::path::PathBuf {
    let safe: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '.' {
                ch
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    std::env::temp_dir().join(format!(
        "fakos-{}-{}-{}-{}.yaml",
        std::process::id(),
        stamp,
        kind.to_ascii_lowercase(),
        safe
    ))
}

fn write_private(path: &std::path::Path, body: &[u8]) -> anyhow::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(body)?;
    Ok(())
}

fn editor_command() -> anyhow::Result<Vec<String>> {
    let raw = ["VISUAL", "EDITOR"]
        .into_iter()
        .find_map(|key| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_else(|| "vi".to_string());
    let parts = split_editor(&raw)?;
    if parts.is_empty() {
        anyhow::bail!("EDITOR is empty");
    }
    Ok(parts)
}

fn split_editor(raw: &str) -> anyhow::Result<Vec<String>> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut token = false;
    for ch in raw.chars() {
        if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            } else {
                current.push(ch);
            }
            token = true;
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                token = true;
            }
            ch if ch.is_whitespace() => {
                if token {
                    parts.push(std::mem::take(&mut current));
                    token = false;
                }
            }
            _ => {
                current.push(ch);
                token = true;
            }
        }
    }
    if quote.is_some() {
        anyhow::bail!("EDITOR has an unclosed quote");
    }
    if token {
        parts.push(current);
    }
    Ok(parts)
}

async fn fetch_yaml(client: &Client, req: &YamlRequest) -> anyhow::Result<String> {
    let yaml = match req.kind {
        YamlKind::Pod => {
            let api: Api<Pod> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::Deployment => {
            let api: Api<Deployment> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::StatefulSet => {
            let api: Api<StatefulSet> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::DaemonSet => {
            let api: Api<DaemonSet> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::Service => {
            let api: Api<Service> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::Node => {
            let api: Api<Node> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::PersistentVolumeClaim => {
            let api: Api<PersistentVolumeClaim> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::PersistentVolume => {
            let api: Api<PersistentVolume> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::StorageClass => {
            let api: Api<StorageClass> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::VolumeAttachment => {
            let api: Api<VolumeAttachment> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::CsiDriver => {
            let api: Api<CSIDriver> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::Certificate => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "Certificate",
                "certificates",
                &req.namespace,
                &req.name,
            )
            .await?
        }
        YamlKind::CertificateRequest => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "CertificateRequest",
                "certificaterequests",
                &req.namespace,
                &req.name,
            )
            .await?
        }
        YamlKind::Issuer => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "Issuer",
                "issuers",
                &req.namespace,
                &req.name,
            )
            .await?
        }
        YamlKind::ClusterIssuer => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "ClusterIssuer",
                "clusterissuers",
                "",
                &req.name,
            )
            .await?
        }
        YamlKind::Order => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "Order",
                "orders",
                &req.namespace,
                &req.name,
            )
            .await?
        }
        YamlKind::Challenge => {
            fetch_crd(
                client,
                "cert-manager.io",
                "v1",
                "Challenge",
                "challenges",
                &req.namespace,
                &req.name,
            )
            .await?
        }
        YamlKind::CertificateSigningRequest => {
            let api: Api<CertificateSigningRequest> = Api::all(client.clone());
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::TlsSecret => {
            let api: Api<Secret> = Api::namespaced(client.clone(), &req.namespace);
            yaml_serde::to_string(&api.get(&req.name).await?)?
        }
        YamlKind::Dynamic => {
            fetch_crd(
                client,
                &req.group,
                &req.version,
                &req.resource,
                &req.plural,
                &req.namespace,
                &req.name,
            )
            .await?
        }
    };
    Ok(yaml)
}

async fn fetch_crd(
    client: &Client,
    group: &str,
    version: &str,
    kind: &str,
    plural: &str,
    namespace: &str,
    name: &str,
) -> anyhow::Result<String> {
    let gvk = GroupVersionKind::gvk(group, version, kind);
    let resource = ApiResource::from_gvk_with_plural(&gvk, plural);
    let api: Api<DynamicObject> = if namespace.is_empty() {
        Api::all_with(client.clone(), &resource)
    } else {
        Api::namespaced_with(client.clone(), namespace, &resource)
    };
    Ok(yaml_serde::to_string(&api.get(name).await?)?)
}

pub async fn launch_debug(client: Client, req: DebugRequest) -> anyhow::Result<String> {
    let api: Api<Pod> = Api::namespaced(client, &req.namespace);
    let name = format!("fakos-debug-{}", chrono::Utc::now().timestamp());
    let mut container = serde_json::json!({
        "name": name,
        "image": req.image,
        "stdin": true,
        "tty": true,
        "command": ["sleep", "86400"],
    });
    if !req.target.is_empty() {
        container["targetContainerName"] = serde_json::Value::String(req.target.clone());
    }
    let body = serde_json::json!({
        "spec": {
            "ephemeralContainers": [container]
        }
    });
    api.patch_subresource(
        "ephemeralcontainers",
        &req.pod,
        &PatchParams::default(),
        &Patch::Strategic(body),
    )
    .await?;
    Ok(name)
}

pub fn spawn_forward(
    client: Client,
    req: ForwardRequest,
    id: u64,
    tx: mpsc::Sender<K8sMsg>,
    cancel: CancellationToken,
) {
    tokio::spawn(async move {
        if let Err(err) = serve(client, &req, id, &tx, &cancel).await
            && !cancel.is_cancelled()
        {
            let _ = tx
                .send(K8sMsg::Error(format!(
                    "port-forward {}:{} — {err}",
                    req.local_port, req.remote_port
                )))
                .await;
        }
        let _ = tx.send(K8sMsg::ForwardStopped(id)).await;
    });
}

async fn serve(
    client: Client,
    req: &ForwardRequest,
    id: u64,
    tx: &mpsc::Sender<K8sMsg>,
    cancel: &CancellationToken,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", req.local_port))
        .await
        .with_context(|| format!("bind 127.0.0.1:{}", req.local_port))?;
    tx.send(K8sMsg::ForwardStarted(Forward {
        id,
        namespace: req.namespace.clone(),
        pod: req.pod.clone(),
        local_port: req.local_port,
        remote_port: req.remote_port,
    }))
    .await?;
    let api: Api<Pod> = Api::namespaced(client, &req.namespace);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            accepted = listener.accept() => {
                let (mut socket, _) = accepted?;
                let api = api.clone();
                let pod = req.pod.clone();
                let remote = req.remote_port;
                let conn_cancel = cancel.child_token();
                tokio::spawn(async move {
                    if let Err(err) = bridge(api, &pod, remote, &mut socket, &conn_cancel).await {
                        tracing::debug!(error = %err, "port-forward connection ended");
                    }
                });
            }
        }
    }
}

async fn bridge(
    api: Api<Pod>,
    pod: &str,
    remote: u16,
    socket: &mut tokio::net::TcpStream,
    cancel: &CancellationToken,
) -> anyhow::Result<()> {
    let mut pf = api.portforward(pod, &[remote]).await?;
    let mut remote_stream = pf
        .take_stream(remote)
        .with_context(|| format!("pod port {remote} is not available"))?;
    tokio::select! {
        _ = cancel.cancelled() => {}
        result = tokio::io::copy_bidirectional(socket, &mut remote_stream) => {
            if let Err(err) = result {
                tracing::debug!(error = %err, "port-forward copy");
            }
        }
    }
    drop(remote_stream);
    pf.abort();
    Ok(())
}
