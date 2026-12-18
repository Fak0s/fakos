use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{AppState, Mode};
use crate::k8s::units::{fmt_cpu, fmt_mib, usage_percent};
use crate::model::View;

use super::theme::{Theme, is_bad, is_good, metric_color};

pub fn render(frame: &mut Frame, header: Rect, tabs: Rect, app: &AppState, theme: &Theme) {
    frame.render_widget(
        Paragraph::new(identity(app, theme)).style(theme.header()),
        header,
    );
    let split = Layout::horizontal([Constraint::Min(20), Constraint::Length(filter_width(app))])
        .split(tabs);
    frame.render_widget(
        Paragraph::new(tab_line(app, theme)).style(theme.header()),
        split[0],
    );
    frame.render_widget(
        Paragraph::new(filter_line(app, theme))
            .style(theme.header())
            .alignment(ratatui::layout::Alignment::Right),
        split[1],
    );
}

fn identity(app: &AppState, theme: &Theme) -> Line<'static> {
    let (running, failed, total) = pod_counts(app);
    let (ready_nodes, node_total) = node_counts(app);
    let node_style = if node_total > 0 && ready_nodes == node_total {
        Style::default()
            .fg(ratatui::style::Color::Green)
            .bg(theme.header_bg)
    } else if node_total == 0 {
        Style::default().fg(theme.faint).bg(theme.header_bg)
    } else {
        Style::default()
            .fg(ratatui::style::Color::Yellow)
            .bg(theme.header_bg)
    };
    let pod_style = if failed > 0 {
        Style::default()
            .fg(ratatui::style::Color::Red)
            .bg(theme.header_bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(ratatui::style::Color::Green)
            .bg(theme.header_bg)
    };
    let context = if app.context.is_empty() {
        "offline".to_string()
    } else {
        app.context.clone()
    };
    let context_bg = if app.connected {
        theme.accent
    } else {
        ratatui::style::Color::Red
    };
    let mut spans = vec![
        Span::styled(" ", Style::default().bg(theme.header_bg)),
        Span::styled(
            "Φ ",
            Style::default()
                .fg(theme.mauve)
                .bg(theme.header_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "FAKOS",
            Style::default()
                .fg(theme.accent)
                .bg(theme.header_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default().bg(theme.header_bg)),
        Span::styled(
            format!(" {context} "),
            Style::default()
                .fg(theme.accent_fg)
                .bg(context_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ", Style::default().bg(theme.header_bg)),
        Span::styled(
            format!(" {} ", app.namespace_label()),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.teal)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "   nodes ",
            Style::default().fg(theme.faint).bg(theme.header_bg),
        ),
        Span::styled(format!("{ready_nodes}/{node_total}"), node_style),
        Span::styled(
            "   pods ",
            Style::default().fg(theme.faint).bg(theme.header_bg),
        ),
        Span::styled(format!("{running}/{total}"), pod_style),
    ];
    if failed > 0 {
        spans.push(Span::styled(
            format!("  {failed} failed"),
            Style::default()
                .fg(ratatui::style::Color::Red)
                .bg(theme.header_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let forwards = app.forwards.len();
    let forward_style = if forwards > 0 {
        Style::default()
            .fg(theme.peach)
            .bg(theme.header_bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.faint).bg(theme.header_bg)
    };
    spans.push(Span::styled(format!("    ⇄ {forwards}"), forward_style));
    spans.extend(cluster_spans(app, theme));
    Line::from(spans)
}

fn cluster_spans(app: &AppState, theme: &Theme) -> Vec<Span<'static>> {
    if !app.metrics_ok {
        return vec![Span::styled(
            "   no metrics",
            Style::default().fg(theme.faint).bg(theme.header_bg),
        )];
    }
    let cluster = app.cluster_usage();
    if !cluster.ready {
        return vec![Span::styled(
            "   cpu …  mem …",
            Style::default().fg(theme.faint).bg(theme.header_bg),
        )];
    }
    let mut spans = vec![Span::styled("   ", Style::default().bg(theme.header_bg))];
    spans.extend(resource_spans(
        "cpu",
        cluster.cpu_m,
        cluster.cpu_alloc,
        fmt_cpu,
        theme,
    ));
    spans.push(Span::styled("  ", Style::default().bg(theme.header_bg)));
    spans.extend(resource_spans(
        "mem",
        cluster.mem_mib,
        cluster.mem_alloc,
        fmt_mib,
        theme,
    ));
    spans
}

fn resource_spans(
    name: &str,
    used: u64,
    capacity: Option<u64>,
    fmt: fn(u64) -> String,
    theme: &Theme,
) -> Vec<Span<'static>> {
    let pct = usage_percent(used, capacity, None);
    let color = pct.map(metric_color).unwrap_or(theme.cyan);
    let capacity = capacity
        .filter(|value| *value > 0)
        .map(fmt)
        .unwrap_or_else(|| "-".into());
    let percent = pct.map(|value| format!(" {value}%")).unwrap_or_default();
    vec![
        Span::styled(
            format!("{name} "),
            Style::default().fg(theme.faint).bg(theme.header_bg),
        ),
        Span::styled(
            format!("{} / {capacity}{percent}", fmt(used)),
            Style::default()
                .fg(color)
                .bg(theme.header_bg)
                .add_modifier(Modifier::BOLD),
        ),
    ]
}

fn tab_line(app: &AppState, theme: &Theme) -> Line<'static> {
    let mut spans = vec![Span::styled(" ", Style::default().bg(theme.header_bg))];
    for index in 0..View::count() {
        let view = View::from_index(index);
        let active = app.view == view && app.mode != Mode::Logs && app.mode != Mode::Describe;
        if active {
            spans.push(Span::styled(
                format!(" {} ", view.label()),
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                format!(" {} ", view.label()),
                Style::default().fg(theme.muted).bg(theme.header_bg),
            ));
        }
        spans.push(Span::styled(" ", Style::default().bg(theme.header_bg)));
    }
    Line::from(spans)
}

fn filter_line(app: &AppState, theme: &Theme) -> Line<'static> {
    if app.mode == Mode::Filter && app.log_searching() {
        return Line::from(Span::styled(
            format!(" / {} ", app.filter_draft),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.highlight_bg)
                .add_modifier(Modifier::BOLD),
        ));
    }
    let (text, active) =
        if app.mode == Mode::Filter && app.filter_target == crate::app::FilterTarget::List {
            (app.filter_draft.clone(), true)
        } else if !app.filter.is_empty() {
            (app.filter.clone(), false)
        } else {
            return Line::from(Span::styled(
                " / filter ",
                Style::default().fg(theme.faint).bg(theme.header_bg),
            ));
        };
    let style = if active {
        Style::default()
            .fg(theme.accent_fg)
            .bg(theme.cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.accent_fg).bg(theme.teal)
    };
    Line::from(Span::styled(format!(" / {text} "), style))
}

fn filter_width(app: &AppState) -> u16 {
    let text = if app.mode == Mode::Filter
        && (app.log_searching() || app.filter_target == crate::app::FilterTarget::List)
    {
        app.filter_draft.len()
    } else if !app.filter.is_empty() {
        app.filter.len()
    } else {
        6
    };
    (text as u16 + 6).clamp(12, 36)
}

fn pod_counts(app: &AppState) -> (usize, usize, usize) {
    let total = app.pods.len();
    let running = app.pods.iter().filter(|pod| is_good(&pod.status)).count();
    let failed = app.pods.iter().filter(|pod| is_bad(&pod.status)).count();
    (running, failed, total)
}

fn node_counts(app: &AppState) -> (usize, usize) {
    let total = app.nodes.len();
    let ready = app
        .nodes
        .iter()
        .filter(|node| node.status.starts_with("Ready"))
        .count();
    (ready, total)
}
