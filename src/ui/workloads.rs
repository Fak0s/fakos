use ratatui::Frame;
use ratatui::layout::Constraint;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::AppState;
use crate::model::format_age;

use super::theme::{Theme, ready_style};
use super::widgets::{draw_table, empty_state, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rows_src = app.workloads();
    if rows_src.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else if app.filter.is_empty() {
            "No workloads in this namespace"
        } else {
            "No workloads match the filter"
        };
        empty_state(frame, area, theme, "workloads", message);
        return;
    }
    let rows = rows_src
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let kind_style = match row.kind.as_str() {
                "StatefulSet" => Style::default().fg(theme.mauve),
                "DaemonSet" => Style::default().fg(theme.peach),
                _ => Style::default().fg(theme.cyan),
            };
            let built = Row::new(vec![
                Cell::from(Span::styled(row.kind.clone(), kind_style)),
                Cell::from(Span::styled(
                    row.namespace.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    row.name.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(row.ready.clone(), ready_style(&row.ready))),
                Cell::from(row.updated.clone()),
                Cell::from(row.available.clone()),
                Cell::from(Span::styled(
                    row.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
                Cell::from(Span::styled(
                    row.images.clone(),
                    Style::default().fg(theme.muted),
                )),
            ]);
            if index != app.workload_cursor && index % 2 == 1 {
                built.style(Style::default().bg(theme.elevated))
            } else {
                built
            }
        })
        .collect();
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                " workloads ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {} ", rows_src.len()),
                Style::default().fg(theme.faint),
            )),
            theme,
            true,
        ),
        &[
            "KIND",
            "NAMESPACE",
            "NAME",
            "READY",
            "UPDATED",
            "AVAIL",
            "AGE",
            "IMAGES",
        ],
        rows,
        &[
            Constraint::Length(12),
            Constraint::Length(16),
            Constraint::Min(16),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(6),
            Constraint::Length(5),
            Constraint::Min(16),
        ],
        Some(app.workload_cursor.min(rows_src.len().saturating_sub(1))),
        theme,
    );
}
