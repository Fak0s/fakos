use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Context;
use k8s_openapi::api::core::v1::Namespace;
use kube::api::{Api, ListParams};
use kube::config::{KubeConfigOptions, Kubeconfig};
use kube::{Client, Config};
use tokio::sync::{RwLock, mpsc};
use tokio_util::sync::CancellationToken;

use super::{catalog, debug, kubectl, logs, metrics, watcher};
use crate::model::{Command, K8sMsg, SessionInfo};

pub type ClientHandle = Arc<RwLock<Option<Client>>>;

struct Supervisor {
    rx: mpsc::Receiver<Command>,
    tx: mpsc::Sender<K8sMsg>,
    clients: ClientHandle,
    session: CancellationToken,
    compare: HashMap<u64, CancellationToken>,
    single: Option<CancellationToken>,
    forwards: HashMap<u64, CancellationToken>,
    command: Option<CancellationToken>,
    api_watch: Option<CancellationToken>,
    next_forward: u64,
    context: String,
    kubeconfig: Option<Kubeconfig>,
}

pub fn spawn() -> (mpsc::Sender<Command>, mpsc::Receiver<K8sMsg>, ClientHandle) {
    let (cmd_tx, cmd_rx) = mpsc::channel(64);
    let (msg_tx, msg_rx) = mpsc::channel(512);
    let clients = Arc::new(RwLock::new(None));
    let supervisor = Supervisor {
        rx: cmd_rx,
        tx: msg_tx,
        clients: clients.clone(),
        session: CancellationToken::new(),
        compare: HashMap::new(),
        single: None,
        forwards: HashMap::new(),
        command: None,
        api_watch: None,
        next_forward: 0,
        context: String::new(),
        kubeconfig: None,
    };
    tokio::spawn(supervisor.run());
    (cmd_tx, msg_rx, clients)
}

impl Supervisor {
    async fn run(mut self) {
        if let Err(err) = self.boot().await {
            let _ = self.tx.send(K8sMsg::Error(format!("cluster: {err}"))).await;
        }
        while let Some(command) = self.rx.recv().await {
            if let Err(err) = self.handle(command).await {
                let _ = self.tx.send(K8sMsg::Error(err.to_string())).await;
            }
        }
    }

    async fn boot(&mut self) -> anyhow::Result<()> {
        match Kubeconfig::read() {
            Ok(kc) => {
                self.kubeconfig = Some(kc);
                let context = self.initial_context();
                let namespace = self.namespace_for(&context);
                self.apply_context(context, namespace).await
            }
            Err(config_err) => match Config::incluster() {
                Ok(config) => {
                    let client = Client::try_from(config)?;
                    self.connect(
                        client,
                        "in-cluster".to_string(),
                        "default".to_string(),
                        vec!["in-cluster".to_string()],
                        true,
                    )
                    .await
                }
                Err(_) => Err(config_err.into()),
            },
        }
    }

    async fn handle(&mut self, command: Command) -> anyhow::Result<()> {
        match command {
            Command::SwitchContext(context) => {
                if let Ok(kc) = Kubeconfig::read() {
                    self.kubeconfig = Some(kc);
                }
                let namespace = self.namespace_for(&context);
                self.apply_context(context, namespace).await?;
            }
            Command::SwitchNamespace(namespace) => {
                let client = self.current_client().await?;
                let contexts = self.context_names();
                let context = self.context.clone();
                self.connect(client, context, namespace, contexts, false)
                    .await?;
            }
            Command::SyncCompare(requests) => {
                let client = self.current_client().await?;
                self.stop_compare();
                for req in requests {
                    self.start_log(client.clone(), req, true);
                }
            }
            Command::StartSingle(req) => {
                let client = self.current_client().await?;
                self.start_log(client, req, false);
            }
            Command::StopSingle => self.stop_single(),
            Command::RestartPane(req) => {
                let client = self.current_client().await?;
                let compare = req.pane_id != 0;
                if compare {
                    if let Some(token) = self.compare.remove(&req.pane_id) {
                        token.cancel();
                    }
                } else {
                    self.stop_single();
                }
                self.start_log(client, req, compare);
            }
            Command::StopPane(id) => {
                if id == 0 {
                    self.stop_single();
                } else if let Some(token) = self.compare.remove(&id) {
                    token.cancel();
                }
            }
            Command::StartForward(req) => {
                let client = self.current_client().await?;
                self.next_forward = self.next_forward.saturating_add(1);
                let id = self.next_forward;
                let token = CancellationToken::new();
                debug::spawn_forward(client, req, id, self.tx.clone(), token.clone());
                self.forwards.insert(id, token);
            }
            Command::StopForward(id) => {
                if let Some(token) = self.forwards.remove(&id) {
                    token.cancel();
                }
            }
            Command::LaunchDebug(req) => {
                let client = self.current_client().await?;
                match debug::launch_debug(client, req).await {
                    Ok(name) => {
                        let _ = self
                            .tx
                            .send(K8sMsg::Notice(format!(
                                "ephemeral container {name} started — press e for a shell"
                            )))
                            .await;
                    }
                    Err(err) => {
                        let _ = self.tx.send(K8sMsg::Error(format!("debug: {err}"))).await;
                    }
                }
            }
            Command::Exec(req) => {
                if req.command.trim().is_empty() {
                    return Ok(());
                }
                self.stop_command();
                let token = CancellationToken::new();
                self.command = Some(token.clone());
                let client = match self.current_client().await {
                    Ok(client) => client,
                    Err(err) => {
                        self.command = None;
                        let _ = self.tx.send(K8sMsg::Error(format!("command: {err}"))).await;
                        let _ = self.tx.send(K8sMsg::CommandFinished(req.run_id)).await;
                        return Ok(());
                    }
                };
                let tx = self.tx.clone();
                let run_id = req.run_id;
                tokio::spawn(async move {
                    if let Err(err) = debug::capture_command(client, req, token, tx.clone()).await {
                        let _ = tx.send(K8sMsg::Error(format!("command: {err}"))).await;
                    }
                    let _ = tx.send(K8sMsg::CommandFinished(run_id)).await;
                });
            }
            Command::Kubectl(req) => {
                self.stop_command();
                let token = CancellationToken::new();
                self.command = Some(token.clone());
                let tx = self.tx.clone();
                let run_id = req.run_id;
                tokio::spawn(async move {
                    if let Err(err) = kubectl::run(req, token, tx.clone()).await {
                        let _ = tx.send(K8sMsg::Error(format!("kubectl: {err}"))).await;
                    }
                    let _ = tx.send(K8sMsg::CommandFinished(run_id)).await;
                });
            }
            Command::CancelKubectl => self.stop_command(),
            Command::Yaml(_) => {}
            Command::WatchApi(watch) => {
                let client = self.current_client().await?;
                self.start_api_watch(client, watch);
            }
        }
        Ok(())
    }

    async fn apply_context(&mut self, context: String, namespace: String) -> anyhow::Result<()> {
        let kc = self
            .kubeconfig
            .clone()
            .context("kubeconfig is not loaded")?;
        let config = Config::from_custom_kubeconfig(
            kc,
            &KubeConfigOptions {
                context: Some(context.clone()),
                cluster: None,
                user: None,
            },
        )
        .await?;
        let client = Client::try_from(config)?;
        let contexts = self.context_names();
        self.connect(client, context, namespace, contexts, true)
            .await
    }

    async fn connect(
        &mut self,
        client: Client,
        context: String,
        namespace: String,
        contexts: Vec<String>,
        new_cluster: bool,
    ) -> anyhow::Result<()> {
        self.session.cancel();
        self.session = CancellationToken::new();
        if let Some(token) = self.api_watch.take() {
            token.cancel();
        }
        self.stop_logs();
        self.stop_command();
        if new_cluster {
            self.stop_forwards();
        }
        {
            let mut slot = self.clients.write().await;
            *slot = Some(client.clone());
        }
        self.context = context.clone();
        let namespaces = match list_namespaces(&client).await {
            Ok(names) => names,
            Err(err) => {
                tracing::warn!(error = %err, "namespace list");
                Vec::new()
            }
        };
        let _ = self
            .tx
            .send(K8sMsg::Session(SessionInfo {
                context,
                contexts,
                namespace: namespace.clone(),
                namespaces,
            }))
            .await;
        watcher::spawn_all(
            client.clone(),
            &namespace,
            self.tx.clone(),
            self.session.clone(),
        );
        catalog::spawn_discovery(client.clone(), self.tx.clone(), self.session.child_token());
        metrics::spawn(
            client,
            namespace,
            self.tx.clone(),
            self.session.child_token(),
        );
        Ok(())
    }

    fn start_log(&mut self, client: Client, req: crate::model::LogRequest, compare: bool) {
        let token = CancellationToken::new();
        logs::spawn(client, req.clone(), self.tx.clone(), token.clone());
        if compare {
            if let Some(old) = self.compare.insert(req.pane_id, token) {
                old.cancel();
            }
        } else if let Some(old) = self.single.replace(token) {
            old.cancel();
        }
    }

    fn stop_logs(&mut self) {
        self.stop_compare();
        self.stop_single();
    }

    fn stop_compare(&mut self) {
        for (_, token) in self.compare.drain() {
            token.cancel();
        }
    }

    fn start_api_watch(&mut self, client: Client, watch: crate::model::ApiWatch) {
        if let Some(token) = self.api_watch.take() {
            token.cancel();
        }
        let token = CancellationToken::new();
        catalog::spawn_watch(
            client,
            watch,
            self.tx.clone(),
            token.clone(),
            self.session.clone(),
        );
        self.api_watch = Some(token);
    }

    fn stop_command(&mut self) {
        if let Some(token) = self.command.take() {
            token.cancel();
        }
    }

    fn stop_single(&mut self) {
        if let Some(token) = self.single.take() {
            token.cancel();
        }
    }

    fn stop_forwards(&mut self) {
        for (_, token) in self.forwards.drain() {
            token.cancel();
        }
    }

    async fn current_client(&self) -> anyhow::Result<Client> {
        self.clients
            .read()
            .await
            .clone()
            .context("not connected to a cluster")
    }

    fn initial_context(&self) -> String {
        let Some(kc) = &self.kubeconfig else {
            return String::new();
        };
        if let Some(current) = kc.current_context.clone().filter(|name| !name.is_empty()) {
            return current;
        }
        kc.contexts
            .first()
            .map(|ctx| ctx.name.clone())
            .unwrap_or_default()
    }

    fn context_names(&self) -> Vec<String> {
        let Some(kc) = &self.kubeconfig else {
            return Vec::new();
        };
        let mut names = kc
            .contexts
            .iter()
            .map(|ctx| ctx.name.clone())
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        names
    }

    fn namespace_for(&self, context: &str) -> String {
        self.kubeconfig
            .as_ref()
            .and_then(|kc| kc.contexts.iter().find(|ctx| ctx.name == context))
            .and_then(|ctx| ctx.context.as_ref())
            .and_then(|ctx| ctx.namespace.clone())
            .filter(|ns| !ns.is_empty())
            .unwrap_or_else(|| "default".to_string())
    }
}

async fn list_namespaces(client: &Client) -> anyhow::Result<Vec<String>> {
    let api: Api<Namespace> = Api::all(client.clone());
    let list = api.list(&ListParams::default()).await?;
    let mut names = list
        .items
        .iter()
        .filter_map(|ns| ns.metadata.name.clone())
        .collect::<Vec<_>>();
    names.sort();
    Ok(names)
}
