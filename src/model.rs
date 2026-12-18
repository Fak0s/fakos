use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use regex::Regex;

pub const MAX_LOG_LINES: usize = 10_000;
pub const SPARK_SAMPLES: usize = 30;

pub const DEBUG_IMAGES: [&str; 4] = [
    "nicolaka/netshoot:latest",
    "busybox:1.36",
    "curlimages/curl:8.11.1",
    "alpine:3.20",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Pods,
    Workloads,
    Nodes,
    Services,
    Events,
    LogCompare,
    Storage,
    Certs,
    Resources,
}

impl View {
    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Pods,
            1 => Self::Workloads,
            2 => Self::Nodes,
            3 => Self::Services,
            4 => Self::Events,
            5 => Self::LogCompare,
            6 => Self::Storage,
            7 => Self::Certs,
            _ => Self::Resources,
        }
    }

    pub fn count() -> usize {
        9
    }

    pub fn last_index() -> usize {
        Self::count() - 1
    }

    pub fn index(self) -> usize {
        match self {
            Self::Pods => 0,
            Self::Workloads => 1,
            Self::Nodes => 2,
            Self::Services => 3,
            Self::Events => 4,
            Self::LogCompare => 5,
            Self::Storage => 6,
            Self::Certs => 7,
            Self::Resources => 8,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Pods => "pods",
            Self::Workloads => "workloads",
            Self::Nodes => "nodes",
            Self::Services => "services",
            Self::Events => "events",
            Self::LogCompare => "compare",
            Self::Storage => "storage",
            Self::Certs => "certs",
            Self::Resources => "resources",
        }
    }

    pub fn from_id(name: &str) -> Self {
        match name {
            "workloads" => Self::Workloads,
            "nodes" => Self::Nodes,
            "services" => Self::Services,
            "events" => Self::Events,
            "compare" | "logs" => Self::LogCompare,
            "storage" | "volumes" => Self::Storage,
            "certs" | "certificates" => Self::Certs,
            "resources" | "api" | "crd" | "crds" => Self::Resources,
            _ => Self::Pods,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pods => "1 Pods",
            Self::Workloads => "2 Workloads",
            Self::Nodes => "3 Nodes",
            Self::Services => "4 Services",
            Self::Events => "5 Events",
            Self::LogCompare => "6 Log Compare",
            Self::Storage => "7 Storage",
            Self::Certs => "8 Certs",
            Self::Resources => "9 Resources",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Unknown,
}

impl LogLevel {
    pub fn detect(text: &str) -> Self {
        let upper = text.to_ascii_uppercase();
        if upper.contains("FATAL")
            || upper.contains("PANIC")
            || upper.contains("ERROR")
            || upper.contains("ERR ")
        {
            Self::Error
        } else if upper.contains("WARN") {
            Self::Warn
        } else if upper.contains("DEBUG") || upper.contains("TRACE") {
            Self::Debug
        } else if upper.contains("INFO") {
            Self::Info
        } else {
            Self::Unknown
        }
    }
}

#[derive(Clone, Debug)]
pub struct LogLine {
    pub ts: Option<DateTime<Utc>>,
    pub text: String,
    pub level: LogLevel,
}

pub fn parse_log_line(raw: &str) -> LogLine {
    let raw = raw.trim_end_matches(['\r', '\n']);
    if let Some((stamp, rest)) = raw.split_once(' ')
        && let Ok(parsed) = DateTime::parse_from_rfc3339(stamp)
    {
        let text = rest.to_string();
        return LogLine {
            level: LogLevel::detect(&text),
            text,
            ts: Some(parsed.with_timezone(&Utc)),
        };
    }
    LogLine {
        level: LogLevel::detect(raw),
        text: raw.to_string(),
        ts: None,
    }
}

pub fn format_age(created: DateTime<Utc>) -> String {
    let secs = (Utc::now() - created).num_seconds().max(0);
    format_secs(secs)
}

pub fn format_secs(secs: i64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3_600 {
        format!("{}m", secs / 60)
    } else if secs < 86_400 {
        format!("{}h", secs / 3_600)
    } else {
        format!("{}d", secs / 86_400)
    }
}

#[derive(Clone, Debug)]
pub struct PodRow {
    pub namespace: String,
    pub name: String,
    pub status: String,
    pub ready: String,
    pub restarts: i32,
    pub last_terminated: Option<String>,
    pub last_exit: Option<i32>,
    pub node: String,
    pub created: Option<DateTime<Utc>>,
    pub containers: Vec<String>,
    pub log_containers: Vec<String>,
    pub crash_container: Option<String>,
    pub cpu_req_m: Option<u64>,
    pub cpu_lim_m: Option<u64>,
    pub mem_req_mib: Option<u64>,
    pub mem_lim_mib: Option<u64>,
    pub ports: Vec<u16>,
}

impl PodRow {
    pub fn key(&self) -> String {
        format!("{}/{}", self.namespace, self.name)
    }

    pub fn containers_for_logs(&self) -> &[String] {
        if self.log_containers.is_empty() {
            &self.containers
        } else {
            &self.log_containers
        }
    }

    pub fn default_log_container(&self) -> String {
        self.crash_container
            .clone()
            .filter(|name| self.containers_for_logs().iter().any(|item| item == name))
            .or_else(|| self.containers_for_logs().first().cloned())
            .unwrap_or_default()
    }

    pub fn prefers_previous_logs(&self) -> bool {
        prefers_previous_logs(&self.status, self.restarts)
    }
}

pub fn prefers_previous_logs(status: &str, restarts: i32) -> bool {
    if restarts <= 0 {
        return false;
    }
    let status = status.strip_prefix("Init:").unwrap_or(status);
    status == "CrashLoopBackOff"
        || status == "Error"
        || status == "OOMKilled"
        || status.starts_with("ExitCode:")
}

#[derive(Clone, Debug)]
pub struct ConditionLine {
    pub type_: String,
    pub status: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct ContainerDetail {
    pub name: String,
    pub image: String,
    pub ready: bool,
    pub restarts: i32,
    pub state: String,
    pub last_state: String,
    pub init: bool,
    pub ports: Vec<String>,
    pub env: Vec<(String, String)>,
    pub mounts: Vec<String>,
    pub cpu_req: Option<u64>,
    pub cpu_lim: Option<u64>,
    pub mem_req: Option<u64>,
    pub mem_lim: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct PodDetail {
    pub namespace: String,
    pub name: String,
    pub status: String,
    pub phase: String,
    pub node: String,
    pub pod_ip: String,
    pub host_ip: String,
    pub qos: String,
    pub service_account: String,
    pub created: Option<DateTime<Utc>>,
    pub labels: Vec<(String, String)>,
    pub annotations: Vec<(String, String)>,
    pub conditions: Vec<ConditionLine>,
    pub containers: Vec<ContainerDetail>,
    pub volumes: Vec<String>,
    pub restarts: i32,
    pub last_terminated: Option<String>,
    pub last_exit_code: Option<i32>,
}

impl PodDetail {
    pub fn key(&self) -> String {
        format!("{}/{}", self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct PodSnapshot {
    pub rows: Vec<PodRow>,
    pub details: Vec<PodDetail>,
}

#[derive(Clone, Debug)]
pub struct WorkloadRow {
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub ready: String,
    pub updated: String,
    pub available: String,
    pub created: Option<DateTime<Utc>>,
    pub images: String,
}

impl WorkloadRow {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.kind, self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct NodeRow {
    pub name: String,
    pub status: String,
    pub roles: String,
    pub version: String,
    pub internal_ip: String,
    pub cpu_alloc_m: Option<u64>,
    pub mem_alloc_mib: Option<u64>,
    pub created: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug)]
pub struct ServiceRow {
    pub namespace: String,
    pub name: String,
    pub type_: String,
    pub cluster_ip: String,
    pub external: String,
    pub ports: String,
    pub created: Option<DateTime<Utc>>,
}

impl ServiceRow {
    pub fn key(&self) -> String {
        format!("{}/{}", self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct EventRow {
    pub namespace: String,
    pub name: String,
    pub type_: String,
    pub reason: String,
    pub object: String,
    pub involved_kind: String,
    pub involved_name: String,
    pub message: String,
    pub count: i32,
    pub created: Option<DateTime<Utc>>,
}

impl EventRow {
    pub fn key(&self) -> String {
        format!("{}/{}", self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct VolumeRow {
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub status: String,
    pub capacity: String,
    pub access: String,
    pub class_name: String,
    pub detail: String,
    pub created: Option<DateTime<Utc>>,
}

impl VolumeRow {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.kind, self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct CertRow {
    pub kind: String,
    pub namespace: String,
    pub name: String,
    pub status: String,
    pub issuer: String,
    pub secret: String,
    pub expires: String,
    pub names: String,
    pub created: Option<DateTime<Utc>>,
}

impl CertRow {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.kind, self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct ApiKind {
    pub group: String,
    pub version: String,
    pub kind: String,
    pub plural: String,
    pub namespaced: bool,
    pub crd: bool,
}

impl ApiKind {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.group, self.version, self.kind)
    }

    pub fn group_label(&self) -> String {
        let group = if self.group.is_empty() {
            "core"
        } else {
            self.group.as_str()
        };
        format!("{group}/{}", self.version)
    }

    pub fn scope_label(&self) -> &'static str {
        if self.namespaced {
            "namespace"
        } else {
            "cluster"
        }
    }
}

#[derive(Clone, Debug)]
pub struct ApiObject {
    pub namespace: String,
    pub name: String,
    pub status: String,
    pub created: Option<DateTime<Utc>>,
}

impl ApiObject {
    pub fn key(&self) -> String {
        format!("{}/{}", self.namespace, self.name)
    }
}

#[derive(Clone, Debug)]
pub struct ApiWatch {
    pub group: String,
    pub version: String,
    pub kind: String,
    pub plural: String,
    pub namespaced: bool,
    pub namespace: String,
}

impl ApiWatch {
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.group, self.version, self.kind)
    }
}

#[derive(Clone, Debug)]
pub struct MetricSample {
    pub namespace: String,
    pub name: String,
    pub cpu_m: u64,
    pub mem_mib: u64,
}

#[derive(Clone, Debug)]
pub struct MetricsUpdate {
    pub available: bool,
    pub pods: Vec<MetricSample>,
    pub nodes: Vec<MetricSample>,
}

impl MetricsUpdate {
    pub fn unavailable() -> Self {
        Self {
            available: false,
            pods: Vec::new(),
            nodes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LiveMetric {
    pub cpu_m: u64,
    pub mem_mib: u64,
    pub cpu_hist: VecDeque<u64>,
    pub mem_hist: VecDeque<u64>,
}

impl LiveMetric {
    pub fn new(cpu_m: u64, mem_mib: u64) -> Self {
        let mut metric = Self {
            cpu_m: 0,
            mem_mib: 0,
            cpu_hist: VecDeque::with_capacity(SPARK_SAMPLES),
            mem_hist: VecDeque::with_capacity(SPARK_SAMPLES),
        };
        metric.push(cpu_m, mem_mib);
        metric
    }

    pub fn push(&mut self, cpu_m: u64, mem_mib: u64) {
        self.cpu_m = cpu_m;
        self.mem_mib = mem_mib;
        push_cap(&mut self.cpu_hist, cpu_m);
        push_cap(&mut self.mem_hist, mem_mib);
    }
}

fn push_cap(buf: &mut VecDeque<u64>, value: u64) {
    buf.push_back(value);
    while buf.len() > SPARK_SAMPLES {
        buf.pop_front();
    }
}

#[derive(Clone, Debug)]
enum LogNeedle {
    Empty,
    Invalid,
    Regex(Regex),
    Terms(Vec<LogTerm>),
}

#[derive(Clone, Debug)]
enum LogTerm {
    Phrase(String),

    Any(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchSpot {
    pub n: usize,
    pub total: usize,
}

#[derive(Clone, Debug)]
pub struct LogPane {
    pub id: u64,
    pub namespace: String,
    pub pod: String,
    pub container: String,
    pub containers: Vec<String>,
    pub lines: VecDeque<LogLine>,
    pub filter: String,
    pub search_regex: bool,
    pub search_case: bool,
    pub search_only: bool,
    pub search_error: String,
    search_cursor: Option<usize>,
    needle: LogNeedle,
    pub show_error: bool,
    pub show_warn: bool,
    pub show_info: bool,
    pub show_debug: bool,
    pub follow: bool,
    pub wrap: bool,
    pub show_ts: bool,
    pub previous: bool,
    pub scroll_top: usize,
    pub closed: bool,
}

impl LogPane {
    pub fn new(
        id: u64,
        namespace: String,
        pod: String,
        container: String,
        containers: Vec<String>,
    ) -> Self {
        Self {
            id,
            namespace,
            pod,
            container,
            containers,
            lines: VecDeque::new(),
            filter: String::new(),
            search_regex: false,
            search_case: false,
            search_only: false,
            search_error: String::new(),
            search_cursor: None,
            needle: LogNeedle::Empty,
            show_error: true,
            show_warn: true,
            show_info: true,
            show_debug: true,
            follow: true,
            wrap: false,
            show_ts: true,
            previous: false,
            scroll_top: 0,
            closed: false,
        }
    }

    pub fn title(&self) -> String {
        format!("{}/{} · {}", self.namespace, self.pod, self.container)
    }

    pub fn request(&self) -> LogRequest {
        LogRequest {
            pane_id: self.id,
            namespace: self.namespace.clone(),
            pod: self.pod.clone(),
            container: self.container.clone(),
            previous: self.previous,
        }
    }

    pub fn push(&mut self, line: LogLine) {
        self.lines.push_back(line);
        self.closed = false;
        let mut popped = 0;
        while self.lines.len() > MAX_LOG_LINES {
            self.lines.pop_front();
            popped += 1;
        }
        if popped > 0 && !self.follow {
            self.scroll_top = self.scroll_top.saturating_sub(popped);
        }
    }

    pub fn set_search(&mut self, raw: String, regex: bool, case_sensitive: bool, only: bool) {
        self.search_regex = regex;
        self.search_case = case_sensitive;
        self.search_only = only;
        self.search_cursor = None;
        let trimmed = raw.trim().to_string();
        self.filter = trimmed.clone();
        if trimmed.is_empty() {
            self.needle = LogNeedle::Empty;
            self.search_error.clear();
            return;
        }
        if regex {
            let pattern = if case_sensitive {
                trimmed
            } else {
                format!("(?i){trimmed}")
            };
            match Regex::new(&pattern) {
                Ok(re) => {
                    self.needle = LogNeedle::Regex(re);
                    self.search_error.clear();
                }
                Err(err) => {
                    self.needle = LogNeedle::Invalid;
                    self.search_error = err.to_string().chars().take(60).collect();
                }
            }
            return;
        }
        match parse_log_terms(&trimmed, case_sensitive) {
            Ok(terms) if terms.is_empty() => {
                self.needle = LogNeedle::Empty;
                self.search_error.clear();
            }
            Ok(terms) => {
                self.needle = LogNeedle::Terms(terms);
                self.search_error.clear();
            }
            Err(err) => {
                self.needle = LogNeedle::Invalid;
                self.search_error = err;
            }
        }
    }

    pub fn search_active(&self) -> bool {
        !self.filter.is_empty()
    }

    pub fn search_label(&self) -> String {
        if self.filter.is_empty() {
            return String::new();
        }
        if !self.search_error.is_empty() {
            return format!(" · /{} · {}", self.filter, self.search_error);
        }
        let total = self.match_indices().len();
        let at = match self.search_cursor {
            Some(index) if total > 0 => format!("{}/{}", index + 1, total),
            _ => total.to_string(),
        };
        let mut flags = String::new();
        if self.search_regex {
            flags.push_str(" re");
        }
        if self.search_case {
            flags.push_str(" case");
        }
        if self.search_only {
            flags.push_str(" only");
        }
        format!(" · /{}{flags} · {at}", self.filter)
    }

    pub fn search_ranges(&self, text: &str) -> Vec<(usize, usize)> {
        match &self.needle {
            LogNeedle::Regex(re) => re
                .find_iter(text)
                .map(|found| (found.start(), found.end()))
                .collect(),
            LogNeedle::Terms(terms) => {
                let mut ranges = Vec::new();
                for term in terms {
                    match term {
                        LogTerm::Phrase(phrase) => {
                            ranges.extend(find_spans(text, phrase, self.search_case))
                        }
                        LogTerm::Any(alts) => {
                            for alt in alts {
                                ranges.extend(find_spans(text, alt, self.search_case));
                            }
                        }
                    }
                }
                merge_spans(ranges)
            }
            LogNeedle::Empty | LogNeedle::Invalid => Vec::new(),
        }
    }

    pub fn focus_search(&mut self, viewport: usize) -> Option<SearchSpot> {
        self.search_cursor = None;
        let hits = self.match_indices();
        if hits.is_empty() {
            return None;
        }
        let index = self.hit_from_view(&hits, viewport);
        self.reveal_hit(index, &hits, viewport);
        Some(SearchSpot {
            n: index + 1,
            total: hits.len(),
        })
    }

    pub fn jump_search(&mut self, forward: bool, viewport: usize) -> Option<SearchSpot> {
        let hits = self.match_indices();
        if hits.is_empty() {
            self.search_cursor = None;
            return None;
        }
        let index = match self.search_cursor.filter(|cursor| *cursor < hits.len()) {
            Some(cursor) if forward => (cursor + 1) % hits.len(),
            Some(cursor) => (cursor + hits.len() - 1) % hits.len(),
            None => self.hit_from_view(&hits, viewport),
        };
        self.reveal_hit(index, &hits, viewport);
        Some(SearchSpot {
            n: index + 1,
            total: hits.len(),
        })
    }

    pub fn current_hit_ts(&self) -> Option<DateTime<Utc>> {
        let hits = self.match_indices();
        let index = self.search_cursor.filter(|cursor| *cursor < hits.len())?;
        let line = hits.get(index)?;
        self.lines.get(*line).and_then(|line| line.ts)
    }

    pub fn current_hit_line(&self) -> Option<usize> {
        let hits = self.match_indices();
        let index = self.search_cursor.filter(|cursor| *cursor < hits.len())?;
        hits.get(index).copied()
    }

    pub fn search_spot(&self) -> Option<SearchSpot> {
        if self.filter.is_empty() || !self.search_error.is_empty() {
            return None;
        }
        let total = self.match_indices().len();
        if total == 0 {
            return None;
        }
        let n = self
            .search_cursor
            .filter(|cursor| *cursor < total)
            .map(|cursor| cursor + 1)
            .unwrap_or(0);
        Some(SearchSpot { n, total })
    }

    fn hit_from_view(&self, hits: &[usize], viewport: usize) -> usize {
        let visible = self.filtered_indices();
        if visible.is_empty() {
            return 0;
        }
        let top = if self.follow {
            visible.len().saturating_sub(viewport.max(1))
        } else {
            self.scroll_top.min(visible.len() - 1)
        };
        let top_line = visible.get(top).copied().unwrap_or(0);
        hits.iter().position(|line| *line >= top_line).unwrap_or(0)
    }

    fn reveal_hit(&mut self, index: usize, hits: &[usize], viewport: usize) {
        self.search_cursor = Some(index);
        self.follow = false;
        let Some(line) = hits.get(index).copied() else {
            return;
        };
        let visible = self.filtered_indices();
        let Some(pos) = visible.iter().position(|item| *item == line) else {
            return;
        };
        let viewport = viewport.max(1);
        let max_top = visible.len().saturating_sub(viewport);
        self.scroll_top = pos.saturating_sub(2).min(max_top);
    }

    fn needle_matches(&self, text: &str) -> bool {
        match &self.needle {
            LogNeedle::Empty => true,
            LogNeedle::Invalid => false,
            LogNeedle::Regex(re) => re.is_match(text),
            LogNeedle::Terms(terms) => {
                let folded;
                let hay = if self.search_case {
                    text
                } else {
                    folded = text.to_ascii_lowercase();
                    folded.as_str()
                };
                terms.iter().all(|term| match term {
                    LogTerm::Phrase(phrase) => hay.contains(phrase),
                    LogTerm::Any(alts) => alts.iter().any(|alt| hay.contains(alt)),
                })
            }
        }
    }

    fn match_indices(&self) -> Vec<usize> {
        if self.filter.is_empty() || !self.search_error.is_empty() {
            return Vec::new();
        }
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| self.level_enabled(line.level) && self.needle_matches(&line.text))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn level_enabled(&self, level: LogLevel) -> bool {
        match level {
            LogLevel::Error => self.show_error,
            LogLevel::Warn => self.show_warn,
            LogLevel::Info => self.show_info,
            LogLevel::Debug => self.show_debug,
            LogLevel::Unknown => true,
        }
    }

    pub fn toggle_level(&mut self, level: LogLevel) {
        match level {
            LogLevel::Error => self.show_error = !self.show_error,
            LogLevel::Warn => self.show_warn = !self.show_warn,
            LogLevel::Info => self.show_info = !self.show_info,
            LogLevel::Debug => self.show_debug = !self.show_debug,
            LogLevel::Unknown => {}
        }
    }

    pub fn line_visible(&self, line: &LogLine) -> bool {
        if !self.level_enabled(line.level) {
            return false;
        }
        if self.search_only && self.search_active() {
            self.needle_matches(&line.text)
        } else {
            true
        }
    }

    pub fn filtered_indices(&self) -> Vec<usize> {
        self.lines
            .iter()
            .enumerate()
            .filter(|(_, line)| self.line_visible(line))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn align_to(&mut self, ts: DateTime<Utc>) {
        let vis = self.filtered_indices();
        let pos = vis.iter().position(|&idx| {
            self.lines
                .get(idx)
                .and_then(|line| line.ts)
                .map(|stamp| stamp >= ts)
                .unwrap_or(false)
        });
        self.follow = false;
        self.scroll_top = pos.unwrap_or_else(|| vis.len().saturating_sub(1));
    }

    pub fn scroll_by(&mut self, delta: isize, viewport: usize) {
        let len = self.filtered_indices().len();
        let viewport = viewport.max(1);
        let max_top = len.saturating_sub(viewport);
        if delta < 0 && self.follow {
            self.follow = false;
            self.scroll_top = max_top;
        }
        let current = if self.follow {
            max_top
        } else {
            self.scroll_top.min(max_top)
        };
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            current.saturating_add(delta as usize).min(max_top)
        };
        self.scroll_top = next;
        self.follow = next >= max_top;
    }

    pub fn jump(&mut self, top: bool, viewport: usize) {
        if top {
            self.follow = false;
            self.scroll_top = 0;
        } else {
            let len = self.filtered_indices().len();
            self.scroll_top = len.saturating_sub(viewport.max(1));
            self.follow = true;
        }
    }

    pub fn cycle_container(&mut self, step: isize) -> bool {
        if self.containers.len() < 2 {
            return false;
        }
        let current = self
            .containers
            .iter()
            .position(|name| name == &self.container)
            .unwrap_or(0);
        let len = self.containers.len() as isize;
        let next = (current as isize + step).rem_euclid(len) as usize;
        let Some(name) = self.containers.get(next) else {
            return false;
        };
        self.container = name.clone();
        self.lines.clear();
        self.scroll_top = 0;
        self.follow = !self.previous;
        self.closed = false;
        true
    }
}

#[derive(Clone, Debug)]
pub struct LogCompareState {
    pub panes: Vec<LogPane>,
    pub active: usize,
    pub sync: bool,
    pub grid: bool,
    pub highlight: String,
    pub next_id: u64,
}

impl Default for LogCompareState {
    fn default() -> Self {
        Self {
            panes: Vec::new(),
            active: 0,
            sync: false,
            grid: true,
            highlight: String::new(),
            next_id: 1,
        }
    }
}

impl LogCompareState {
    pub fn active_pane(&self) -> Option<&LogPane> {
        self.panes.get(self.active)
    }

    pub fn active_pane_mut(&mut self) -> Option<&mut LogPane> {
        self.panes.get_mut(self.active)
    }

    pub fn holds_pod(&self, key: &str) -> bool {
        self.panes
            .iter()
            .any(|pane| format!("{}/{}", pane.namespace, pane.pod) == key)
    }

    pub fn focus_delta(&mut self, delta: isize) {
        if self.panes.is_empty() {
            self.active = 0;
            return;
        }
        let len = self.panes.len() as isize;
        let next = (self.active as isize + delta).rem_euclid(len) as usize;
        self.active = next;
    }
}

#[derive(Clone, Debug)]
pub struct Forward {
    pub id: u64,
    pub namespace: String,
    pub pod: String,
    pub local_port: u16,
    pub remote_port: u16,
}

#[derive(Clone, Debug)]
pub struct LogRequest {
    pub pane_id: u64,
    pub namespace: String,
    pub pod: String,
    pub container: String,
    pub previous: bool,
}

#[derive(Clone, Debug)]
pub struct ForwardRequest {
    pub namespace: String,
    pub pod: String,
    pub local_port: u16,
    pub remote_port: u16,
}

#[derive(Clone, Debug)]
pub struct DebugRequest {
    pub namespace: String,
    pub pod: String,
    pub target: String,
    pub image: String,
}

#[derive(Clone, Debug)]
pub struct ExecRequest {
    pub namespace: String,
    pub pod: String,
    pub container: String,

    pub command: String,

    pub run_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YamlKind {
    Pod,
    Deployment,
    StatefulSet,
    DaemonSet,
    Service,
    Node,
    PersistentVolumeClaim,
    PersistentVolume,
    StorageClass,
    VolumeAttachment,
    CsiDriver,
    Certificate,
    CertificateRequest,
    Issuer,
    ClusterIssuer,
    CertificateSigningRequest,
    TlsSecret,
    Order,
    Challenge,
    Dynamic,
}

impl YamlKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pod => "Pod",
            Self::Deployment => "Deployment",
            Self::StatefulSet => "StatefulSet",
            Self::DaemonSet => "DaemonSet",
            Self::Service => "Service",
            Self::Node => "Node",
            Self::PersistentVolumeClaim => "PersistentVolumeClaim",
            Self::PersistentVolume => "PersistentVolume",
            Self::StorageClass => "StorageClass",
            Self::VolumeAttachment => "VolumeAttachment",
            Self::CsiDriver => "CSIDriver",
            Self::Certificate => "Certificate",
            Self::CertificateRequest => "CertificateRequest",
            Self::Issuer => "Issuer",
            Self::ClusterIssuer => "ClusterIssuer",
            Self::CertificateSigningRequest => "CertificateSigningRequest",
            Self::TlsSecret => "Secret",
            Self::Order => "Order",
            Self::Challenge => "Challenge",
            Self::Dynamic => "Object",
        }
    }
}

#[derive(Clone, Debug)]
pub struct YamlRequest {
    pub kind: YamlKind,
    pub namespace: String,
    pub name: String,
    pub group: String,
    pub version: String,
    pub plural: String,
    pub resource: String,
}

impl YamlRequest {
    pub fn basic(kind: YamlKind, namespace: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind,
            namespace: namespace.into(),
            name: name.into(),
            group: String::new(),
            version: String::new(),
            plural: String::new(),
            resource: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Command {
    SwitchContext(String),
    SwitchNamespace(String),
    SyncCompare(Vec<LogRequest>),
    StartSingle(LogRequest),
    StopSingle,
    RestartPane(LogRequest),
    StopPane(u64),
    StartForward(ForwardRequest),
    StopForward(u64),
    LaunchDebug(DebugRequest),
    Exec(ExecRequest),
    Kubectl(KubectlRequest),
    CancelKubectl,
    Yaml(YamlRequest),
    WatchApi(ApiWatch),
}

#[derive(Clone, Debug)]
pub struct KubectlRequest {
    pub program: KubectlProgram,
    pub run_id: u64,
}

#[derive(Clone, Debug)]
pub enum KubectlProgram {
    Args(Vec<String>),
    Shell(String),
}

#[derive(Clone, Debug)]
pub struct SessionInfo {
    pub context: String,
    pub contexts: Vec<String>,
    pub namespace: String,
    pub namespaces: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum K8sMsg {
    Session(SessionInfo),
    Namespaces(Vec<String>),
    Pods(PodSnapshot),
    Workloads {
        kind: String,
        rows: Vec<WorkloadRow>,
    },
    Nodes(Vec<NodeRow>),
    Services(Vec<ServiceRow>),
    Events(Vec<EventRow>),
    Volumes {
        kind: String,
        rows: Vec<VolumeRow>,
    },
    Certs {
        kind: String,
        rows: Vec<CertRow>,
    },
    ApiCatalog(Vec<ApiKind>),
    ApiObjects {
        key: String,
        rows: Vec<ApiObject>,
    },
    Metrics(MetricsUpdate),
    LogLine {
        pane_id: u64,
        line: LogLine,
    },
    LogEnded {
        pane_id: u64,
    },
    ForwardStarted(Forward),
    ForwardStopped(u64),
    Notice(String),
    Error(String),
    CommandChunk {
        id: u64,
        text: String,
    },
    CommandFinished(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

fn parse_log_terms(raw: &str, case_sensitive: bool) -> Result<Vec<LogTerm>, String> {
    let mut terms = Vec::new();
    let mut buf = String::new();
    let mut quoted = false;
    for ch in raw.chars() {
        if ch == '"' {
            if quoted {
                push_term(&mut terms, &buf, true, case_sensitive);
                buf.clear();
                quoted = false;
            } else if buf.is_empty() {
                quoted = true;
            } else {
                buf.push(ch);
            }
            continue;
        }
        if !quoted && ch.is_whitespace() {
            if !buf.is_empty() {
                push_term(&mut terms, &buf, false, case_sensitive);
                buf.clear();
            }
            continue;
        }
        buf.push(ch);
    }
    if quoted {
        return Err("unclosed quote".into());
    }
    if !buf.is_empty() {
        push_term(&mut terms, &buf, false, case_sensitive);
    }
    Ok(terms)
}

fn push_term(terms: &mut Vec<LogTerm>, raw: &str, phrase: bool, case_sensitive: bool) {
    let text = fold_needle(raw, case_sensitive);
    if text.is_empty() {
        return;
    }
    if !phrase && text.contains('|') {
        let alts: Vec<String> = text
            .split('|')
            .filter(|part| !part.is_empty())
            .map(|part| part.to_string())
            .collect();
        if alts.len() == 1 {
            terms.push(LogTerm::Phrase(alts.into_iter().next().unwrap_or_default()));
        } else if !alts.is_empty() {
            terms.push(LogTerm::Any(alts));
        }
        return;
    }
    terms.push(LogTerm::Phrase(text));
}

fn fold_needle(raw: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        raw.to_string()
    } else {
        raw.to_ascii_lowercase()
    }
}

fn find_spans(text: &str, needle: &str, case_sensitive: bool) -> Vec<(usize, usize)> {
    if needle.is_empty() {
        return Vec::new();
    }
    let folded;
    let hay = if case_sensitive {
        text
    } else {
        folded = text.to_ascii_lowercase();
        folded.as_str()
    };
    let mut spans = Vec::new();
    let mut start = 0;
    while let Some(pos) = hay[start..].find(needle) {
        let abs = start + pos;
        let end = abs + needle.len();
        spans.push((abs, end));
        start = end.max(abs + 1);
        if start > hay.len() {
            break;
        }
    }
    spans
}

fn merge_spans(mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    if spans.is_empty() {
        return spans;
    }
    spans.sort_by_key(|span| span.0);
    let mut merged = Vec::new();
    let mut current = spans[0];
    for span in spans.into_iter().skip(1) {
        if span.0 <= current.1 {
            current.1 = current.1.max(span.1);
        } else {
            merged.push(current);
            current = span;
        }
    }
    merged.push(current);
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_timestamped_log_and_level() {
        let line = parse_log_line("2024-05-01T12:30:00.123456789Z ERROR boom");
        assert!(line.ts.is_some());
        assert_eq!(line.text, "ERROR boom");
        assert_eq!(line.level, LogLevel::Error);
        assert_eq!(parse_log_line("hello info").level, LogLevel::Info);
        assert_eq!(parse_log_line("no stamp").text, "no stamp");
    }

    #[test]
    fn age_buckets() {
        assert_eq!(format_secs(5), "5s");
        assert_eq!(format_secs(120), "2m");
        assert_eq!(format_secs(7_200), "2h");
        assert_eq!(format_secs(172_800), "2d");
    }

    #[test]
    fn sync_aligns_to_nearest_timestamp() {
        let mut pane = LogPane::new(
            1,
            "ns".into(),
            "pod".into(),
            "app".into(),
            vec!["app".into()],
        );
        pane.push(parse_log_line("2024-05-01T12:00:00Z one"));
        pane.push(parse_log_line("2024-05-01T12:00:05Z two"));
        pane.push(parse_log_line("2024-05-01T12:00:09Z three"));
        let anchor = DateTime::parse_from_rfc3339("2024-05-01T12:00:05Z")
            .map(|ts| ts.with_timezone(&Utc))
            .expect("anchor");
        pane.align_to(anchor);
        assert_eq!(pane.scroll_top, 1);
        assert!(!pane.follow);
    }

    #[test]
    fn compare_tells_similar_pod_names_apart() {
        let mut compare = LogCompareState::default();
        compare.panes.push(LogPane::new(
            1,
            "shop".into(),
            "web-10".into(),
            "app".into(),
            vec!["app".into()],
        ));
        assert!(compare.holds_pod("shop/web-10"));
        assert!(!compare.holds_pod("shop/web-1"));
        assert!(!compare.holds_pod("shop/web"));
    }

    #[test]
    fn log_search_is_literal_and_and_or() {
        let mut pane = LogPane::new(
            0,
            "ns".into(),
            "pod".into(),
            "app".into(),
            vec!["app".into()],
        );
        pane.push(parse_log_line("connection refused from api"));
        pane.push(parse_log_line("pod.ready is true"));
        pane.push(parse_log_line("payment timeout after retry"));
        pane.push(parse_log_line("fatal while paying"));
        pane.set_search("pod.ready".into(), false, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        pane.set_search("timeout payment".into(), false, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        pane.set_search("error|fatal".into(), false, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        pane.set_search("\"connection refused\"".into(), false, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        pane.set_search("pod.+ready".into(), true, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        pane.set_search("Timeout".into(), false, true, false);
        assert_eq!(pane.match_indices().len(), 0);
        pane.set_search("Timeout".into(), false, false, false);
        assert_eq!(pane.match_indices().len(), 1);
        assert_eq!(
            pane.search_ranges("payment Timeout after retry"),
            vec![(8, 15)]
        );
        pane.set_search("\"connection".into(), false, false, false);
        assert!(pane.match_indices().is_empty());
        assert!(!pane.search_error.is_empty());
    }

    #[test]
    fn previous_logs_open_after_a_crash_restart() {
        assert!(prefers_previous_logs("CrashLoopBackOff", 3));
        assert!(prefers_previous_logs("Init:CrashLoopBackOff", 1));
        assert!(prefers_previous_logs("OOMKilled", 2));
        assert!(!prefers_previous_logs("Running", 3));
        assert!(!prefers_previous_logs("CrashLoopBackOff", 0));
    }

    #[test]
    fn search_from_the_tail_starts_in_the_visible_window() {
        let mut pane = LogPane::new(
            0,
            "ns".into(),
            "pod".into(),
            "app".into(),
            vec!["app".into()],
        );
        pane.push(parse_log_line("early timeout"));
        for index in 0..8 {
            pane.push(parse_log_line(&format!("line {index}")));
        }
        pane.push(parse_log_line("late timeout"));
        pane.follow = true;
        pane.set_search("timeout".into(), false, false, false);
        let spot = pane.focus_search(3).expect("hit");
        assert_eq!(spot.n, 2);
        assert_eq!(pane.current_hit_line(), Some(9));
    }
}
