use std::collections::VecDeque;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::AppState;
use crate::k8s::units::{budget_label, fmt_cpu, fmt_mib, usage_percent};
use crate::model::{LiveMetric, PodRow, format_age};

use super::theme::{Theme, ready_style, status_style};
use super::widgets::{draw_table, empty_state, meter, metrics_strip, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let indices = app.filtered_pods();
    if indices.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else if app.filter.is_empty() {
            "No pods in this namespace"
        } else {
            "No pods match the filter"
        };
        empty_state(frame, area, theme, "pods", message);
        return;
    }
    let chunks = Layout::vertical([Constraint::Min(6), Constraint::Length(6)]).split(area);
    let show_ns = app.namespace == "*";
    let selected = indices
        .get(app.pod_cursor)
        .and_then(|index| app.pods.get(*index));
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let pod = app.pods.get(*index)?;
            Some(pod_row(app, theme, pod, row_index, app.pod_cursor, show_ns))
        })
        .collect();
    let selected_count = app.selected.len();
    let right = if selected_count > 0 {
        format!(" {selected_count} selected ")
    } else {
        format!(" {} ", indices.len())
    };
    let (headers, widths): (Vec<&str>, Vec<Constraint>) = if show_ns {
        (
            vec![
                "",
                "NAMESPACE",
                "NAME",
                "STATUS",
                "READY",
                "RST",
                "CPU",
                "MEM",
                "AGE",
                "NODE",
            ],
            vec![
                Constraint::Length(2),
                Constraint::Length(16),
                Constraint::Min(16),
                Constraint::Length(20),
                Constraint::Length(7),
                Constraint::Length(4),
                Constraint::Length(18),
                Constraint::Length(18),
                Constraint::Length(5),
                Constraint::Min(10),
            ],
        )
    } else {
        (
            vec![
                "", "NAME", "STATUS", "READY", "RST", "CPU", "MEM", "AGE", "NODE",
            ],
            vec![
                Constraint::Length(2),
                Constraint::Min(18),
                Constraint::Length(20),
                Constraint::Length(7),
                Constraint::Length(4),
                Constraint::Length(18),
                Constraint::Length(18),
                Constraint::Length(5),
                Constraint::Min(12),
            ],
        )
    };
    draw_table(
        frame,
        chunks[0],
        panel_with_right(
            Line::from(Span::styled(
                " pods ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(right, Style::default().fg(theme.peach))),
            theme,
            true,
        ),
        &headers,
        rows,
        &widths,
        Some(app.pod_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
    render_selected_metrics(frame, chunks[1], app, theme, selected);
}

fn pod_row<'a>(
    app: &AppState,
    theme: &Theme,
    pod: &'a PodRow,
    row_index: usize,
    cursor: usize,
    show_ns: bool,
) -> Row<'a> {
    let metric = app.pod_metrics.get(&pod.key());
    let mark = if app.selected.contains(&pod.key()) {
        Cell::from(Span::styled(
            "✓",
            Style::default().fg(theme.teal).add_modifier(Modifier::BOLD),
        ))
    } else {
        Cell::from(" ")
    };
    let mut cells = vec![mark];
    if show_ns {
        cells.push(Cell::from(Span::styled(
            pod.namespace.clone(),
            Style::default().fg(theme.muted),
        )));
    }
    cells.push(Cell::from(Span::styled(
        pod.name.clone(),
        Style::default().fg(theme.text),
    )));
    cells.push(Cell::from(status_line(pod)));
    cells.push(Cell::from(Span::styled(
        pod.ready.clone(),
        ready_style(&pod.ready),
    )));
    cells.push(Cell::from(restart_span(pod)));
    cells.push(Cell::from(usage_line(
        theme,
        metric,
        true,
        pod.cpu_req_m,
        pod.cpu_lim_m,
        app.metrics_ok,
    )));
    cells.push(Cell::from(usage_line(
        theme,
        metric,
        false,
        pod.mem_req_mib,
        pod.mem_lim_mib,
        app.metrics_ok,
    )));
    cells.push(Cell::from(Span::styled(
        pod.created.map(format_age).unwrap_or_else(|| "-".into()),
        Style::default().fg(theme.faint),
    )));
    cells.push(Cell::from(Span::styled(
        pod.node.clone(),
        Style::default().fg(theme.muted),
    )));
    let row = Row::new(cells);
    if row_index != cursor && row_index % 2 == 1 {
        row.style(Style::default().bg(theme.elevated))
    } else {
        row
    }
}

fn status_line(pod: &PodRow) -> Line<'static> {
    let mut spans = vec![Span::styled(
        format!("● {}", pod.status),
        status_style(&pod.status),
    )];
    if let Some(reason) = &pod.last_terminated
        && pod.restarts > 0
    {
        let label = match pod.last_exit {
            Some(code) => format!(" {reason}:{code}"),
            None => format!(" {reason}"),
        };
        spans.push(Span::styled(
            label,
            Style::default()
                .fg(ratatui::style::Color::Red)
                .add_modifier(Modifier::BOLD),
        ));
    }
    Line::from(spans)
}

fn restart_span(pod: &PodRow) -> Span<'static> {
    let style = if pod.last_terminated.as_deref() == Some("OOMKilled") {
        Style::default()
            .fg(ratatui::style::Color::Red)
            .add_modifier(Modifier::BOLD)
    } else if pod.restarts > 0 {
        Style::default().fg(ratatui::style::Color::Yellow)
    } else {
        Style::default().fg(ratatui::style::Color::DarkGray)
    };
    Span::styled(pod.restarts.to_string(), style)
}

fn usage_line(
    theme: &Theme,
    metric: Option<&LiveMetric>,
    cpu: bool,
    request: Option<u64>,
    limit: Option<u64>,
    ok: bool,
) -> Line<'static> {
    if !ok {
        return Line::from(Span::styled("n/a", Style::default().fg(theme.faint)));
    }
    let Some(metric) = metric else {
        return Line::from(Span::styled("…", Style::default().fg(theme.faint)));
    };
    let (used, fmt): (u64, fn(u64) -> String) = if cpu {
        (metric.cpu_m, fmt_cpu)
    } else {
        (metric.mem_mib, fmt_mib)
    };
    let pct = usage_percent(used, limit, request);
    let label = budget_label(used, limit, request, fmt);
    let mut spans = vec![Span::styled(
        format!("{label} "),
        Style::default().fg(theme.text),
    )];
    spans.extend(meter(pct, 4, theme).spans);
    Line::from(spans)
}

fn render_selected_metrics(
    frame: &mut Frame,
    area: Rect,
    app: &AppState,
    theme: &Theme,
    pod: Option<&PodRow>,
) {
    let Some(pod) = pod else {
        return;
    };
    let metric = app.pod_metrics.get(&pod.key());
    let cpu_hist = metric.map(|item| hist(&item.cpu_hist)).unwrap_or_default();
    let mem_hist = metric.map(|item| hist(&item.mem_hist)).unwrap_or_default();
    let cpu_pct = metric.and_then(|item| usage_percent(item.cpu_m, pod.cpu_lim_m, pod.cpu_req_m));
    let mem_pct =
        metric.and_then(|item| usage_percent(item.mem_mib, pod.mem_lim_mib, pod.mem_req_mib));
    let cpu_label = match metric {
        Some(item) => budget_label(item.cpu_m, pod.cpu_lim_m, pod.cpu_req_m, fmt_cpu),
        None => "…".to_string(),
    };
    let mem_label = match metric {
        Some(item) => budget_label(item.mem_mib, pod.mem_lim_mib, pod.mem_req_mib, fmt_mib),
        None => "…".to_string(),
    };
    metrics_strip(
        frame,
        area,
        theme,
        &pod.name,
        app.metrics_ok,
        &cpu_label,
        &mem_label,
        &cpu_hist,
        &mem_hist,
        cpu_pct,
        mem_pct,
    );
}

fn hist(samples: &VecDeque<u64>) -> Vec<u64> {
    samples.iter().copied().collect()
}
