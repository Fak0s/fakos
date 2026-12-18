use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseEventKind};
use serde::{Deserialize, Serialize};

use crate::fuzzy::{FuzzyFinder, FuzzyHit};
use crate::model::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Help,
    Settings,
    Filter,
    Contexts,
    Namespaces,
    PickContainer,
    PortForward,
    Debug,
    Command,
    CommandOutput,
    AddPane,
    Logs,
    Describe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiFocus {
    Kinds,
    Objects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTarget {
    List,
    Single,
    Highlight,
}

#[derive(Clone, Debug)]
struct PaneSearchBackup {
    filter: String,
    regex: bool,
    case_sensitive: bool,
    only: bool,
    follow: bool,
    scroll_top: usize,
}

impl PaneSearchBackup {
    fn capture(pane: &LogPane) -> Self {
        Self {
            filter: pane.filter.clone(),
            regex: pane.search_regex,
            case_sensitive: pane.search_case,
            only: pane.search_only,
            follow: pane.follow,
            scroll_top: pane.scroll_top,
        }
    }

    fn restore(&self, pane: &mut LogPane) {
        pane.set_search(
            self.filter.clone(),
            self.regex,
            self.case_sensitive,
            self.only,
        );
        pane.follow = self.follow;
        pane.scroll_top = self.scroll_top;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickPurpose {
    Exec,
    Logs,
    PreviousLogs,
    Command,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandKind {
    Pod,
    Kubectl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescribeFocus {
    Spec,
    Events,
}

pub struct Toast {
    pub kind: ToastKind,
    pub text: String,
    pub until: Instant,
}

#[derive(Serialize, Deserialize)]
struct UserConfig {
    #[serde(default = "default_theme_name")]
    theme: String,
    #[serde(default)]
    favorites: Vec<String>,
    #[serde(default)]
    context: String,
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    view: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    selected: Vec<String>,
    #[serde(default)]
    pod: String,
    #[serde(default)]
    workload: String,
    #[serde(default)]
    node: String,
    #[serde(default)]
    service: String,
    #[serde(default)]
    event: String,
    #[serde(default)]
    volume: String,
    #[serde(default)]
    cert: String,
    #[serde(default)]
    api: String,
    #[serde(default)]
    api_object: String,
    #[serde(default)]
    api_crd: bool,
    #[serde(default)]
    compare: SavedCompare,
    #[serde(default)]
    logs: SavedPane,
    #[serde(default)]
    logs_open: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct SavedCompare {
    #[serde(default)]
    panes: Vec<SavedPane>,
    #[serde(default)]
    active: usize,
    #[serde(default)]
    sync: bool,
    #[serde(default = "yes")]
    grid: bool,
    #[serde(default)]
    highlight: String,
}

impl Default for SavedCompare {
    fn default() -> Self {
        Self {
            panes: Vec::new(),
            active: 0,
            sync: false,
            grid: true,
            highlight: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct SavedPane {
    #[serde(default)]
    namespace: String,
    #[serde(default)]
    pod: String,
    #[serde(default)]
    container: String,
    #[serde(default)]
    filter: String,
    #[serde(default)]
    search_regex: bool,
    #[serde(default)]
    search_case: bool,
    #[serde(default)]
    search_only: bool,
    #[serde(default = "yes")]
    show_error: bool,
    #[serde(default = "yes")]
    show_warn: bool,
    #[serde(default = "yes")]
    show_info: bool,
    #[serde(default = "yes")]
    show_debug: bool,
    #[serde(default = "yes")]
    follow: bool,
    #[serde(default)]
    wrap: bool,
    #[serde(default = "yes")]
    show_ts: bool,
    #[serde(default)]
    previous: bool,
}

impl Default for SavedPane {
    fn default() -> Self {
        Self {
            namespace: String::new(),
            pod: String::new(),
            container: String::new(),
            filter: String::new(),
            search_regex: false,
            search_case: false,
            search_only: false,
            show_error: true,
            show_warn: true,
            show_info: true,
            show_debug: true,
            follow: true,
            wrap: false,
            show_ts: true,
            previous: false,
        }
    }
}

fn volume_rank(kind: &str) -> u8 {
    match kind {
        "PVC" => 0,
        "PV" => 1,
        "Class" => 2,
        "Drive" => 3,
        "CSI" => 4,
        _ => 9,
    }
}

fn cert_rank(kind: &str) -> u8 {
    match kind {
        "Cert" => 0,
        "Request" => 1,
        "Issuer" => 2,
        "Cluster" => 3,
        "CSR" => 4,
        "TLS" => 5,
        "Order" => 6,
        "Challenge" => 7,
        _ => 9,
    }
}

fn yes() -> bool {
    true
}

fn default_config() -> UserConfig {
    UserConfig {
        theme: default_theme_name(),
        favorites: Vec::new(),
        context: String::new(),
        namespace: String::new(),
        view: String::new(),
        filter: String::new(),
        selected: Vec::new(),
        pod: String::new(),
        workload: String::new(),
        node: String::new(),
        service: String::new(),
        event: String::new(),
        volume: String::new(),
        cert: String::new(),
        api: String::new(),
        api_object: String::new(),
        api_crd: false,
        compare: SavedCompare::default(),
        logs: SavedPane::default(),
        logs_open: false,
    }
}

fn default_theme_name() -> String {
    "dark".to_string()
}

pub struct AppState {
    pub quit: bool,
    pub view: View,
    pub mode: Mode,
    pub theme: String,
    pub settings_cursor: usize,
    pub context: String,
    pub contexts: Vec<String>,
    pub favorites: Vec<String>,
    pub namespace: String,
    pub namespaces: Vec<String>,
    pub connected: bool,
    pub filter: String,
    pub pods: Vec<PodRow>,
    pub pod_details: HashMap<String, PodDetail>,
    pub deploys: Vec<WorkloadRow>,
    pub statefulsets: Vec<WorkloadRow>,
    pub daemonsets: Vec<WorkloadRow>,
    pub nodes: Vec<NodeRow>,
    pub services: Vec<ServiceRow>,
    pub events: Vec<EventRow>,
    pub volumes: Vec<VolumeRow>,
    pub certs: Vec<CertRow>,
    pub api_kinds: Vec<ApiKind>,
    pub api_objects: Vec<ApiObject>,
    pub api_focus: ApiFocus,
    pub api_crd_only: bool,
    pub api_loading: bool,
    pub api_ready: bool,
    pub pod_metrics: HashMap<String, LiveMetric>,
    pub node_metrics: HashMap<String, LiveMetric>,
    pub metrics_ok: bool,
    pub pod_cursor: usize,
    pub workload_cursor: usize,
    pub node_cursor: usize,
    pub service_cursor: usize,
    pub event_cursor: usize,
    pub volume_cursor: usize,
    pub cert_cursor: usize,
    pub api_cursor: usize,
    pub api_object_cursor: usize,
    pub selected: HashSet<String>,
    pub compare: LogCompareState,
    pub single: LogPane,
    pub forwards: Vec<Forward>,
    pub modal_query: String,
    pub modal_cursor: usize,
    pub modal_hits: Vec<FuzzyHit>,
    pub describe_focus: DescribeFocus,
    pub describe_spec_scroll: u16,
    pub describe_event_scroll: u16,
    pub pf_local: String,
    pub pf_remote: String,
    pub pf_field: u8,
    pub pf_cursor: usize,
    pub debug_image: usize,
    pub debug_container: usize,
    pub debug_focus: u8,
    pub command_kind: CommandKind,
    command_return: Mode,
    pub command_draft: String,
    pub kubectl_draft: String,
    pub command_shown: String,
    pub command_namespace: String,
    pub command_pod: String,
    pub command_container: String,
    pub command_lines: Vec<String>,
    command_partial: String,
    command_after_cr: bool,
    pub command_scroll: usize,
    pub command_running: bool,
    command_follow: bool,
    command_run: u64,
    pub toast: Option<Toast>,
    pub term_cols: u16,
    pub term_rows: u16,
    pub filter_draft: String,
    filter_backup: String,
    single_search_backup: Option<PaneSearchBackup>,
    compare_search_backup: Vec<PaneSearchBackup>,
    pub filter_target: FilterTarget,
    filter_return: Mode,
    help_return: Mode,
    pick_purpose: PickPurpose,
    pick_namespace: String,
    pick_pod: String,
    pick_containers: Vec<String>,
    pod_anchor: String,
    workload_anchor: String,
    node_anchor: String,
    service_anchor: String,
    event_anchor: String,
    volume_anchor: String,
    cert_anchor: String,
    api_anchor: String,
    api_object_anchor: String,
    api_watch_key: String,
    api_watch_hold: u8,
    fuzzy: FuzzyFinder,
    pub rain_tick: u64,
    pending_restore: bool,
    restore_context_ok: bool,
    restore_deadline: Option<Instant>,
    compare_needs_start: bool,
    logs_needs_start: bool,
    pending_commands: Vec<Command>,
    session_written: String,
    stashed_context: String,
    stashed_namespace: String,
}

impl AppState {
    pub fn new() -> Self {
        let config = load_config();
        let mut compare = LogCompareState {
            panes: Vec::new(),
            active: 0,
            sync: config.compare.sync,
            grid: config.compare.grid,
            highlight: config.compare.highlight.clone(),
            next_id: 1,
        };
        for saved in &config.compare.panes {
            if saved.pod.is_empty() {
                continue;
            }
            let id = compare.next_id;
            compare.next_id = compare.next_id.saturating_add(1);
            compare.panes.push(pane_from_saved(id, saved));
        }
        if !compare.panes.is_empty() {
            compare.active = config.compare.active.min(compare.panes.len() - 1);
        }
        let logs_open = config.logs_open && !config.logs.pod.is_empty();
        let single = if logs_open {
            pane_from_saved(0, &config.logs)
        } else {
            LogPane::new(0, String::new(), String::new(), String::new(), Vec::new())
        };
        let pending_restore = !config.context.is_empty() || !config.namespace.is_empty();
        let namespace = if !config.namespace.is_empty() {
            config.namespace.clone()
        } else if config.context.is_empty() {
            "default".to_string()
        } else {
            String::new()
        };
        let compare_needs_start = !compare.panes.is_empty();
        let mut app = Self {
            quit: false,
            view: View::from_id(&config.view),
            mode: if logs_open { Mode::Logs } else { Mode::Normal },
            theme: crate::theme::resolve(&config.theme).id.to_string(),
            settings_cursor: crate::theme::index_of(&config.theme),
            context: config.context,
            contexts: Vec::new(),
            favorites: config.favorites,
            namespace,
            namespaces: Vec::new(),
            connected: false,
            filter: config.filter,
            pods: Vec::new(),
            pod_details: HashMap::new(),
            deploys: Vec::new(),
            statefulsets: Vec::new(),
            daemonsets: Vec::new(),
            nodes: Vec::new(),
            services: Vec::new(),
            events: Vec::new(),
            volumes: Vec::new(),
            certs: Vec::new(),
            api_kinds: Vec::new(),
            api_objects: Vec::new(),
            api_focus: ApiFocus::Kinds,
            api_crd_only: config.api_crd,
            api_loading: false,
            api_ready: false,
            pod_metrics: HashMap::new(),
            node_metrics: HashMap::new(),
            metrics_ok: true,
            pod_cursor: 0,
            workload_cursor: 0,
            node_cursor: 0,
            service_cursor: 0,
            event_cursor: 0,
            volume_cursor: 0,
            cert_cursor: 0,
            api_cursor: 0,
            api_object_cursor: 0,
            selected: config.selected.into_iter().collect(),
            compare,
            single,
            forwards: Vec::new(),
            modal_query: String::new(),
            modal_cursor: 0,
            modal_hits: Vec::new(),
            describe_focus: DescribeFocus::Spec,
            describe_spec_scroll: 0,
            describe_event_scroll: 0,
            pf_local: "8080".to_string(),
            pf_remote: "8080".to_string(),
            pf_field: 0,
            pf_cursor: 0,
            debug_image: 0,
            debug_container: 0,
            debug_focus: 0,
            command_kind: CommandKind::Pod,
            command_return: Mode::Normal,
            command_draft: String::new(),
            kubectl_draft: String::new(),
            command_shown: String::new(),
            command_namespace: String::new(),
            command_pod: String::new(),
            command_container: String::new(),
            command_lines: Vec::new(),
            command_partial: String::new(),
            command_after_cr: false,
            command_scroll: 0,
            command_running: false,
            command_follow: true,
            command_run: 0,
            toast: None,
            term_cols: 80,
            term_rows: 24,
            filter_draft: String::new(),
            filter_backup: String::new(),
            single_search_backup: None,
            compare_search_backup: Vec::new(),
            filter_target: FilterTarget::List,
            filter_return: Mode::Normal,
            help_return: Mode::Normal,
            pick_purpose: PickPurpose::Logs,
            pick_namespace: String::new(),
            pick_pod: String::new(),
            pick_containers: Vec::new(),
            pod_anchor: config.pod,
            workload_anchor: config.workload,
            node_anchor: config.node,
            service_anchor: config.service,
            event_anchor: config.event,
            volume_anchor: config.volume,
            cert_anchor: config.cert,
            api_anchor: config.api,
            api_object_anchor: config.api_object,
            api_watch_key: String::new(),
            api_watch_hold: 0,
            fuzzy: FuzzyFinder::new(),
            rain_tick: 0,
            pending_restore,
            restore_context_ok: false,
            restore_deadline: pending_restore.then(|| Instant::now() + Duration::from_secs(20)),
            compare_needs_start,
            logs_needs_start: logs_open,
            pending_commands: Vec::new(),
            session_written: String::new(),
            stashed_context: String::new(),
            stashed_namespace: String::new(),
        };
        app.toast_info("connecting to cluster…");
        app
    }

    pub fn startup_commands(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        if !self.context.is_empty() {
            commands.push(Command::SwitchContext(self.context.clone()));
        }
        if self.pending_restore && !self.namespace.is_empty() {
            commands.push(Command::SwitchNamespace(self.namespace.clone()));
        }
        commands
    }

    pub fn drain_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.pending_commands)
    }

    pub fn namespace_label(&self) -> &str {
        if self.namespace == "*" {
            "all"
        } else {
            &self.namespace
        }
    }

    pub fn on_tick(&mut self) {
        self.rain_tick = self.rain_tick.wrapping_add(1);
        if self
            .toast
            .as_ref()
            .map(|toast| toast.until <= Instant::now())
            .unwrap_or(false)
        {
            self.toast = None;
        }
        if self.pending_restore {
            if self
                .restore_deadline
                .is_some_and(|deadline| deadline <= Instant::now())
            {
                self.abandon_restore(true);
            }
        } else {
            self.save_config();
        }
        self.poll_api_watch();
    }

    fn poll_api_watch(&mut self) {
        if self.view != View::Resources || !self.connected || self.pending_restore {
            return;
        }
        let Some(kind) = self.selected_api_kind().cloned() else {
            return;
        };
        if kind.key() == self.api_watch_key {
            return;
        }
        self.api_watch_hold = self.api_watch_hold.saturating_add(1);
        if self.api_watch_hold < 5 {
            return;
        }
        self.api_watch_hold = 0;
        self.api_watch_key = kind.key();
        self.api_objects.clear();
        self.api_object_cursor = 0;
        self.api_loading = true;
        self.pending_commands.push(Command::WatchApi(ApiWatch {
            group: kind.group,
            version: kind.version,
            kind: kind.kind,
            plural: kind.plural,
            namespaced: kind.namespaced,
            namespace: self.namespace.clone(),
        }));
    }

    pub fn selected_api_kind(&self) -> Option<&ApiKind> {
        let index = *self.filtered_api_kinds().get(self.api_cursor)?;
        self.api_kinds.get(index)
    }

    pub fn on_k8s(&mut self, msg: K8sMsg) {
        if self.pending_restore
            && !matches!(
                msg,
                K8sMsg::Session(_)
                    | K8sMsg::Namespaces(_)
                    | K8sMsg::Error(_)
                    | K8sMsg::Notice(_)
                    | K8sMsg::ApiCatalog(_)
            )
        {
            return;
        }
        match msg {
            K8sMsg::Session(info) => self.on_session(info),
            K8sMsg::Namespaces(names) => {
                self.namespaces = names;
                if self.mode == Mode::Namespaces {
                    self.refresh_modal();
                }
            }
            K8sMsg::Pods(snapshot) => self.on_pods(snapshot),
            K8sMsg::Workloads { kind, rows } => self.on_workloads(kind, rows),
            K8sMsg::Nodes(rows) => {
                let anchor = self.node_anchor.clone();
                self.nodes = rows;
                if let Some(pos) = self.filtered_nodes().into_iter().position(|index| {
                    self.nodes
                        .get(index)
                        .map(|node| node.name == anchor)
                        .unwrap_or(false)
                }) {
                    self.node_cursor = pos;
                } else {
                    let len = self.filtered_nodes().len();
                    Self::clamp_cursor_len(len, &mut self.node_cursor);
                }
                self.sync_anchor();
            }
            K8sMsg::Services(rows) => {
                let anchor = self.service_anchor.clone();
                self.services = rows;
                if let Some(pos) = self.filtered_services().into_iter().position(|index| {
                    self.services
                        .get(index)
                        .map(|svc| svc.key() == anchor)
                        .unwrap_or(false)
                }) {
                    self.service_cursor = pos;
                } else {
                    let len = self.filtered_services().len();
                    Self::clamp_cursor_len(len, &mut self.service_cursor);
                }
                self.sync_anchor();
            }
            K8sMsg::Events(rows) => self.on_events(rows),
            K8sMsg::Volumes { kind, rows } => self.on_volumes(kind, rows),
            K8sMsg::Certs { kind, rows } => self.on_certs(kind, rows),
            K8sMsg::ApiCatalog(rows) => self.on_api_catalog(rows),
            K8sMsg::ApiObjects { key, rows } => self.on_api_objects(key, rows),
            K8sMsg::Metrics(update) => self.on_metrics(update),
            K8sMsg::LogLine { pane_id, line } => self.push_log(pane_id, line),
            K8sMsg::LogEnded { pane_id } => {
                if pane_id == 0 {
                    self.single.closed = true;
                } else if let Some(pane) = self
                    .compare
                    .panes
                    .iter_mut()
                    .find(|pane| pane.id == pane_id)
                {
                    pane.closed = true;
                }
            }
            K8sMsg::ForwardStarted(forward) => {
                self.forwards.retain(|item| item.id != forward.id);
                self.toast_success(format!(
                    "127.0.0.1:{} → {}/{}:{}",
                    forward.local_port, forward.namespace, forward.pod, forward.remote_port
                ));
                self.forwards.push(forward);
            }
            K8sMsg::ForwardStopped(id) => {
                self.forwards.retain(|item| item.id != id);
                if self.pf_cursor >= self.forwards.len() {
                    self.pf_cursor = self.forwards.len().saturating_sub(1);
                }
            }
            K8sMsg::Notice(text) => self.toast_info(text),
            K8sMsg::CommandChunk { id, text } => {
                if self.mode == Mode::CommandOutput && id == self.command_run {
                    self.append_command_output(&text);
                }
            }
            K8sMsg::CommandFinished(id) => {
                if id == self.command_run {
                    self.finish_command_output();
                }
            }
            K8sMsg::Error(text) => {
                if self.mode == Mode::CommandOutput
                    && self.command_running
                    && (text.starts_with("command:") || text.starts_with("kubectl:"))
                {
                    self.append_command_output(&format!("\n{text}\n"));
                }
                if self.pending_restore
                    && !text.starts_with("watch:")
                    && !text.starts_with("logs:")
                    && !text.starts_with("debug:")
                    && !text.starts_with("command:")
                    && !text.starts_with("kubectl:")
                {
                    self.abandon_restore(false);
                }
                self.toast_error(text);
            }
        }
    }

    pub fn on_terminal(&mut self, event: Event) -> Option<Command> {
        match event {
            Event::Resize(cols, rows) => {
                self.term_cols = cols;
                self.term_rows = rows;
                None
            }
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => self.scroll_mouse(-3),
                MouseEventKind::ScrollDown => self.scroll_mouse(3),
                _ => None,
            },
            Event::Key(key) => {
                if key.kind == KeyEventKind::Release {
                    return None;
                }
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                    self.quit = true;
                    return None;
                }
                self.on_key(key)
            }
            _ => None,
        }
    }

    pub fn filtered_pods(&self) -> Vec<usize> {
        self.pods
            .iter()
            .enumerate()
            .filter(|(_, pod)| {
                self.matches(&[
                    &pod.namespace,
                    &pod.name,
                    &pod.status,
                    &pod.node,
                    &pod.ready,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_nodes(&self) -> Vec<usize> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                self.matches(&[
                    &node.name,
                    &node.status,
                    &node.roles,
                    &node.version,
                    &node.internal_ip,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_services(&self) -> Vec<usize> {
        self.services
            .iter()
            .enumerate()
            .filter(|(_, svc)| {
                self.matches(&[
                    &svc.namespace,
                    &svc.name,
                    &svc.type_,
                    &svc.cluster_ip,
                    &svc.ports,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_volumes(&self) -> Vec<usize> {
        self.volumes
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                self.matches(&[
                    &row.kind,
                    &row.namespace,
                    &row.name,
                    &row.status,
                    &row.capacity,
                    &row.access,
                    &row.class_name,
                    &row.detail,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_certs(&self) -> Vec<usize> {
        self.certs
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                self.matches(&[
                    &row.kind,
                    &row.namespace,
                    &row.name,
                    &row.status,
                    &row.issuer,
                    &row.secret,
                    &row.expires,
                    &row.names,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_api_kinds(&self) -> Vec<usize> {
        self.api_kinds
            .iter()
            .enumerate()
            .filter(|(_, kind)| {
                if self.api_crd_only && !kind.crd {
                    return false;
                }
                let scope = kind.scope_label();
                let group = kind.group_label();
                let marker = if kind.crd { "crd" } else { "api" };
                self.matches(&[&kind.kind, &kind.plural, &group, scope, marker])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_api_objects(&self) -> Vec<usize> {
        self.api_objects
            .iter()
            .enumerate()
            .filter(|(_, row)| self.matches(&[&row.namespace, &row.name, &row.status]))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn filtered_events(&self) -> Vec<usize> {
        self.events
            .iter()
            .enumerate()
            .filter(|(_, event)| {
                self.matches(&[
                    &event.namespace,
                    &event.type_,
                    &event.reason,
                    &event.object,
                    &event.involved_kind,
                    &event.involved_name,
                    &event.message,
                ])
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn workloads(&self) -> Vec<&WorkloadRow> {
        self.deploys
            .iter()
            .chain(self.statefulsets.iter())
            .chain(self.daemonsets.iter())
            .filter(|row| self.matches(&[&row.kind, &row.namespace, &row.name, &row.images]))
            .collect()
    }

    pub fn selected_pod(&self) -> Option<&PodRow> {
        let index = *self.filtered_pods().get(self.pod_cursor)?;
        self.pods.get(index)
    }

    pub fn selected_detail(&self) -> Option<&PodDetail> {
        let pod = self.selected_pod()?;
        self.pod_details.get(&pod.key())
    }

    pub fn list_page(&self) -> usize {
        self.term_rows.saturating_sub(8).max(1) as usize
    }

    pub fn log_viewport(&self) -> usize {
        let chrome = if self.mode == Mode::Filter && self.log_searching() {
            4
        } else {
            3
        };
        let main = self.term_rows.saturating_sub(chrome).max(1);
        let count = if self.showing_single_logs() {
            1
        } else {
            self.compare.panes.len().max(1) as u16
        };
        let grid = self.compare.grid && count >= 3 && !self.showing_single_logs();
        let rows = if grid { main / 2 } else { main };
        rows.saturating_sub(2).max(1) as usize
    }

    pub fn pick_containers(&self) -> &[String] {
        &self.pick_containers
    }

    pub fn pick_previous_logs(&self) -> bool {
        self.pick_purpose == PickPurpose::PreviousLogs
    }

    pub fn showing_single_logs(&self) -> bool {
        self.mode == Mode::Logs || (self.mode == Mode::Filter && self.filter_return == Mode::Logs)
    }

    fn on_key(&mut self, key: KeyEvent) -> Option<Command> {
        match self.mode {
            Mode::Filter => self.key_filter(key),
            Mode::Help => self.key_help(key),
            Mode::Settings => self.key_settings(key),
            Mode::Contexts => self.key_fuzzy(key, FuzzyKind::Contexts),
            Mode::Namespaces => self.key_fuzzy(key, FuzzyKind::Namespaces),
            Mode::AddPane => self.key_fuzzy(key, FuzzyKind::AddPane),
            Mode::PickContainer => self.key_pick(key),
            Mode::PortForward => self.key_forward(key),
            Mode::Debug => self.key_debug(key),
            Mode::Command => self.key_command(key),
            Mode::CommandOutput => self.key_command_output(key),
            Mode::Logs => self.key_logs(key),
            Mode::Describe => self.key_describe(key),
            Mode::Normal if self.view == View::LogCompare => self.key_compare(key),
            Mode::Normal => self.key_lists(key),
        }
    }

    fn key_lists(&mut self, key: KeyEvent) -> Option<Command> {
        if self.theme_shortcut(key) {
            return None;
        }
        let page = (self.list_page() / 2).max(1) as isize;
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                None
            }
            KeyCode::Char('?') => {
                self.open_help();
                None
            }
            KeyCode::Char('c') => {
                self.open_contexts();
                None
            }
            KeyCode::Char('n') => {
                self.open_namespaces();
                None
            }
            KeyCode::Char('/') => {
                self.begin_filter(FilterTarget::List);
                None
            }
            KeyCode::Esc => {
                if self.toast.is_some() {
                    self.toast = None;
                } else if !self.filter.is_empty() {
                    self.filter.clear();
                    self.clamp_view_cursor();
                }
                None
            }
            KeyCode::Char(ch @ '1'..='9') => {
                self.view = View::from_index((ch as u8 - b'1') as usize);
                None
            }
            KeyCode::F(n) if (1..=9).contains(&n) => {
                self.view = View::from_index((n - 1) as usize);
                None
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.view = View::from_index(self.view.index().saturating_sub(1));
                None
            }
            KeyCode::Right => {
                self.view = View::from_index((self.view.index() + 1).min(View::last_index()));
                None
            }
            KeyCode::Char('l') => {
                if self.view == View::Pods {
                    self.start_with_container(PickPurpose::Logs)
                } else {
                    self.view = View::from_index((self.view.index() + 1).min(View::last_index()));
                    None
                }
            }
            KeyCode::Char('L') => {
                if self.view == View::Pods {
                    self.open_compare()
                } else {
                    self.toast_error("Select pods in the Pods tab");
                    None
                }
            }
            KeyCode::Char(' ') if self.view == View::Pods => {
                self.toggle_selected();
                None
            }
            KeyCode::Char('d') if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if self.view == View::Pods {
                    self.open_describe();
                } else {
                    self.toast_error("Describe is available on a pod");
                }
                None
            }
            KeyCode::Char('e') => {
                if self.view == View::Pods {
                    self.start_with_container(PickPurpose::Exec)
                } else {
                    self.toast_error("Select a pod to open a shell");
                    None
                }
            }
            KeyCode::Char('!') => {
                if self.view == View::Pods {
                    self.remember_command_return();
                    self.command_kind = CommandKind::Pod;
                    self.start_with_container(PickPurpose::Command)
                } else {
                    self.toast_error("! runs inside a pod. : runs kubectl");
                    None
                }
            }
            KeyCode::Char(':') => {
                self.open_kubectl();
                None
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                self.open_forward();
                None
            }
            KeyCode::Char('D') => {
                self.open_debug();
                None
            }
            KeyCode::Tab | KeyCode::BackTab if self.view == View::Resources => {
                self.api_focus = match self.api_focus {
                    ApiFocus::Kinds => ApiFocus::Objects,
                    ApiFocus::Objects => ApiFocus::Kinds,
                };
                None
            }
            KeyCode::Char('C') if self.view == View::Resources => {
                self.api_crd_only = !self.api_crd_only;
                self.api_watch_hold = 0;
                self.api_watch_key.clear();
                self.clamp_view_cursor();
                self.sync_anchor();
                None
            }
            KeyCode::Enter if self.view == View::Resources => match self.api_focus {
                ApiFocus::Kinds => {
                    self.api_focus = ApiFocus::Objects;
                    None
                }
                ApiFocus::Objects => self.open_yaml(),
            },
            KeyCode::Char('Y') => self.open_yaml(),
            KeyCode::Char('j') | KeyCode::Down => {
                self.nudge(1);
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.nudge(-1);
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.jump_list(true);
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.jump_list(false);
                None
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.nudge(page);
                None
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.nudge(-page);
                None
            }
            KeyCode::PageDown => {
                self.nudge(page);
                None
            }
            KeyCode::PageUp => {
                self.nudge(-page);
                None
            }
            _ => None,
        }
    }

    fn key_compare(&mut self, key: KeyEvent) -> Option<Command> {
        if self.theme_shortcut(key) {
            return None;
        }
        let viewport = self.log_viewport();
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('f') {
            self.begin_filter(FilterTarget::Highlight);
            return None;
        }
        if key.code == KeyCode::Char('N') && self.compare_search_active() {
            self.step_log_search(false);
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('n') {
            self.step_log_search(true);
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('p') {
            self.step_log_search(false);
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('d') {
            self.scroll_active(viewport as isize / 2, viewport);
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
            self.scroll_active(-(viewport as isize / 2), viewport);
            return None;
        }
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                None
            }
            KeyCode::Esc => {
                self.view = View::Pods;
                None
            }
            KeyCode::Char('?') => {
                self.open_help();
                None
            }
            KeyCode::Char('c') => {
                self.open_contexts();
                None
            }
            KeyCode::Char('n') => {
                if self.compare_search_active() {
                    self.step_log_search(true);
                } else {
                    self.open_namespaces();
                }
                None
            }
            KeyCode::Char(':') => {
                self.open_kubectl();
                None
            }
            KeyCode::Left => self.move_compare_horizontal(-1),
            KeyCode::Right => self.move_compare_horizontal(1),
            KeyCode::Tab | KeyCode::Char('l') => {
                self.compare.focus_delta(1);
                None
            }
            KeyCode::BackTab | KeyCode::Char('h') => {
                self.compare.focus_delta(-1);
                None
            }
            KeyCode::Char('1') => {
                self.toggle_active_level(LogLevel::Error);
                None
            }
            KeyCode::Char('2') => {
                self.toggle_active_level(LogLevel::Warn);
                None
            }
            KeyCode::Char('3') => {
                self.toggle_active_level(LogLevel::Info);
                None
            }
            KeyCode::Char('4') => {
                self.toggle_active_level(LogLevel::Debug);
                None
            }
            KeyCode::Char('f') => {
                if self.compare.active_pane().is_some_and(|pane| pane.previous) {
                    self.toast_info("previous logs are a snapshot");
                    return None;
                }
                if let Some(pane) = self.compare.active_pane_mut() {
                    pane.follow = !pane.follow;
                    if pane.follow {
                        pane.jump(false, viewport);
                    }
                }
                None
            }
            KeyCode::Char('s') => {
                self.compare.sync = !self.compare.sync;
                if self.compare.sync {
                    self.sync_scroll(viewport);
                }
                self.toast_info(if self.compare.sync {
                    "sync scroll on"
                } else {
                    "sync scroll off"
                });
                None
            }
            KeyCode::Char('v') => {
                self.compare.grid = !self.compare.grid;
                None
            }
            KeyCode::Char('w') => {
                if let Some(pane) = self.compare.active_pane_mut() {
                    pane.wrap = !pane.wrap;
                }
                None
            }
            KeyCode::Char('t') => {
                if let Some(pane) = self.compare.active_pane_mut() {
                    pane.show_ts = !pane.show_ts;
                }
                None
            }
            KeyCode::Char('p') => self.toggle_previous(false),
            KeyCode::Char(']') => self.cycle_container(1, false),
            KeyCode::Char('[') => self.cycle_container(-1, false),
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.open_add_pane();
                None
            }
            KeyCode::Char('x') => self.close_pane(),
            KeyCode::Char('y') => {
                self.export_logs();
                None
            }
            KeyCode::Char('/') => {
                self.begin_filter(FilterTarget::Highlight);
                None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll_active(1, viewport);
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll_active(-1, viewport);
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.jump_active(true, viewport);
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.jump_active(false, viewport);
                None
            }
            KeyCode::PageDown => {
                self.scroll_active(viewport as isize, viewport);
                None
            }
            KeyCode::PageUp => {
                self.scroll_active(-(viewport as isize), viewport);
                None
            }
            _ => None,
        }
    }

    fn key_logs(&mut self, key: KeyEvent) -> Option<Command> {
        if self.theme_shortcut(key) {
            return None;
        }
        let viewport = self.log_viewport();
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                None
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                Some(Command::StopSingle)
            }
            KeyCode::Char('?') => {
                self.open_help();
                None
            }
            KeyCode::Char(':') => {
                self.open_kubectl();
                None
            }
            KeyCode::Char('f') => {
                if self.single.previous {
                    self.toast_info("previous logs are a snapshot");
                    return None;
                }
                self.single.follow = !self.single.follow;
                if self.single.follow {
                    self.single.jump(false, viewport);
                }
                None
            }
            KeyCode::Char('p') => self.toggle_previous(true),
            KeyCode::Char('t') => {
                self.single.show_ts = !self.single.show_ts;
                None
            }
            KeyCode::Char('w') => {
                self.single.wrap = !self.single.wrap;
                None
            }
            KeyCode::Char('/') => {
                self.begin_filter(FilterTarget::Single);
                None
            }
            KeyCode::Char('n') => {
                self.step_log_search(true);
                None
            }
            KeyCode::Char('N') => {
                self.step_log_search(false);
                None
            }
            KeyCode::Char(']') => self.cycle_container(1, true),
            KeyCode::Char('[') => self.cycle_container(-1, true),
            KeyCode::Char('1') => {
                self.single.toggle_level(LogLevel::Error);
                None
            }
            KeyCode::Char('2') => {
                self.single.toggle_level(LogLevel::Warn);
                None
            }
            KeyCode::Char('3') => {
                self.single.toggle_level(LogLevel::Info);
                None
            }
            KeyCode::Char('4') => {
                self.single.toggle_level(LogLevel::Debug);
                None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.single.scroll_by(1, viewport);
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.single.scroll_by(-1, viewport);
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.single.jump(true, viewport);
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.single.jump(false, viewport);
                None
            }
            KeyCode::PageDown | KeyCode::Char('d')
                if key.code == KeyCode::PageDown
                    || key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.single.scroll_by(viewport as isize, viewport);
                None
            }
            KeyCode::PageUp | KeyCode::Char('u')
                if key.code == KeyCode::PageUp || key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.single.scroll_by(-(viewport as isize), viewport);
                None
            }
            _ => None,
        }
    }

    fn key_describe(&mut self, key: KeyEvent) -> Option<Command> {
        if self.theme_shortcut(key) {
            return None;
        }
        let page = self.list_page() as i16;
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                None
            }
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                None
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.describe_focus = match self.describe_focus {
                    DescribeFocus::Spec => DescribeFocus::Events,
                    DescribeFocus::Events => DescribeFocus::Spec,
                };
                None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll_describe(1);
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll_describe(-1);
                None
            }
            KeyCode::PageDown => {
                self.scroll_describe(page);
                None
            }
            KeyCode::PageUp => {
                self.scroll_describe(-page);
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.set_describe_scroll(0);
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.set_describe_scroll(10_000);
                None
            }
            KeyCode::Char('!') => {
                self.remember_command_return();
                self.command_kind = CommandKind::Pod;
                self.start_with_container(PickPurpose::Command)
            }
            KeyCode::Char(':') => {
                self.open_kubectl();
                None
            }
            KeyCode::Char('p') => self.start_with_container(PickPurpose::PreviousLogs),
            _ => None,
        }
    }

    fn key_help(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                None
            }
            KeyCode::Esc | KeyCode::Char('?') => {
                self.mode = self.help_return.clone();
                None
            }
            KeyCode::Char('j') | KeyCode::Down => None,
            _ => None,
        }
    }

    fn key_filter(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.restore_filter();
                self.mode = self.filter_return.clone();
                None
            }
            KeyCode::Enter => {
                self.commit_filter();
                self.finish_log_search();
                self.mode = self.filter_return.clone();
                None
            }
            KeyCode::Down | KeyCode::Char('n')
                if self.log_searching() && key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.step_log_search(true);
                None
            }
            KeyCode::Up | KeyCode::Char('p')
                if self.log_searching() && key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.step_log_search(false);
                None
            }
            KeyCode::Down if self.log_searching() => {
                self.step_log_search(true);
                None
            }
            KeyCode::Up if self.log_searching() => {
                self.step_log_search(false);
                None
            }
            KeyCode::Char('r')
                if key.modifiers.contains(KeyModifiers::CONTROL) && self.log_searching() =>
            {
                self.flip_log_search(0);
                None
            }
            KeyCode::Char('t')
                if key.modifiers.contains(KeyModifiers::CONTROL) && self.log_searching() =>
            {
                self.flip_log_search(1);
                None
            }
            KeyCode::Char('o')
                if key.modifiers.contains(KeyModifiers::CONTROL) && self.log_searching() =>
            {
                self.flip_log_search(2);
                None
            }
            KeyCode::Backspace => {
                self.filter_draft.pop();
                self.apply_filter_draft();
                self.preview_log_search();
                None
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                if self.filter_draft.len() < 200 {
                    self.filter_draft.push(ch);
                    self.apply_filter_draft();
                    self.preview_log_search();
                }
                None
            }
            _ => None,
        }
    }

    fn key_fuzzy(&mut self, key: KeyEvent, kind: FuzzyKind) -> Option<Command> {
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && key.code == KeyCode::Char('f')
            && kind == FuzzyKind::Contexts
        {
            self.toggle_favorite();
            return None;
        }
        let page = 8isize;
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.modal_query.clear();
                None
            }
            KeyCode::Enter => self.confirm_fuzzy(kind),
            KeyCode::Backspace => {
                self.modal_query.pop();
                self.refresh_modal();
                None
            }
            KeyCode::Up | KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_modal(-1);
                None
            }
            KeyCode::Down | KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.move_modal(1);
                None
            }
            KeyCode::Up => {
                self.move_modal(-1);
                None
            }
            KeyCode::Down => {
                self.move_modal(1);
                None
            }
            KeyCode::PageUp | KeyCode::Char('u')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.move_modal(-page);
                None
            }
            KeyCode::PageDown | KeyCode::Char('d')
                if key.modifiers.contains(KeyModifiers::CONTROL) =>
            {
                self.move_modal(page);
                None
            }
            KeyCode::PageUp => {
                self.move_modal(-page);
                None
            }
            KeyCode::PageDown => {
                self.move_modal(page);
                None
            }
            KeyCode::Home | KeyCode::Char('g') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.modal_cursor = 0;
                None
            }
            KeyCode::End | KeyCode::Char('G') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.modal_cursor = self.modal_hits.len().saturating_sub(1);
                None
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.modal_query.push(ch);
                self.refresh_modal();
                None
            }
            _ => None,
        }
    }

    fn key_pick(&mut self, key: KeyEvent) -> Option<Command> {
        let len = self.pick_containers.len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = Mode::Normal;
                None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if len > 0 {
                    self.modal_cursor = self.modal_cursor.saturating_sub(1);
                }
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if len > 0 {
                    self.modal_cursor = (self.modal_cursor + 1).min(len - 1);
                }
                None
            }
            KeyCode::Enter => {
                let container = self
                    .pick_containers
                    .get(self.modal_cursor)
                    .cloned()
                    .unwrap_or_default();
                let purpose = self.pick_purpose;
                let ns = self.pick_namespace.clone();
                let pod = self.pick_pod.clone();
                self.mode = Mode::Normal;
                self.finish_container(purpose, ns, pod, container)
            }
            _ => None,
        }
    }

    fn key_command(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc => {
                self.mode = self.command_return.clone();
                None
            }
            KeyCode::Enter => match self.command_kind {
                CommandKind::Pod => self.submit_pod_command(),
                CommandKind::Kubectl => self.submit_kubectl(),
            },
            KeyCode::Backspace => {
                self.active_draft().pop();
                None
            }
            KeyCode::Char(ch) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                let draft = self.active_draft();
                if draft.len() < 800 {
                    draft.push(ch);
                }
                None
            }
            _ => None,
        }
    }

    fn active_draft(&mut self) -> &mut String {
        match self.command_kind {
            CommandKind::Pod => &mut self.command_draft,
            CommandKind::Kubectl => &mut self.kubectl_draft,
        }
    }

    fn open_kubectl(&mut self) {
        self.remember_command_return();
        self.command_kind = CommandKind::Kubectl;
        self.mode = Mode::Command;
    }

    fn remember_command_return(&mut self) {
        if !matches!(
            self.mode,
            Mode::Command | Mode::CommandOutput | Mode::PickContainer
        ) {
            self.command_return = self.mode.clone();
        }
    }

    fn submit_pod_command(&mut self) -> Option<Command> {
        let command = self.command_draft.trim().to_string();
        if command.is_empty() {
            self.toast_error("Type a command to run");
            return None;
        }
        if self.command_pod.is_empty() {
            self.toast_error("No pod selected");
            return None;
        }
        self.command_shown = command.clone();
        self.begin_command_output();
        Some(Command::Exec(ExecRequest {
            namespace: self.command_namespace.clone(),
            pod: self.command_pod.clone(),
            container: self.command_container.clone(),
            command,
            run_id: self.command_run,
        }))
    }

    fn submit_kubectl(&mut self) -> Option<Command> {
        let line = self.kubectl_draft.trim().to_string();
        if self.context.is_empty() && !self.connected {
            self.toast_error("Wait until the cluster is connected");
            return None;
        }
        let prepared = match crate::k8s::kubectl::prepare(&line, &self.context, &self.namespace) {
            Ok(prepared) => prepared,
            Err(err) => {
                self.toast_error(err);
                return None;
            }
        };
        self.command_shown = prepared.display;
        self.begin_command_output();
        Some(Command::Kubectl(crate::model::KubectlRequest {
            program: prepared.program,
            run_id: self.command_run,
        }))
    }

    fn begin_command_output(&mut self) {
        self.command_lines.clear();
        self.command_partial.clear();
        self.command_after_cr = false;
        self.command_scroll = 0;
        self.command_running = true;
        self.command_follow = true;
        self.command_run = self.command_run.wrapping_add(1);
        self.mode = Mode::CommandOutput;
    }

    fn key_command_output(&mut self, key: KeyEvent) -> Option<Command> {
        let page = self.command_viewport() as isize;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.command_running = false;
                self.mode = self.command_return.clone();
                Some(Command::CancelKubectl)
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.scroll_command(1);
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.scroll_command(-1);
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.command_follow = false;
                self.command_scroll = 0;
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.command_follow = true;
                self.clamp_command_scroll();
                None
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_command(page / 2);
                None
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.scroll_command(-(page / 2));
                None
            }
            KeyCode::PageDown => {
                self.scroll_command(page);
                None
            }
            KeyCode::PageUp => {
                self.scroll_command(-page);
                None
            }
            _ => None,
        }
    }

    fn command_viewport(&self) -> usize {
        let height = ((self.term_rows as u32) * 70 / 100).max(8) as usize;
        height.saturating_sub(5).max(1)
    }

    fn scroll_command(&mut self, delta: isize) {
        let view = self.command_viewport();
        let max = self.command_lines.len().saturating_sub(view);
        let next = if delta < 0 {
            self.command_scroll.saturating_sub(delta.unsigned_abs())
        } else {
            self.command_scroll.saturating_add(delta as usize)
        };
        self.command_scroll = next.min(max);
        self.command_follow = self.command_scroll >= max;
    }

    fn clamp_command_scroll(&mut self) {
        let view = self.command_viewport();
        let max = self.command_lines.len().saturating_sub(view);
        if self.command_follow || self.command_scroll > max {
            self.command_scroll = max;
        }
    }

    fn append_command_output(&mut self, chunk: &str) {
        let lines = split_output(
            &mut self.command_partial,
            &mut self.command_after_cr,
            &strip_ansi(chunk),
        );
        for line in lines {
            self.push_command_line(line);
        }
    }

    fn push_command_line(&mut self, line: String) {
        const MAX_COMMAND_LINES: usize = 4_000;
        self.command_lines.push(line);
        if self.command_lines.len() > MAX_COMMAND_LINES {
            let drop_count = self.command_lines.len() - MAX_COMMAND_LINES;
            self.command_lines.drain(0..drop_count);
            self.command_scroll = self.command_scroll.saturating_sub(drop_count);
        }
        self.clamp_command_scroll();
    }

    pub fn note_command_failed(&mut self, reason: &str) {
        if self.mode == Mode::CommandOutput && self.command_running {
            self.append_command_output(&format!("\n{reason}\n"));
            self.finish_command_output();
        }
    }

    fn finish_command_output(&mut self) {
        if !self.command_partial.is_empty() {
            let rest = std::mem::take(&mut self.command_partial);
            self.push_command_line(rest);
        }
        self.command_running = false;
        if self.mode == Mode::CommandOutput && self.command_lines.is_empty() {
            self.push_command_line("(no output)".to_string());
        }
    }

    fn key_forward(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = Mode::Normal;
                None
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.pf_field = if self.pf_field == 0 { 1 } else { 0 };
                None
            }
            KeyCode::Char(ch) if ch.is_ascii_digit() => {
                let field = if self.pf_field == 0 {
                    &mut self.pf_local
                } else {
                    &mut self.pf_remote
                };
                if field.len() < 5 {
                    field.push(ch);
                }
                None
            }
            KeyCode::Backspace => {
                let field = if self.pf_field == 0 {
                    &mut self.pf_local
                } else {
                    &mut self.pf_remote
                };
                field.pop();
                None
            }
            KeyCode::Enter => self.submit_forward(),
            KeyCode::Up | KeyCode::Char('k') => {
                self.pf_cursor = self.pf_cursor.saturating_sub(1);
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if !self.forwards.is_empty() {
                    self.pf_cursor = (self.pf_cursor + 1).min(self.forwards.len() - 1);
                }
                None
            }
            KeyCode::Char('x') => {
                let Some(forward) = self.forwards.get(self.pf_cursor) else {
                    self.toast_info("no active forwards");
                    return None;
                };
                Some(Command::StopForward(forward.id))
            }
            _ => None,
        }
    }

    fn key_debug(&mut self, key: KeyEvent) -> Option<Command> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = Mode::Normal;
                None
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.debug_focus = if self.debug_focus == 0 { 1 } else { 0 };
                None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.nudge_debug(-1);
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.nudge_debug(1);
                None
            }
            KeyCode::Enter => self.submit_debug(),
            _ => None,
        }
    }

    fn scroll_mouse(&mut self, delta: isize) -> Option<Command> {
        match self.mode {
            Mode::Logs => {
                self.single.scroll_by(delta, self.log_viewport());
                None
            }
            Mode::CommandOutput => {
                self.scroll_command(delta);
                None
            }
            Mode::Normal if self.view == View::LogCompare => {
                self.scroll_active(delta, self.log_viewport());
                None
            }
            Mode::Describe => {
                self.scroll_describe(delta as i16);
                None
            }
            Mode::Contexts | Mode::Namespaces | Mode::AddPane => {
                self.move_modal(delta);
                None
            }
            Mode::Normal => {
                self.nudge(delta);
                None
            }
            _ => None,
        }
    }

    fn on_session(&mut self, info: SessionInfo) {
        if self.pending_restore && !self.session_matches(&info) {
            self.contexts = info.contexts;
            if info.context == self.context {
                self.restore_context_ok = true;
                self.namespaces = info.namespaces;
            }
            self.stashed_context = info.context;
            self.stashed_namespace = info.namespace;
            return;
        }
        let was_pending = self.pending_restore;
        let switched =
            info.context != self.context || info.namespace != self.namespace || !self.connected;
        self.context = info.context;
        self.contexts = info.contexts;
        self.namespace = info.namespace;
        self.namespaces = info.namespaces;
        self.connected = true;
        if was_pending {
            self.pending_restore = false;
            self.restore_deadline = None;
            self.pods.clear();
            self.pod_details.clear();
            self.deploys.clear();
            self.statefulsets.clear();
            self.daemonsets.clear();
            self.nodes.clear();
            self.services.clear();
            self.events.clear();
            self.volumes.clear();
            self.certs.clear();
            self.api_kinds.clear();
            self.api_objects.clear();
            self.api_watch_key.clear();
            self.api_watch_hold = 0;
            self.api_loading = false;
            self.api_ready = false;
            self.pod_metrics.clear();
            self.node_metrics.clear();
            self.compare_needs_start = !self.compare.panes.is_empty();
            self.logs_needs_start = self.mode == Mode::Logs && !self.single.pod.is_empty();
        } else if switched {
            self.pods.clear();
            self.pod_details.clear();
            self.deploys.clear();
            self.statefulsets.clear();
            self.daemonsets.clear();
            self.nodes.clear();
            self.services.clear();
            self.events.clear();
            self.volumes.clear();
            self.certs.clear();
            self.api_kinds.clear();
            self.api_objects.clear();
            self.api_watch_key.clear();
            self.api_watch_hold = 0;
            self.api_loading = false;
            self.api_ready = false;
            self.selected.clear();
            self.pod_cursor = 0;
            self.workload_cursor = 0;
            self.node_cursor = 0;
            self.service_cursor = 0;
            self.event_cursor = 0;
            self.volume_cursor = 0;
            self.cert_cursor = 0;
            self.pod_anchor.clear();
            self.workload_anchor.clear();
            self.node_anchor.clear();
            self.service_anchor.clear();
            self.event_anchor.clear();
            self.volume_anchor.clear();
            self.cert_anchor.clear();
        }
        if matches!(self.mode, Mode::Contexts | Mode::Namespaces | Mode::AddPane) {
            self.refresh_modal();
        }
        self.toast_success(format!("{} · {}", self.context, self.namespace_label()));
    }

    fn on_pods(&mut self, snapshot: PodSnapshot) {
        let anchor = self.pod_anchor.clone();
        self.pods = snapshot.rows;
        self.pod_details = snapshot
            .details
            .into_iter()
            .map(|detail| (detail.key(), detail))
            .collect();
        self.selected
            .retain(|key| self.pods.iter().any(|pod| &pod.key() == key));
        if let Some(pos) = self.filtered_pods().into_iter().position(|index| {
            self.pods
                .get(index)
                .map(|pod| pod.key() == anchor)
                .unwrap_or(false)
        }) {
            self.pod_cursor = pos;
        } else {
            Self::clamp_cursor_len(self.filtered_pods().len(), &mut self.pod_cursor);
        }
        self.sync_anchor();
        self.resume_streams();
    }

    fn resume_streams(&mut self) {
        if self.pending_restore || self.pods.is_empty() {
            return;
        }
        if self.compare_needs_start {
            self.compare_needs_start = false;
            let live: Vec<(String, String, Vec<String>)> = self
                .pods
                .iter()
                .map(|pod| {
                    (
                        pod.namespace.clone(),
                        pod.name.clone(),
                        pod.containers_for_logs().to_vec(),
                    )
                })
                .collect();
            for pane in &mut self.compare.panes {
                if let Some((_, _, containers)) = live
                    .iter()
                    .find(|(namespace, name, _)| namespace == &pane.namespace && name == &pane.pod)
                {
                    pane.containers = containers.clone();
                }
            }
            self.compare.panes.retain(|pane| {
                live.iter()
                    .any(|(namespace, name, _)| namespace == &pane.namespace && name == &pane.pod)
            });
            if self.compare.active >= self.compare.panes.len() {
                self.compare.active = self.compare.panes.len().saturating_sub(1);
            }
            if self.compare.panes.is_empty() {
                if self.view == View::LogCompare && self.mode == Mode::Normal {
                    self.view = View::Pods;
                    self.toast_info("saved log panes are no longer in this namespace");
                }
            } else {
                let requests = self
                    .compare
                    .panes
                    .iter()
                    .map(|pane| pane.request())
                    .collect();
                self.pending_commands.push(Command::SyncCompare(requests));
            }
        }
        if self.logs_needs_start {
            self.logs_needs_start = false;
            let found = self
                .pods
                .iter()
                .find(|pod| pod.namespace == self.single.namespace && pod.name == self.single.pod)
                .cloned();
            if let Some(pod) = found {
                self.single.containers = pod.containers_for_logs().to_vec();
                self.mode = Mode::Logs;
                self.pending_commands
                    .push(Command::StartSingle(self.single.request()));
            } else if self.mode == Mode::Logs {
                self.mode = Mode::Normal;
                self.toast_info("saved log pod is no longer in this namespace");
            }
        }
    }

    fn session_matches(&self, info: &SessionInfo) -> bool {
        let context_ok = self.context.is_empty() || info.context == self.context;
        let namespace_ok = self.namespace.is_empty() || info.namespace == self.namespace;
        context_ok && namespace_ok
    }

    fn abandon_restore(&mut self, announce: bool) {
        if !self.pending_restore {
            return;
        }
        self.pending_restore = false;
        self.restore_deadline = None;
        self.compare_needs_start = false;
        self.logs_needs_start = false;
        if self.mode == Mode::Logs {
            self.mode = Mode::Normal;
        }
        let context = self.stashed_context.clone();
        let namespace = self.stashed_namespace.clone();
        if self.restore_context_ok {
            if !namespace.is_empty() {
                self.namespace = namespace.clone();
                self.pending_commands
                    .push(Command::SwitchNamespace(namespace));
            }
        } else if !context.is_empty() {
            self.context = context.clone();
            self.namespace = if namespace.is_empty() {
                "default".to_string()
            } else {
                namespace.clone()
            };
            self.pending_commands.push(Command::SwitchContext(context));
            if !namespace.is_empty() {
                self.pending_commands
                    .push(Command::SwitchNamespace(namespace));
            }
        }
        if announce {
            self.toast_error("could not resume the last session");
        }
    }

    fn on_workloads(&mut self, kind: String, rows: Vec<WorkloadRow>) {
        match kind.as_str() {
            "Deploy" => self.deploys = rows,
            "StatefulSet" => self.statefulsets = rows,
            "DaemonSet" => self.daemonsets = rows,
            _ => {}
        }
        let anchor = self.workload_anchor.clone();
        if let Some(pos) = self.workloads().iter().position(|row| row.key() == anchor) {
            self.workload_cursor = pos;
        } else {
            let len = self.workloads().len();
            Self::clamp_cursor_len(len, &mut self.workload_cursor);
        }
        self.sync_anchor();
    }

    fn on_volumes(&mut self, kind: String, rows: Vec<VolumeRow>) {
        self.volumes.retain(|row| row.kind != kind);
        self.volumes.extend(rows);
        self.volumes.sort_by(|left, right| {
            volume_rank(&left.kind)
                .cmp(&volume_rank(&right.kind))
                .then(left.namespace.cmp(&right.namespace))
                .then(left.name.cmp(&right.name))
        });
        let anchor = self.volume_anchor.clone();
        if let Some(pos) = self.filtered_volumes().into_iter().position(|index| {
            self.volumes
                .get(index)
                .map(|row| row.key() == anchor)
                .unwrap_or(false)
        }) {
            self.volume_cursor = pos;
        } else {
            Self::clamp_cursor_len(self.filtered_volumes().len(), &mut self.volume_cursor);
        }
        self.sync_anchor();
    }

    fn on_certs(&mut self, kind: String, rows: Vec<CertRow>) {
        self.certs.retain(|row| row.kind != kind);
        self.certs.extend(rows);
        self.certs.sort_by(|left, right| {
            cert_rank(&left.kind)
                .cmp(&cert_rank(&right.kind))
                .then(left.namespace.cmp(&right.namespace))
                .then(left.name.cmp(&right.name))
        });
        let anchor = self.cert_anchor.clone();
        if let Some(pos) = self.filtered_certs().into_iter().position(|index| {
            self.certs
                .get(index)
                .map(|row| row.key() == anchor)
                .unwrap_or(false)
        }) {
            self.cert_cursor = pos;
        } else {
            Self::clamp_cursor_len(self.filtered_certs().len(), &mut self.cert_cursor);
        }
        self.sync_anchor();
    }

    fn on_api_catalog(&mut self, rows: Vec<ApiKind>) {
        self.api_kinds = rows;
        self.api_ready = true;
        self.api_loading = false;
        let anchor = self.api_anchor.clone();
        if let Some(pos) = self.filtered_api_kinds().into_iter().position(|index| {
            self.api_kinds
                .get(index)
                .map(|kind| kind.key() == anchor)
                .unwrap_or(false)
        }) {
            self.api_cursor = pos;
        } else {
            Self::clamp_cursor_len(self.filtered_api_kinds().len(), &mut self.api_cursor);
        }
        self.api_watch_key.clear();
        self.api_watch_hold = 0;
        self.sync_anchor();
    }

    fn on_api_objects(&mut self, key: String, rows: Vec<ApiObject>) {
        if self.selected_api_kind().map(|kind| kind.key()) != Some(key) {
            return;
        }
        self.api_loading = false;
        let anchor = self.api_object_anchor.clone();
        self.api_objects = rows;
        if let Some(pos) = self.filtered_api_objects().into_iter().position(|index| {
            self.api_objects
                .get(index)
                .map(|row| row.key() == anchor)
                .unwrap_or(false)
        }) {
            self.api_object_cursor = pos;
        } else {
            Self::clamp_cursor_len(
                self.filtered_api_objects().len(),
                &mut self.api_object_cursor,
            );
        }
        self.sync_anchor();
    }

    fn on_events(&mut self, rows: Vec<EventRow>) {
        let anchor = self.event_anchor.clone();
        let first = anchor.is_empty();
        self.events = rows;
        if first {
            self.event_cursor = self.filtered_events().len().saturating_sub(1);
        } else if let Some(pos) = self.filtered_events().into_iter().position(|index| {
            self.events
                .get(index)
                .map(|ev| ev.key() == anchor)
                .unwrap_or(false)
        }) {
            self.event_cursor = pos;
        } else {
            Self::clamp_cursor_len(self.filtered_events().len(), &mut self.event_cursor);
        }
        self.sync_anchor();
    }

    pub fn cluster_usage(&self) -> ClusterUsage {
        let mut cpu_m = 0u64;
        let mut mem_mib = 0u64;
        let mut cpu_alloc = 0u64;
        let mut mem_alloc = 0u64;
        let mut saw_cpu = false;
        let mut saw_mem = false;
        let mut samples = Vec::new();
        for node in &self.nodes {
            if let Some(value) = node.cpu_alloc_m {
                cpu_alloc = cpu_alloc.saturating_add(value);
                saw_cpu = true;
            }
            if let Some(value) = node.mem_alloc_mib {
                mem_alloc = mem_alloc.saturating_add(value);
                saw_mem = true;
            }
            if let Some(metric) = self.node_metrics.get(&node.name) {
                cpu_m = cpu_m.saturating_add(metric.cpu_m);
                mem_mib = mem_mib.saturating_add(metric.mem_mib);
                samples.push(metric);
            }
        }
        ClusterUsage {
            cpu_m,
            mem_mib,
            cpu_alloc: saw_cpu.then_some(cpu_alloc),
            mem_alloc: saw_mem.then_some(mem_alloc),
            cpu_hist: sum_hist(&samples, |metric| &metric.cpu_hist),
            mem_hist: sum_hist(&samples, |metric| &metric.mem_hist),
            ready: !samples.is_empty(),
        }
    }

    fn move_compare_horizontal(&mut self, dir: isize) -> Option<Command> {
        if let Some(next) = pane_neighbor(
            self.compare.panes.len(),
            self.compare.grid,
            self.compare.active,
            dir,
        ) {
            self.compare.active = next;
            return None;
        }
        let index = self.view.index();
        self.view = if dir < 0 {
            View::from_index(index.saturating_sub(1))
        } else {
            View::from_index((index + 1).min(View::last_index()))
        };
        None
    }

    fn on_metrics(&mut self, update: MetricsUpdate) {
        self.metrics_ok = update.available;
        if !update.available {
            return;
        }
        for sample in update.pods {
            let key = format!("{}/{}", sample.namespace, sample.name);
            match self.pod_metrics.entry(key) {
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().push(sample.cpu_m, sample.mem_mib);
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(LiveMetric::new(sample.cpu_m, sample.mem_mib));
                }
            }
        }
        for sample in update.nodes {
            match self.node_metrics.entry(sample.name) {
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().push(sample.cpu_m, sample.mem_mib);
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(LiveMetric::new(sample.cpu_m, sample.mem_mib));
                }
            }
        }
    }

    fn push_log(&mut self, pane_id: u64, line: LogLine) {
        if pane_id == 0 {
            self.single.push(line);
            return;
        }
        if let Some(pane) = self
            .compare
            .panes
            .iter_mut()
            .find(|pane| pane.id == pane_id)
        {
            pane.push(line);
        }
    }

    fn matches(&self, fields: &[&str]) -> bool {
        if self.filter.is_empty() {
            return true;
        }
        let query = self.filter.to_ascii_lowercase();
        fields
            .iter()
            .any(|field| field.to_ascii_lowercase().contains(&query))
    }

    fn nudge(&mut self, delta: isize) {
        let len = self.current_len();
        if len == 0 {
            return;
        }
        let cursor = self.current_cursor();
        let next = if delta < 0 {
            cursor.saturating_sub(delta.unsigned_abs())
        } else {
            (cursor + delta as usize).min(len - 1)
        };
        self.set_cursor(next);
        self.sync_anchor();
    }

    fn jump_list(&mut self, top: bool) {
        let len = self.current_len();
        if top || len == 0 {
            self.set_cursor(0);
        } else {
            self.set_cursor(len - 1);
        }
        self.sync_anchor();
    }

    fn current_len(&self) -> usize {
        match self.view {
            View::Pods => self.filtered_pods().len(),
            View::Workloads => self.workloads().len(),
            View::Nodes => self.filtered_nodes().len(),
            View::Services => self.filtered_services().len(),
            View::Events => self.filtered_events().len(),
            View::LogCompare => 0,
            View::Storage => self.filtered_volumes().len(),
            View::Certs => self.filtered_certs().len(),
            View::Resources => match self.api_focus {
                ApiFocus::Kinds => self.filtered_api_kinds().len(),
                ApiFocus::Objects => self.filtered_api_objects().len(),
            },
        }
    }

    fn current_cursor(&self) -> usize {
        match self.view {
            View::Pods => self.pod_cursor,
            View::Workloads => self.workload_cursor,
            View::Nodes => self.node_cursor,
            View::Services => self.service_cursor,
            View::Events => self.event_cursor,
            View::LogCompare => 0,
            View::Storage => self.volume_cursor,
            View::Certs => self.cert_cursor,
            View::Resources => match self.api_focus {
                ApiFocus::Kinds => self.api_cursor,
                ApiFocus::Objects => self.api_object_cursor,
            },
        }
    }

    fn set_cursor(&mut self, value: usize) {
        match self.view {
            View::Pods => self.pod_cursor = value,
            View::Workloads => self.workload_cursor = value,
            View::Nodes => self.node_cursor = value,
            View::Services => self.service_cursor = value,
            View::Events => self.event_cursor = value,
            View::LogCompare => {}
            View::Storage => self.volume_cursor = value,
            View::Certs => self.cert_cursor = value,
            View::Resources => match self.api_focus {
                ApiFocus::Kinds => {
                    if self.api_cursor != value {
                        self.api_watch_hold = 0;
                    }
                    self.api_cursor = value;
                }
                ApiFocus::Objects => self.api_object_cursor = value,
            },
        }
    }

    fn sync_anchor(&mut self) {
        match self.view {
            View::Pods => {
                if let Some(pod) = self.selected_pod() {
                    self.pod_anchor = pod.key();
                }
            }
            View::Workloads => {
                if let Some(row) = self.workloads().get(self.workload_cursor) {
                    self.workload_anchor = row.key();
                }
            }
            View::Nodes => {
                if let Some(index) = self.filtered_nodes().get(self.node_cursor)
                    && let Some(node) = self.nodes.get(*index)
                {
                    self.node_anchor = node.name.clone();
                }
            }
            View::Services => {
                if let Some(index) = self.filtered_services().get(self.service_cursor)
                    && let Some(svc) = self.services.get(*index)
                {
                    self.service_anchor = svc.key();
                }
            }
            View::Events => {
                if let Some(index) = self.filtered_events().get(self.event_cursor)
                    && let Some(event) = self.events.get(*index)
                {
                    self.event_anchor = event.key();
                }
            }
            View::LogCompare => {}
            View::Storage => {
                if let Some(index) = self.filtered_volumes().get(self.volume_cursor)
                    && let Some(row) = self.volumes.get(*index)
                {
                    self.volume_anchor = row.key();
                }
            }
            View::Certs => {
                if let Some(index) = self.filtered_certs().get(self.cert_cursor)
                    && let Some(row) = self.certs.get(*index)
                {
                    self.cert_anchor = row.key();
                }
            }
            View::Resources => {
                if let Some(kind) = self.selected_api_kind() {
                    self.api_anchor = kind.key();
                }
                if let Some(index) = self.filtered_api_objects().get(self.api_object_cursor)
                    && let Some(row) = self.api_objects.get(*index)
                {
                    self.api_object_anchor = row.key();
                }
            }
        }
    }

    fn clamp_view_cursor(&mut self) {
        let len = self.current_len();
        let cursor = self.current_cursor();
        if len == 0 {
            self.set_cursor(0);
        } else if cursor >= len {
            self.set_cursor(len - 1);
        }
    }

    fn clamp_cursor_len(len: usize, cursor: &mut usize) {
        if len == 0 {
            *cursor = 0;
        } else if *cursor >= len {
            *cursor = len - 1;
        }
    }

    fn toggle_selected(&mut self) {
        let Some(key) = self.selected_pod().map(|pod| pod.key()) else {
            return;
        };
        if !self.selected.insert(key.clone()) {
            self.selected.remove(&key);
        }
    }

    fn open_help(&mut self) {
        if self.mode != Mode::Help {
            self.help_return = self.mode.clone();
        }
        self.mode = Mode::Help;
    }

    fn open_contexts(&mut self) {
        self.modal_query.clear();
        self.mode = Mode::Contexts;
        self.refresh_modal();
        self.modal_cursor = self
            .modal_hits
            .iter()
            .position(|hit| {
                self.contexts
                    .get(hit.index)
                    .map(|name| name == &self.context)
                    .unwrap_or(false)
            })
            .unwrap_or(0);
    }

    fn open_namespaces(&mut self) {
        self.modal_query.clear();
        self.mode = Mode::Namespaces;
        self.refresh_modal();
        let current = if self.namespace == "*" {
            "All Namespaces"
        } else {
            self.namespace.as_str()
        };
        let items = self.namespace_items();
        self.modal_cursor = self
            .modal_hits
            .iter()
            .position(|hit| {
                items
                    .get(hit.index)
                    .map(|item| item == current)
                    .unwrap_or(false)
            })
            .unwrap_or(0);
    }

    fn open_add_pane(&mut self) {
        if self.compare.panes.len() >= 4 {
            self.toast_error("Log compare holds at most 4 panes");
            return;
        }
        self.modal_query.clear();
        self.mode = Mode::AddPane;
        self.refresh_modal();
        self.modal_cursor = 0;
    }

    fn namespace_items(&self) -> Vec<String> {
        let mut items = vec!["All Namespaces".to_string()];
        items.extend(self.namespaces.iter().cloned());
        items
    }

    fn refresh_modal(&mut self) {
        let items = match self.mode {
            Mode::Contexts => self.contexts.clone(),
            Mode::Namespaces => self.namespace_items(),
            Mode::AddPane => self.pods.iter().map(|pod| pod.key()).collect(),
            _ => return,
        };
        let query = self.modal_query.clone();
        let mut finder = std::mem::take(&mut self.fuzzy);
        let mut hits = finder.rank(&query, &items);
        self.fuzzy = finder;
        if self.mode == Mode::Contexts && query.is_empty() {
            hits.sort_by_key(|hit| {
                let name = items.get(hit.index).cloned().unwrap_or_default();
                let favorite = if self.favorites.iter().any(|item| item == &name) {
                    0
                } else {
                    1
                };
                (favorite, name)
            });
        }
        self.modal_hits = hits;
        if self.modal_hits.is_empty() {
            self.modal_cursor = 0;
        } else if self.modal_cursor >= self.modal_hits.len() {
            self.modal_cursor = self.modal_hits.len() - 1;
        }
    }

    fn move_modal(&mut self, delta: isize) {
        let len = self.modal_hits.len();
        if len == 0 {
            self.modal_cursor = 0;
            return;
        }
        if delta < 0 {
            self.modal_cursor = self.modal_cursor.saturating_sub(delta.unsigned_abs());
        } else {
            self.modal_cursor = (self.modal_cursor + delta as usize).min(len - 1);
        }
    }

    fn confirm_fuzzy(&mut self, kind: FuzzyKind) -> Option<Command> {
        let hit = self.modal_hits.get(self.modal_cursor).cloned()?;
        match kind {
            FuzzyKind::Contexts => {
                let name = self.contexts.get(hit.index)?.clone();
                self.mode = Mode::Normal;
                self.modal_query.clear();
                if name == self.context {
                    None
                } else {
                    Some(Command::SwitchContext(name))
                }
            }
            FuzzyKind::Namespaces => {
                let label = self.namespace_items().get(hit.index)?.clone();
                let namespace = if label == "All Namespaces" {
                    "*".to_string()
                } else {
                    label
                };
                self.mode = Mode::Normal;
                self.modal_query.clear();
                if namespace == self.namespace {
                    None
                } else {
                    Some(Command::SwitchNamespace(namespace))
                }
            }
            FuzzyKind::AddPane => {
                let key = self.pods.get(hit.index)?.key();
                self.mode = Mode::Normal;
                self.modal_query.clear();
                self.add_compare_pod(&key)
            }
        }
    }

    fn toggle_favorite(&mut self) {
        let Some(hit) = self.modal_hits.get(self.modal_cursor) else {
            return;
        };
        let Some(name) = self.contexts.get(hit.index).cloned() else {
            return;
        };
        if let Some(pos) = self.favorites.iter().position(|item| item == &name) {
            self.favorites.remove(pos);
        } else {
            self.favorites.push(name);
        }
        self.save_config();
        self.refresh_modal();
    }

    fn begin_filter(&mut self, target: FilterTarget) {
        self.filter_return = self.mode.clone();
        self.filter_target = target;
        self.single_search_backup = None;
        self.compare_search_backup.clear();
        self.filter_backup = match target {
            FilterTarget::List => self.filter.clone(),
            FilterTarget::Single => {
                self.single_search_backup = Some(PaneSearchBackup::capture(&self.single));
                self.single.filter.clone()
            }
            FilterTarget::Highlight => {
                self.compare_search_backup = self
                    .compare
                    .panes
                    .iter()
                    .map(PaneSearchBackup::capture)
                    .collect();
                if self.compare.highlight.is_empty() {
                    self.compare
                        .active_pane()
                        .map(|pane| pane.filter.clone())
                        .unwrap_or_default()
                } else {
                    self.compare.highlight.clone()
                }
            }
        };
        self.filter_draft = self.filter_backup.clone();
        if target == FilterTarget::Highlight {
            for pane in &mut self.compare.panes {
                pane.search_only = false;
            }
        }
        self.mode = Mode::Filter;
        if self.log_searching() && !self.filter_draft.trim().is_empty() {
            self.apply_filter_draft();
            self.preview_log_search();
        }
    }

    fn apply_filter_draft(&mut self) {
        let draft = self.filter_draft.clone();
        match self.filter_target {
            FilterTarget::List => {
                self.filter = draft;
                self.clamp_view_cursor();
            }
            FilterTarget::Single => {
                let (regex, case, only) = (
                    self.single.search_regex,
                    self.single.search_case,
                    self.single.search_only,
                );
                self.single.set_search(draft, regex, case, only);
            }
            FilterTarget::Highlight => {
                let (regex, case, only) = self
                    .compare
                    .active_pane()
                    .map(|pane| (pane.search_regex, pane.search_case, pane.search_only))
                    .unwrap_or((false, false, false));
                for pane in &mut self.compare.panes {
                    pane.set_search(draft.clone(), regex, case, only);
                }
                self.compare.highlight = draft;
            }
        }
    }

    fn commit_filter(&mut self) {
        self.apply_filter_draft();
    }

    fn restore_filter(&mut self) {
        self.filter_draft = self.filter_backup.clone();
        match self.filter_target {
            FilterTarget::List => {
                self.filter = self.filter_backup.clone();
                self.clamp_view_cursor();
            }
            FilterTarget::Single => {
                if let Some(backup) = self.single_search_backup.clone() {
                    backup.restore(&mut self.single);
                }
            }
            FilterTarget::Highlight => {
                self.compare.highlight = self.filter_backup.clone();
                for (pane, backup) in self
                    .compare
                    .panes
                    .iter_mut()
                    .zip(self.compare_search_backup.iter())
                {
                    backup.restore(pane);
                }
            }
        }
    }

    pub fn log_searching(&self) -> bool {
        matches!(
            self.filter_target,
            FilterTarget::Single | FilterTarget::Highlight
        )
    }

    fn compare_search_active(&self) -> bool {
        !self.compare.highlight.is_empty()
            || self.compare.panes.iter().any(|pane| pane.search_active())
    }

    pub fn log_search_status(&self) -> String {
        let pane = match self.filter_target {
            FilterTarget::Single => Some(&self.single),
            FilterTarget::Highlight => self.compare.active_pane(),
            FilterTarget::List => None,
        };
        let Some(pane) = pane else {
            return String::new();
        };
        if !pane.search_error.is_empty() {
            return pane.search_error.clone();
        }
        if self.filter_draft.trim().is_empty() {
            return "type to search".into();
        }
        let here = match pane.search_spot() {
            Some(spot) if spot.n > 0 => format!("{}/{}", spot.n, spot.total),
            Some(spot) => format!("{} matches", spot.total),
            None => "no matches".into(),
        };
        if self.filter_target != FilterTarget::Highlight {
            return here;
        }
        let panes = self.compare.panes.len();
        let hits: usize = self
            .compare
            .panes
            .iter()
            .map(|item| item.search_spot().map(|spot| spot.total).unwrap_or(0))
            .sum();
        format!("{here} in this pane · {hits} across {panes} panes")
    }

    fn flip_log_search(&mut self, which: u8) {
        if !self.log_searching() {
            return;
        }
        let flip = |pane: &mut LogPane| match which {
            0 => pane.search_regex = !pane.search_regex,
            1 => pane.search_case = !pane.search_case,
            _ => pane.search_only = !pane.search_only,
        };
        match self.filter_target {
            FilterTarget::Single => flip(&mut self.single),
            FilterTarget::Highlight => {
                for pane in &mut self.compare.panes {
                    flip(pane);
                }
            }
            FilterTarget::List => return,
        }
        self.apply_filter_draft();
        self.preview_log_search();
    }

    fn preview_log_search(&mut self) {
        if !self.log_searching() || self.filter_draft.trim().is_empty() {
            return;
        }
        let viewport = self.log_viewport();
        match self.filter_target {
            FilterTarget::Single => {
                self.single.focus_search(viewport);
            }
            FilterTarget::Highlight => {
                for pane in &mut self.compare.panes {
                    pane.focus_search(viewport);
                }
                self.align_search(viewport);
            }
            FilterTarget::List => {}
        }
    }

    fn finish_log_search(&mut self) {
        if !self.log_searching() || self.filter_draft.trim().is_empty() {
            return;
        }
        self.preview_log_search();
        let spot = match self.filter_target {
            FilterTarget::Single => self.single.search_spot(),
            FilterTarget::Highlight => self
                .compare
                .active_pane()
                .and_then(|pane| pane.search_spot()),
            FilterTarget::List => None,
        };
        self.toast_search(spot);
    }

    fn step_log_search(&mut self, forward: bool) {
        let viewport = self.log_viewport();
        let single = self.mode == Mode::Logs
            || (self.mode == Mode::Filter && self.filter_target == FilterTarget::Single);
        let compare = (self.mode == Mode::Normal && self.view == View::LogCompare)
            || (self.mode == Mode::Filter && self.filter_target == FilterTarget::Highlight);
        let spot = if single {
            if !self.single.search_active() {
                self.toast_info("press / to search");
                return;
            }
            self.single.jump_search(forward, viewport)
        } else if compare {
            let active = self
                .compare
                .active_pane()
                .map(|pane| pane.search_active())
                .unwrap_or(false);
            if !active {
                self.toast_info("press / to search every pane");
                return;
            }
            let spot = self
                .compare
                .active_pane_mut()
                .and_then(|pane| pane.jump_search(forward, viewport));
            self.align_search(viewport);
            spot
        } else {
            None
        };
        self.toast_search(spot);
    }

    fn align_search(&mut self, viewport: usize) {
        if !self.compare.sync {
            return;
        }
        let Some(ts) = self
            .compare
            .active_pane()
            .and_then(|pane| pane.current_hit_ts())
        else {
            return;
        };
        let active = self.compare.active;
        for (index, pane) in self.compare.panes.iter_mut().enumerate() {
            if index != active {
                pane.align_to(ts);
            }
        }
        let _ = viewport;
    }

    fn toast_search(&mut self, spot: Option<crate::model::SearchSpot>) {
        match spot {
            Some(spot) => self.toast_info(format!("match {}/{}", spot.n, spot.total)),
            None => self.toast_info("no matches"),
        }
    }

    fn start_with_container(&mut self, purpose: PickPurpose) -> Option<Command> {
        let Some(pod) = self.selected_pod() else {
            self.toast_error("No pod selected");
            return None;
        };
        let namespace = pod.namespace.clone();
        let name = pod.name.clone();
        let containers = match purpose {
            PickPurpose::Logs | PickPurpose::PreviousLogs => pod.containers_for_logs().to_vec(),
            PickPurpose::Exec | PickPurpose::Command => pod.containers.clone(),
        };
        if containers.len() <= 1 {
            let container = containers.first().cloned().unwrap_or_default();
            return self.finish_container(purpose, namespace, name, container);
        }
        let preferred = match purpose {
            PickPurpose::Logs | PickPurpose::PreviousLogs => pod.default_log_container(),
            PickPurpose::Exec | PickPurpose::Command => String::new(),
        };
        self.pick_purpose = purpose;
        self.pick_namespace = namespace;
        self.pick_pod = name;
        self.modal_cursor = containers
            .iter()
            .position(|item| item == &preferred)
            .unwrap_or(0);
        self.pick_containers = containers;
        self.mode = Mode::PickContainer;
        None
    }

    fn finish_container(
        &mut self,
        purpose: PickPurpose,
        namespace: String,
        pod: String,
        container: String,
    ) -> Option<Command> {
        match purpose {
            PickPurpose::Exec => Some(Command::Exec(ExecRequest {
                namespace,
                pod,
                container,
                command: String::new(),
                run_id: 0,
            })),
            PickPurpose::Command => {
                self.command_namespace = namespace;
                self.command_pod = pod;
                self.command_container = container;
                self.mode = Mode::Command;
                None
            }
            PickPurpose::Logs | PickPurpose::PreviousLogs => {
                let selected = self
                    .pods
                    .iter()
                    .find(|item| item.namespace == namespace && item.name == pod)
                    .cloned();
                let containers = selected
                    .as_ref()
                    .map(|item| item.containers_for_logs().to_vec())
                    .unwrap_or_else(|| {
                        if container.is_empty() {
                            Vec::new()
                        } else {
                            vec![container.clone()]
                        }
                    });
                self.single = LogPane::new(0, namespace, pod, container, containers);
                let previous = purpose == PickPurpose::PreviousLogs
                    || selected
                        .as_ref()
                        .is_some_and(|item| item.prefers_previous_logs());
                if previous {
                    self.single.previous = true;
                    self.single.follow = false;
                    self.toast_info("showing previous container logs");
                }
                self.mode = Mode::Logs;
                Some(Command::StartSingle(self.single.request()))
            }
        }
    }

    fn open_compare(&mut self) -> Option<Command> {
        let mut keys: Vec<String> = self.selected.iter().cloned().collect();
        keys.sort();
        if keys.len() < 2 {
            self.toast_error("Select 2–4 pods with Space, then press L");
            return None;
        }
        if keys.len() > 4 {
            self.toast_error("Log compare supports up to 4 pods");
            return None;
        }
        let mut panes = Vec::new();
        for key in keys {
            let Some(pod) = self.pods.iter().find(|pod| pod.key() == key) else {
                continue;
            };
            let container = pod.default_log_container();
            let id = self.compare.next_id;
            self.compare.next_id = self.compare.next_id.saturating_add(1);
            let mut pane = LogPane::new(
                id,
                pod.namespace.clone(),
                pod.name.clone(),
                container,
                pod.containers_for_logs().to_vec(),
            );
            if pod.prefers_previous_logs() {
                pane.previous = true;
                pane.follow = false;
            }
            panes.push(pane);
        }
        if panes.len() < 2 {
            self.toast_error("Those pods are no longer in the list");
            return None;
        }
        let requests = panes.iter().map(|pane| pane.request()).collect();
        self.compare.panes = panes;
        self.compare.active = 0;
        self.view = View::LogCompare;
        self.mode = Mode::Normal;
        Some(Command::SyncCompare(requests))
    }

    fn add_compare_pod(&mut self, key: &str) -> Option<Command> {
        if self.compare.panes.len() >= 4 {
            self.toast_error("Log compare holds at most 4 panes");
            return None;
        }
        if self.compare.panes.iter().any(|pane| {
            pane.title().starts_with(key) || format!("{}/{}", pane.namespace, pane.pod) == key
        }) {
            self.toast_info("that pod is already open");
            return None;
        }
        let pod = self.pods.iter().find(|pod| pod.key() == key)?.clone();
        let container = pod.default_log_container();
        let id = self.compare.next_id;
        self.compare.next_id = self.compare.next_id.saturating_add(1);
        let mut pane = LogPane::new(
            id,
            pod.namespace.clone(),
            pod.name.clone(),
            container,
            pod.containers_for_logs().to_vec(),
        );
        if pod.prefers_previous_logs() {
            pane.previous = true;
            pane.follow = false;
        }
        let request = pane.request();
        self.compare.panes.push(pane);
        self.compare.active = self.compare.panes.len() - 1;
        Some(Command::RestartPane(request))
    }

    fn close_pane(&mut self) -> Option<Command> {
        let pane = self.compare.panes.get(self.compare.active)?;
        let id = pane.id;
        self.compare.panes.remove(self.compare.active);
        if self.compare.active >= self.compare.panes.len() {
            self.compare.active = self.compare.panes.len().saturating_sub(1);
        }
        Some(Command::StopPane(id))
    }

    fn toggle_active_level(&mut self, level: LogLevel) {
        if let Some(pane) = self.compare.active_pane_mut() {
            pane.toggle_level(level);
        }
    }

    fn toggle_previous(&mut self, single: bool) -> Option<Command> {
        let pane = if single {
            &mut self.single
        } else {
            self.compare.active_pane_mut()?
        };
        pane.previous = !pane.previous;
        pane.lines.clear();
        pane.follow = !pane.previous;
        pane.closed = false;
        let request = pane.request();
        Some(Command::RestartPane(request))
    }

    fn cycle_container(&mut self, step: isize, single: bool) -> Option<Command> {
        let changed = if single {
            self.single.cycle_container(step)
        } else {
            self.compare.active_pane_mut()?.cycle_container(step)
        };
        if !changed {
            self.toast_info("this pod has one container");
            return None;
        }
        let request = if single {
            self.single.request()
        } else {
            self.compare.active_pane()?.request()
        };
        Some(Command::RestartPane(request))
    }

    fn scroll_active(&mut self, delta: isize, viewport: usize) {
        let sync = self.compare.sync;
        if let Some(pane) = self.compare.active_pane_mut() {
            pane.scroll_by(delta, viewport);
        }
        if sync {
            self.sync_scroll(viewport);
        }
    }

    fn jump_active(&mut self, top: bool, viewport: usize) {
        let sync = self.compare.sync;
        if let Some(pane) = self.compare.active_pane_mut() {
            pane.jump(top, viewport);
        }
        if sync {
            self.sync_scroll(viewport);
        }
    }

    fn sync_scroll(&mut self, viewport: usize) {
        let active = self.compare.active;
        let Some(pane) = self.compare.panes.get(active) else {
            return;
        };
        let visible = pane.filtered_indices();
        let top = if pane.follow {
            visible.len().saturating_sub(viewport.max(1))
        } else {
            pane.scroll_top.min(visible.len().saturating_sub(1))
        };
        let Some(&index) = visible.get(top) else {
            return;
        };
        let Some(stamp) = pane.lines.get(index).and_then(|line| line.ts) else {
            return;
        };
        let others: Vec<usize> = (0..self.compare.panes.len())
            .filter(|i| *i != active)
            .collect();
        for index in others {
            if let Some(pane) = self.compare.panes.get_mut(index) {
                pane.align_to(stamp);
            }
        }
    }

    fn export_logs(&mut self) {
        if self.compare.panes.is_empty() {
            self.toast_error("Nothing to export");
            return;
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let path = format!("fakos-compare-{stamp}.log");
        let mut body = String::new();
        body.push_str(&format!(
            "# fakos log compare  context {}  namespace {}\n\n",
            self.context,
            self.namespace_label()
        ));
        for pane in &self.compare.panes {
            body.push_str(&format!("===== {} =====\n", pane.title()));
            for line in &pane.lines {
                if !pane.line_visible(line) {
                    continue;
                }
                if let Some(stamp) = line.ts {
                    body.push_str(&stamp.to_rfc3339());
                    body.push(' ');
                }
                body.push_str(&line.text);
                body.push('\n');
            }
            body.push('\n');
        }
        match fs::write(&path, body) {
            Ok(()) => {
                restrict_file(std::path::Path::new(&path));
                self.toast_success(format!("exported {path}"));
            }
            Err(err) => self.toast_error(format!("export: {err}")),
        }
    }

    fn open_describe(&mut self) {
        if self.selected_pod().is_none() {
            self.toast_error("No pod selected");
            return;
        }
        self.describe_focus = DescribeFocus::Spec;
        self.describe_spec_scroll = 0;
        self.describe_event_scroll = 0;
        self.mode = Mode::Describe;
    }

    fn scroll_describe(&mut self, delta: i16) {
        let slot = match self.describe_focus {
            DescribeFocus::Spec => &mut self.describe_spec_scroll,
            DescribeFocus::Events => &mut self.describe_event_scroll,
        };
        if delta < 0 {
            *slot = slot.saturating_sub(delta.unsigned_abs());
        } else {
            *slot = slot.saturating_add(delta as u16);
        }
    }

    fn set_describe_scroll(&mut self, value: u16) {
        match self.describe_focus {
            DescribeFocus::Spec => self.describe_spec_scroll = value,
            DescribeFocus::Events => self.describe_event_scroll = value,
        }
    }

    fn open_forward(&mut self) {
        let Some(pod) = self.selected_pod() else {
            if self.forwards.is_empty() {
                self.toast_error("Select a pod to port-forward");
                return;
            }
            self.mode = Mode::PortForward;
            return;
        };
        let remote = pod.ports.first().copied().unwrap_or(8080);
        let local = if remote < 1024 {
            remote.saturating_add(8000)
        } else {
            remote
        };
        self.pf_local = local.to_string();
        self.pf_remote = remote.to_string();
        self.pf_field = 0;
        self.pf_cursor = 0;
        self.mode = Mode::PortForward;
    }

    fn submit_forward(&mut self) -> Option<Command> {
        let local = match self.pf_local.parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.toast_error("local port must be 1–65535");
                return None;
            }
        };
        let remote = match self.pf_remote.parse::<u16>() {
            Ok(port) if port > 0 => port,
            _ => {
                self.toast_error("remote port must be 1–65535");
                return None;
            }
        };
        let Some(pod) = self.selected_pod() else {
            self.toast_error("Select a pod to port-forward");
            return None;
        };
        let request = ForwardRequest {
            namespace: pod.namespace.clone(),
            pod: pod.name.clone(),
            local_port: local,
            remote_port: remote,
        };
        self.toast_info(format!("opening 127.0.0.1:{local} → pod:{remote}"));
        Some(Command::StartForward(request))
    }

    fn open_debug(&mut self) {
        if self.view != View::Pods {
            self.toast_error("Select a pod to attach a debug container");
            return;
        }
        if self.selected_pod().is_none() {
            self.toast_error("No pod selected");
            return;
        }
        self.debug_image = 0;
        self.debug_container = 0;
        self.debug_focus = 0;
        self.mode = Mode::Debug;
    }

    fn nudge_debug(&mut self, delta: isize) {
        if self.debug_focus == 0 {
            let len = DEBUG_IMAGES.len();
            self.debug_image = shift_index(self.debug_image, delta, len);
        } else {
            let len = self
                .selected_pod()
                .map(|pod| pod.containers.len())
                .unwrap_or(0);
            if len > 0 {
                self.debug_container = shift_index(self.debug_container, delta, len);
            }
        }
    }

    fn submit_debug(&mut self) -> Option<Command> {
        let Some(pod) = self.selected_pod() else {
            self.toast_error("No pod selected");
            return None;
        };
        let namespace = pod.namespace.clone();
        let name = pod.name.clone();
        let target = pod
            .containers
            .get(self.debug_container)
            .cloned()
            .unwrap_or_default();
        let image = DEBUG_IMAGES
            .get(self.debug_image)
            .copied()
            .unwrap_or(DEBUG_IMAGES[0])
            .to_string();
        self.mode = Mode::Normal;
        self.toast_info(format!("starting {image}"));
        Some(Command::LaunchDebug(DebugRequest {
            namespace,
            pod: name,
            target,
            image,
        }))
    }

    fn open_yaml(&mut self) -> Option<Command> {
        let request = match self.view {
            View::Pods | View::LogCompare => {
                let pod = self.selected_pod()?;
                YamlRequest::basic(YamlKind::Pod, pod.namespace.clone(), pod.name.clone())
            }
            View::Workloads => {
                let row = (*self.workloads().get(self.workload_cursor)?).clone();
                let kind = match row.kind.as_str() {
                    "StatefulSet" => YamlKind::StatefulSet,
                    "DaemonSet" => YamlKind::DaemonSet,
                    _ => YamlKind::Deployment,
                };
                YamlRequest::basic(kind, row.namespace.clone(), row.name.clone())
            }
            View::Services => {
                let index = *self.filtered_services().get(self.service_cursor)?;
                let svc = self.services.get(index)?;
                YamlRequest::basic(YamlKind::Service, svc.namespace.clone(), svc.name.clone())
            }
            View::Nodes => {
                let index = *self.filtered_nodes().get(self.node_cursor)?;
                let node = self.nodes.get(index)?;
                YamlRequest::basic(YamlKind::Node, String::new(), node.name.clone())
            }
            View::Events => {
                self.toast_info(
                    "YAML inspection is available on pods, workloads, services, nodes, storage, certificates, and resources",
                );
                return None;
            }
            View::Storage => {
                let index = *self.filtered_volumes().get(self.volume_cursor)?;
                let row = self.volumes.get(index)?;
                let kind = match row.kind.as_str() {
                    "PV" => YamlKind::PersistentVolume,
                    "Class" => YamlKind::StorageClass,
                    "Drive" => YamlKind::VolumeAttachment,
                    "CSI" => YamlKind::CsiDriver,
                    _ => YamlKind::PersistentVolumeClaim,
                };
                let namespace = if row.namespace == "-" {
                    String::new()
                } else {
                    row.namespace.clone()
                };
                YamlRequest::basic(kind, namespace, row.name.clone())
            }
            View::Certs => {
                let index = *self.filtered_certs().get(self.cert_cursor)?;
                let row = self.certs.get(index)?;
                let kind = match row.kind.as_str() {
                    "Request" => YamlKind::CertificateRequest,
                    "Issuer" => YamlKind::Issuer,
                    "Cluster" => YamlKind::ClusterIssuer,
                    "CSR" => YamlKind::CertificateSigningRequest,
                    "TLS" => YamlKind::TlsSecret,
                    "Order" => YamlKind::Order,
                    "Challenge" => YamlKind::Challenge,
                    _ => YamlKind::Certificate,
                };
                let namespace = if row.namespace == "-" {
                    String::new()
                } else {
                    row.namespace.clone()
                };
                YamlRequest::basic(kind, namespace, row.name.clone())
            }
            View::Resources => {
                if self.api_focus == ApiFocus::Kinds {
                    self.toast_info("press tab, then Y, to open an object");
                    return None;
                }
                let kind = self.selected_api_kind()?.clone();
                let index = *self.filtered_api_objects().get(self.api_object_cursor)?;
                let row = self.api_objects.get(index)?;
                let namespace = if row.namespace == "-" {
                    String::new()
                } else {
                    row.namespace.clone()
                };
                YamlRequest {
                    kind: YamlKind::Dynamic,
                    namespace,
                    name: row.name.clone(),
                    group: kind.group,
                    version: kind.version,
                    plural: kind.plural,
                    resource: kind.kind,
                }
            }
        };
        Some(Command::Yaml(request))
    }

    fn theme_shortcut(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('T') => {
                self.cycle_theme();
                true
            }
            KeyCode::Char('S') => {
                self.open_settings();
                true
            }
            _ => false,
        }
    }

    fn cycle_theme(&mut self) {
        self.theme = crate::theme::next_id(&self.theme).to_string();
        self.settings_cursor = crate::theme::index_of(&self.theme);
        self.save_config();
        self.toast_info(format!(
            "theme · {}",
            crate::theme::resolve(&self.theme).name
        ));
    }

    fn open_settings(&mut self) {
        self.settings_cursor = crate::theme::index_of(&self.theme);
        self.mode = Mode::Settings;
    }

    fn key_settings(&mut self, key: KeyEvent) -> Option<Command> {
        let len = crate::theme::all().len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {
                self.save_config();
                self.mode = Mode::Normal;
                self.toast_info(format!(
                    "theme · {}",
                    crate::theme::resolve(&self.theme).name
                ));
                None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                if len > 0 {
                    self.settings_cursor = (self.settings_cursor + 1).min(len - 1);
                    self.preview_theme();
                }
                None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.settings_cursor = self.settings_cursor.saturating_sub(1);
                self.preview_theme();
                None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.settings_cursor = 0;
                self.preview_theme();
                None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.settings_cursor = len.saturating_sub(1);
                self.preview_theme();
                None
            }
            _ => None,
        }
    }

    fn preview_theme(&mut self) {
        if let Some(spec) = crate::theme::all().get(self.settings_cursor) {
            self.theme = spec.id.to_string();
        }
    }

    pub fn save_config(&mut self) {
        if !self.connected || self.pending_restore {
            return;
        }
        let Some(path) = config_path() else {
            return;
        };
        let config = self.session_config();
        let Ok(text) = toml::to_string_pretty(&config) else {
            return;
        };
        if text == self.session_written {
            return;
        }
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
            restrict_dir(parent);
        }
        if fs::write(&path, &text).is_ok() {
            restrict_file(&path);
            self.session_written = text;
        }
    }

    fn session_config(&self) -> UserConfig {
        let mut selected: Vec<String> = self.selected.iter().cloned().collect();
        selected.sort();
        UserConfig {
            theme: self.theme.clone(),
            favorites: self.favorites.clone(),
            context: self.context.clone(),
            namespace: self.namespace.clone(),
            view: self.view.id().to_string(),
            filter: self.filter.clone(),
            selected,
            pod: self.pod_anchor.clone(),
            workload: self.workload_anchor.clone(),
            node: self.node_anchor.clone(),
            service: self.service_anchor.clone(),
            event: self.event_anchor.clone(),
            volume: self.volume_anchor.clone(),
            cert: self.cert_anchor.clone(),
            api: self.api_anchor.clone(),
            api_object: self.api_object_anchor.clone(),
            api_crd: self.api_crd_only,
            compare: SavedCompare {
                panes: self.compare.panes.iter().map(saved_from_pane).collect(),
                active: self.compare.active,
                sync: self.compare.sync,
                grid: self.compare.grid,
                highlight: self.compare.highlight.clone(),
            },
            logs: saved_from_pane(&self.single),
            logs_open: self.mode == Mode::Logs && !self.single.pod.is_empty(),
        }
    }

    pub fn toast_info(&mut self, text: impl Into<String>) {
        self.push_toast(ToastKind::Info, text.into(), 4);
    }

    pub fn toast_success(&mut self, text: impl Into<String>) {
        self.push_toast(ToastKind::Success, text.into(), 3);
    }

    pub fn toast_error(&mut self, text: impl Into<String>) {
        self.push_toast(ToastKind::Error, text.into(), 6);
    }

    fn push_toast(&mut self, kind: ToastKind, text: String, secs: u64) {
        if self
            .toast
            .as_ref()
            .map(|toast| toast.text == text)
            .unwrap_or(false)
        {
            if let Some(toast) = self.toast.as_mut() {
                toast.until = Instant::now() + Duration::from_secs(secs);
                toast.kind = kind;
            }
            return;
        }
        self.toast = Some(Toast {
            kind,
            text,
            until: Instant::now() + Duration::from_secs(secs),
        });
    }
}

pub struct ClusterUsage {
    pub cpu_m: u64,
    pub mem_mib: u64,
    pub cpu_alloc: Option<u64>,
    pub mem_alloc: Option<u64>,
    pub cpu_hist: Vec<u64>,
    pub mem_hist: Vec<u64>,
    pub ready: bool,
}

fn sum_hist(
    samples: &[&crate::model::LiveMetric],
    pick: fn(&crate::model::LiveMetric) -> &std::collections::VecDeque<u64>,
) -> Vec<u64> {
    let len = samples
        .iter()
        .map(|metric| pick(metric).len())
        .max()
        .unwrap_or(0);
    let mut totals = vec![0u64; len];
    for metric in samples {
        let hist = pick(metric);
        let offset = len - hist.len();
        for (index, value) in hist.iter().enumerate() {
            totals[offset + index] = totals[offset + index].saturating_add(*value);
        }
    }
    totals
}

fn pane_neighbor(count: usize, grid: bool, active: usize, dir: isize) -> Option<usize> {
    if count <= 1 || dir == 0 {
        return None;
    }
    if count == 3 && grid {
        return match (active, dir) {
            (0, 1) => Some(1),
            (1, -1) => Some(0),
            _ => None,
        };
    }
    let cols = match count {
        2 => 2,
        3 => 3,
        4 if !grid => 4,
        _ => 2,
    };
    let col = active % cols;
    let row = active / cols;
    let next_col = col as isize + dir;
    if next_col < 0 || next_col >= cols as isize {
        return None;
    }
    let next = row * cols + next_col as usize;
    (next < count).then_some(next)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FuzzyKind {
    Contexts,
    Namespaces,
    AddPane,
}

fn shift_index(current: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    if delta < 0 {
        current.saturating_sub(delta.unsigned_abs())
    } else {
        (current + delta as usize).min(len - 1)
    }
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("fakos").join("config.toml"))
}

fn restrict_file(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn restrict_dir(path: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            out.push(ch);
            continue;
        }
        match chars.peek().copied() {
            Some('[') => {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            Some(']') => {
                chars.next();
                for next in chars.by_ref() {
                    if next == '\u{7}' || next == '\u{1b}' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn split_output(partial: &mut String, after_cr: &mut bool, chunk: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for ch in chunk.chars() {
        let returned = std::mem::replace(after_cr, false);
        match ch {
            '\n' => lines.push(std::mem::take(partial)),
            '\r' => *after_cr = true,
            other => {
                if returned {
                    partial.clear();
                }
                partial.push(other);
            }
        }
    }
    lines
}

fn load_config() -> UserConfig {
    let Some(path) = config_path() else {
        return default_config();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return default_config();
    };
    toml::from_str(&text).unwrap_or_else(|_| default_config())
}

fn pane_from_saved(id: u64, saved: &SavedPane) -> LogPane {
    let mut pane = LogPane::new(
        id,
        saved.namespace.clone(),
        saved.pod.clone(),
        saved.container.clone(),
        Vec::new(),
    );
    pane.set_search(
        saved.filter.clone(),
        saved.search_regex,
        saved.search_case,
        saved.search_only,
    );
    pane.show_error = saved.show_error;
    pane.show_warn = saved.show_warn;
    pane.show_info = saved.show_info;
    pane.show_debug = saved.show_debug;
    pane.follow = saved.follow;
    pane.wrap = saved.wrap;
    pane.show_ts = saved.show_ts;
    pane.previous = saved.previous;
    if pane.previous {
        pane.follow = false;
    }
    pane
}

fn saved_from_pane(pane: &LogPane) -> SavedPane {
    SavedPane {
        namespace: pane.namespace.clone(),
        pod: pane.pod.clone(),
        container: pane.container.clone(),
        filter: pane.filter.clone(),
        search_regex: pane.search_regex,
        search_case: pane.search_case,
        search_only: pane.search_only,
        show_error: pane.show_error,
        show_warn: pane.show_warn,
        show_info: pane.show_info,
        show_debug: pane.show_debug,
        follow: pane.follow,
        wrap: pane.wrap,
        show_ts: pane.show_ts,
        previous: pane.previous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(chunks: &[&str]) -> (Vec<String>, String) {
        let mut partial = String::new();
        let mut after_cr = false;
        let mut lines = Vec::new();
        for chunk in chunks {
            lines.extend(split_output(&mut partial, &mut after_cr, chunk));
        }
        (lines, partial)
    }

    #[test]
    fn crlf_ends_a_line_and_keeps_its_text() {
        let (lines, rest) = feed(&["HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\nok\n"]);
        assert_eq!(
            lines,
            vec!["HTTP/1.1 200 OK", "Content-Type: text/plain", "", "ok"]
        );
        assert!(rest.is_empty());
    }

    #[test]
    fn crlf_split_between_chunks_is_one_line_end() {
        let (lines, rest) = feed(&["HTTP/1.1 200 OK\r", "\nok\n"]);
        assert_eq!(lines, vec!["HTTP/1.1 200 OK", "ok"]);
        assert!(rest.is_empty());
    }

    #[test]
    fn a_lone_carriage_return_restarts_the_line() {
        let (lines, rest) = feed(&["10%\r50%\r100%\ndone"]);
        assert_eq!(lines, vec!["100%"]);
        assert_eq!(rest, "done");
    }
}
