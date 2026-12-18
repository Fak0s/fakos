use futures::TryStreamExt;
use futures::io::AsyncBufReadExt;
use kube::Client;
use kube::api::{Api, LogParams};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::model::{K8sMsg, LogRequest, parse_log_line};

pub fn spawn(client: Client, req: LogRequest, tx: mpsc::Sender<K8sMsg>, cancel: CancellationToken) {
    tokio::spawn(async move {
        let pane_id = req.pane_id;
        if let Err(err) = stream(client, req.clone(), &tx, &cancel).await
            && !cancel.is_cancelled()
        {
            let _ = tx.send(K8sMsg::Error(log_error(&err, req.previous))).await;
        }
        let _ = tx.send(K8sMsg::LogEnded { pane_id }).await;
    });
}

async fn stream(
    client: Client,
    req: LogRequest,
    tx: &mpsc::Sender<K8sMsg>,
    cancel: &CancellationToken,
) -> anyhow::Result<()> {
    let api: Api<k8s_openapi::api::core::v1::Pod> = Api::namespaced(client, &req.namespace);
    let mut params = LogParams {
        container: None,
        follow: !req.previous,
        limit_bytes: None,
        pretty: false,
        previous: req.previous,
        since_seconds: None,
        since_time: None,
        tail_lines: Some(400),
        timestamps: true,
    };
    if !req.container.is_empty() {
        params.container = Some(req.container.clone());
    }
    let mut lines = api.log_stream(&req.pod, &params).await?.lines();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            line = lines.try_next() => {
                match line {
                    Ok(Some(text)) => {
                        let parsed = parse_log_line(&text);
                        if tx.send(K8sMsg::LogLine { pane_id: req.pane_id, line: parsed }).await.is_err() {
                            return Ok(());
                        }
                    }
                    Ok(None) => return Ok(()),
                    Err(err) => return Err(err.into()),
                }
            }
        }
    }
}

fn log_error(err: &anyhow::Error, previous: bool) -> String {
    let text = err.to_string();
    if previous
        && (text.contains("previous terminated container")
            || text.contains("previous container")
            || text.to_ascii_lowercase().contains("not found"))
    {
        "logs: no previous container logs".into()
    } else {
        format!("logs: {err}")
    }
}
