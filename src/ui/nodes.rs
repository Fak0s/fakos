use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::AppState;
use crate::k8s::units::{budget_label, fmt_cpu, fmt_mib, usage_percent};
use crate::model::format_age;

use super::theme::{Theme, status_style};
use super::widgets::{draw_table, empty_state, meter, metrics_strip, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let indices = app.filtered_nodes();
    if indices.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else {
            "No nodes reported"
        };
        empty_state(frame, area, theme, "nodes", message);
        return;
    }
    let chunks = Layout::vertical([Constraint::Min(6), Constraint::Length(6)]).split(area);
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let node = app.nodes.get(*index)?;
            let pods = app.pods.iter().filter(|pod| pod.node == node.name).count();
            let metric = app.node_metrics.get(&node.name);
            let cpu = match (app.metrics_ok, metric) {
                (true, Some(metric)) => {
                    let pct = usage_percent(metric.cpu_m, node.cpu_alloc_m, None);
                    let mut spans = vec![Span::styled(
                        format!(
                            "{} ",
                            budget_label(metric.cpu_m, node.cpu_alloc_m, None, fmt_cpu)
                        ),
                        Style::default().fg(theme.text),
                    )];
                    spans.extend(meter(pct, 4, theme).spans);
                    Line::from(spans)
                }
                _ => Line::from(Span::styled("n/a", Style::default().fg(theme.faint))),
            };
            let mem = match (app.metrics_ok, metric) {
                (true, Some(metric)) => {
                    let pct = usage_percent(metric.mem_mib, node.mem_alloc_mib, None);
                    let mut spans = vec![Span::styled(
                        format!(
                            "{} ",
                            budget_label(metric.mem_mib, node.mem_alloc_mib, None, fmt_mib)
                        ),
                        Style::default().fg(theme.text),
                    )];
                    spans.extend(meter(pct, 4, theme).spans);
                    Line::from(spans)
                }
                _ => Line::from(Span::styled("n/a", Style::default().fg(theme.faint))),
            };
            let row = Row::new(vec![
                Cell::from(Span::styled(
                    node.name.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(
                    format!("● {}", node.status),
                    status_style(&node.status),
                )),
                Cell::from(Span::styled(
                    node.roles.clone(),
                    Style::default().fg(theme.mauve),
                )),
                Cell::from(Span::styled(
                    node.version.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    if node.internal_ip.is_empty() {
                        "-".to_string()
                    } else {
                        node.internal_ip.clone()
                    },
                    Style::default().fg(theme.cyan),
                )),
                Cell::from(cpu),
                Cell::from(mem),
                Cell::from(pods.to_string()),
                Cell::from(Span::styled(
                    node.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
            ]);
            Some(if row_index != app.node_cursor && row_index % 2 == 1 {
                row.style(Style::default().bg(theme.elevated))
            } else {
                row
            })
        })
        .collect();
    draw_table(
        frame,
        chunks[0],
        panel_with_right(
            Line::from(Span::styled(
                " nodes ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {} ", indices.len()),
                Style::default().fg(theme.faint),
            )),
            theme,
            true,
        ),
        &[
            "NAME",
            "STATUS",
            "ROLES",
            "VERSION",
            "INTERNAL-IP",
            "CPU",
            "MEM",
            "PODS",
            "AGE",
        ],
        rows,
        &[
            Constraint::Min(16),
            Constraint::Length(28),
            Constraint::Length(16),
            Constraint::Length(14),
            Constraint::Length(16),
            Constraint::Length(18),
            Constraint::Length(18),
            Constraint::Length(5),
            Constraint::Length(5),
        ],
        Some(app.node_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
    let cluster = app.cluster_usage();
    metrics_strip(
        frame,
        chunks[1],
        theme,
        "cluster",
        app.metrics_ok,
        &budget_label(cluster.cpu_m, cluster.cpu_alloc, None, fmt_cpu),
        &budget_label(cluster.mem_mib, cluster.mem_alloc, None, fmt_mib),
        &cluster.cpu_hist,
        &cluster.mem_hist,
        usage_percent(cluster.cpu_m, cluster.cpu_alloc, None),
        usage_percent(cluster.mem_mib, cluster.mem_alloc, None),
    );
}
