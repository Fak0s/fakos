use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::AppState;

use super::logs::render_pane;
use super::theme::Theme;
use super::widgets::panel;

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    if app.compare.panes.is_empty() {
        let block = panel(
            Line::from(Span::styled(
                " log compare ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            theme,
            true,
        );
        let message = vec![
            Line::from(""),
            Line::from(Span::styled(
                "No panes yet",
                Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Space selects pods · L opens 2–4 of them side by side",
                Style::default().fg(theme.muted),
            )),
            Line::from(Span::styled(
                "+ adds a pane · / searches every open pane",
                Style::default().fg(theme.faint),
            )),
        ];
        frame.render_widget(
            Paragraph::new(message)
                .block(block)
                .alignment(ratatui::layout::Alignment::Center),
            area,
        );
        return;
    }
    let areas = pane_areas(area, app.compare.panes.len(), app.compare.grid);
    for (index, pane) in app.compare.panes.iter().enumerate() {
        let Some(rect) = areas.get(index).copied() else {
            continue;
        };
        render_pane(frame, rect, theme, pane, index == app.compare.active, true);
    }
}

fn pane_areas(area: Rect, count: usize, grid: bool) -> Vec<Rect> {
    match count {
        0 => Vec::new(),
        1 => vec![area],
        2 => split_h(
            area,
            &[Constraint::Percentage(50), Constraint::Percentage(50)],
        ),
        3 if !grid => split_h(
            area,
            &[
                Constraint::Percentage(33),
                Constraint::Percentage(33),
                Constraint::Percentage(34),
            ],
        ),
        3 => {
            let rows = split_v(
                area,
                &[Constraint::Percentage(50), Constraint::Percentage(50)],
            );
            let mut top = split_h(
                rows[0],
                &[Constraint::Percentage(50), Constraint::Percentage(50)],
            );
            top.push(rows[1]);
            top
        }
        _ if !grid => split_h(
            area,
            &[
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ],
        ),
        _ => {
            let rows = split_v(
                area,
                &[Constraint::Percentage(50), Constraint::Percentage(50)],
            );
            let mut panes = split_h(
                rows[0],
                &[Constraint::Percentage(50), Constraint::Percentage(50)],
            );
            panes.extend(split_h(
                rows[1],
                &[Constraint::Percentage(50), Constraint::Percentage(50)],
            ));
            panes
        }
    }
}

fn split_h(area: Rect, constraints: &[Constraint]) -> Vec<Rect> {
    Layout::horizontal(constraints).split(area).to_vec()
}

fn split_v(area: Rect, constraints: &[Constraint]) -> Vec<Rect> {
    Layout::vertical(constraints).split(area).to_vec()
}
