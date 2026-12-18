use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::AppState;
use crate::model::format_age;

use super::theme::Theme;
use super::widgets::{draw_table, empty_state, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let indices = app.filtered_services();
    if indices.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else if app.filter.is_empty() {
            "No services in this namespace"
        } else {
            "No services match the filter"
        };
        empty_state(frame, area, theme, "services", message);
        return;
    }
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let svc = app.services.get(*index)?;
            let type_style = match svc.type_.as_str() {
                "LoadBalancer" => Style::default()
                    .fg(theme.peach)
                    .add_modifier(Modifier::BOLD),
                "NodePort" => Style::default().fg(theme.cyan),
                "ExternalName" => Style::default().fg(theme.mauve),
                _ => Style::default().fg(theme.teal),
            };
            let row = Row::new(vec![
                Cell::from(Span::styled(
                    svc.namespace.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    svc.name.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(svc.type_.clone(), type_style)),
                Cell::from(svc.cluster_ip.clone()),
                Cell::from(Span::styled(
                    svc.external.clone(),
                    Style::default().fg(theme.peach),
                )),
                Cell::from(Span::styled(
                    svc.ports.clone(),
                    Style::default().fg(theme.cyan),
                )),
                Cell::from(Span::styled(
                    svc.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
            ]);
            Some(if row_index != app.service_cursor && row_index % 2 == 1 {
                row.style(Style::default().bg(theme.elevated))
            } else {
                row
            })
        })
        .collect();
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                " services ",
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
            "NAMESPACE",
            "NAME",
            "TYPE",
            "CLUSTER-IP",
            "EXTERNAL",
            "PORTS",
            "AGE",
        ],
        rows,
        &[
            Constraint::Length(16),
            Constraint::Min(16),
            Constraint::Length(14),
            Constraint::Length(16),
            Constraint::Min(12),
            Constraint::Min(16),
            Constraint::Length(5),
        ],
        Some(app.service_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
}
