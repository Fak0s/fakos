use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, Paragraph, Row, Scrollbar, ScrollbarOrientation,
    ScrollbarState, Sparkline, Table, TableState, Wrap,
};

use super::theme::{Theme, metric_color};

pub fn fill_bg(frame: &mut Frame, area: Rect, theme: &Theme) {
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.bg).fg(theme.text)),
        area,
    );
}

pub fn panel<'a>(title: impl Into<Line<'a>>, theme: &Theme, focused: bool) -> Block<'a> {
    let border = if focused { theme.focus } else { theme.border };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(theme.surface).fg(theme.text))
        .title_top(title)
}

pub fn panel_with_right<'a>(
    title: impl Into<Line<'a>>,
    right: impl Into<Line<'a>>,
    theme: &Theme,
    focused: bool,
) -> Block<'a> {
    panel(title, theme, focused).title_top(Into::<Line>::into(right).right_aligned())
}

#[allow(clippy::too_many_arguments)]
pub fn draw_table(
    frame: &mut Frame,
    area: Rect,
    block: Block<'_>,
    header: &[&str],
    rows: Vec<Row<'_>>,
    widths: &[Constraint],
    selected: Option<usize>,
    theme: &Theme,
) {
    let header_row = Row::new(
        header
            .iter()
            .map(|label| {
                ratatui::widgets::Cell::from(Span::styled(
                    (*label).to_string(),
                    Style::default()
                        .fg(theme.faint)
                        .add_modifier(Modifier::BOLD),
                ))
            })
            .collect::<Vec<_>>(),
    );
    let selected = selected.filter(|_| !rows.is_empty());
    let table = Table::new(rows, widths.to_vec())
        .header(header_row)
        .block(block)
        .row_highlight_style(
            Style::default()
                .bg(theme.selection)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌")
        .column_spacing(1);
    let mut state = TableState::default();
    state.select(selected);
    frame.render_stateful_widget(table, area, &mut state);
    if let Some(cursor) = selected {
        let mut scroll = ScrollbarState::new(
            state
                .selected()
                .map(|_| cursor)
                .unwrap_or(0)
                .saturating_add(1),
        )
        .position(cursor);
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("│"))
                .thumb_symbol("█")
                .style(Style::default().fg(theme.dim_border)),
            area,
            &mut scroll,
        );
    }
}

pub fn empty_state(frame: &mut Frame, area: Rect, theme: &Theme, title: &str, message: &str) {
    let block = panel(
        Line::from(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(theme.mauve)
                .add_modifier(Modifier::BOLD),
        )),
        theme,
        true,
    );
    let body = Paragraph::new(Line::from(Span::styled(
        message.to_string(),
        Style::default().fg(theme.muted),
    )))
    .alignment(Alignment::Center)
    .block(block);
    frame.render_widget(body, area);
}

pub fn meter(pct: Option<u64>, width: usize, theme: &Theme) -> Line<'static> {
    let Some(pct) = pct else {
        return Line::from(Span::styled("n/a", Style::default().fg(theme.track)));
    };
    let color = metric_color(pct);
    let shown = pct.min(100) as usize;
    let filled = shown * width / 100;
    Line::from(vec![
        Span::styled("█".repeat(filled), Style::default().fg(color)),
        Span::styled(
            "░".repeat(width.saturating_sub(filled)),
            Style::default().fg(theme.track),
        ),
        Span::styled(format!(" {pct:>3}%"), Style::default().fg(color)),
    ])
}

#[allow(clippy::too_many_arguments)]
pub fn metrics_strip(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    available: bool,
    cpu_label: &str,
    mem_label: &str,
    cpu: &[u64],
    mem: &[u64],
    cpu_pct: Option<u64>,
    mem_pct: Option<u64>,
) {
    let block = panel(
        Line::from(vec![
            Span::styled(
                " metrics ",
                Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
            ),
            Span::styled(title.to_string(), Style::default().fg(theme.muted)),
        ]),
        theme,
        false,
    );
    if !available {
        frame.render_widget(
            Paragraph::new("N/A (no metrics-server)")
                .style(Style::default().fg(theme.faint))
                .alignment(Alignment::Center)
                .block(block),
            area,
        );
        return;
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 4 || inner.width < 8 {
        return;
    }
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(inner);
    render_metric_row(
        frame, rows[0], rows[1], theme, "CPU", cpu_label, cpu, cpu_pct,
    );
    render_metric_row(
        frame, rows[2], rows[3], theme, "MEM", mem_label, mem, mem_pct,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_metric_row(
    frame: &mut Frame,
    label_area: Rect,
    spark_area: Rect,
    theme: &Theme,
    name: &str,
    value: &str,
    samples: &[u64],
    pct: Option<u64>,
) {
    let color = pct.map(metric_color).unwrap_or(theme.cyan);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!(" {name} "),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(value.to_string(), Style::default().fg(theme.text)),
        ])),
        label_area,
    );
    let data = if samples.is_empty() {
        vec![0]
    } else {
        samples.to_vec()
    };
    let max = data.iter().copied().max().unwrap_or(1).max(1);
    frame.render_widget(
        Sparkline::default()
            .data(&data)
            .max(max)
            .style(Style::default().fg(color)),
        spark_area,
    );
}

pub fn centered(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(area);
    let horizontal = Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vertical[1]);
    horizontal[1]
}

pub fn popup<'a>(title: &'a str, theme: &Theme) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.focus))
        .style(Style::default().bg(theme.overlay).fg(theme.text))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(theme.mauve)
                .add_modifier(Modifier::BOLD),
        ))
}

pub fn clear_popup(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
}

pub fn highlighted(text: &str, indices: &[u32], normal: Style, hit: Style) -> Line<'static> {
    if indices.is_empty() {
        return Line::from(Span::styled(text.to_string(), normal));
    }
    let mut marked = vec![false; text.chars().count()];
    for index in indices {
        if let Some(slot) = marked.get_mut(*index as usize) {
            *slot = true;
        }
    }
    let mut spans = Vec::new();
    let mut buf = String::new();
    let mut hot = false;
    for (index, ch) in text.chars().enumerate() {
        let is_hot = marked.get(index).copied().unwrap_or(false);
        if buf.is_empty() {
            hot = is_hot;
            buf.push(ch);
        } else if is_hot == hot {
            buf.push(ch);
        } else {
            spans.push(Span::styled(
                std::mem::take(&mut buf),
                if hot { hit } else { normal },
            ));
            hot = is_hot;
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        spans.push(Span::styled(buf, if hot { hit } else { normal }));
    }
    Line::from(spans)
}

pub fn footer(frame: &mut Frame, area: Rect, theme: &Theme, hints: &[(&str, &str)]) {
    let mut spans = vec![Span::styled(" ", Style::default().bg(theme.header_bg))];
    for (index, (key, label)) in hints.iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("  ", Style::default().bg(theme.header_bg)));
        }
        spans.push(Span::styled(
            (*key).to_string(),
            Style::default()
                .fg(theme.accent)
                .bg(theme.header_bg)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(theme.muted).bg(theme.header_bg),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(theme.header_bg)),
        area,
    );
}

pub fn toast(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    kind: crate::model::ToastKind,
    text: &str,
) {
    use crate::model::ToastKind;
    let (border, label) = match kind {
        ToastKind::Info => (theme.cyan, " info "),
        ToastKind::Success => (ratatui::style::Color::Green, " ok "),
        ToastKind::Error => (ratatui::style::Color::Red, " error "),
    };
    let width = text.chars().count().clamp(18, 64) as u16 + 4;
    let height = 3;
    let rect = Rect {
        x: area.x + area.width.saturating_sub(width + 1),
        y: area.y + area.height.saturating_sub(height + 1),
        width: width.min(area.width),
        height,
    };
    clear_popup(frame, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(theme.overlay).fg(theme.text))
        .title(Span::styled(
            label.to_string(),
            Style::default().fg(border).add_modifier(Modifier::BOLD),
        ));
    frame.render_widget(
        Paragraph::new(text.to_string())
            .wrap(Wrap { trim: true })
            .block(block),
        rect,
    );
}

pub fn matrix_rain(frame: &mut Frame, area: Rect, tick: u64) {
    if area.width == 0 || area.height < 4 {
        return;
    }
    let buf = frame.buffer_mut();
    let stride = area.width as usize;
    let mut open = vec![false; stride * area.height as usize];
    let index = |x: u16, y: u16| y as usize * stride + x as usize;
    for y in 0..area.height {
        for x in 0..area.width {
            let Some(cell) = buf.cell(Position::new(area.x + x, area.y + y)) else {
                continue;
            };
            open[index(x, y)] = cell.symbol() == " " && cell.bg == Color::Black;
        }
    }
    let mut drops = Vec::new();
    for y in 2..area.height.saturating_sub(1) {
        for x in 0..area.width {
            if !open[index(x, y)] {
                continue;
            }
            if !clear_of_text(&open, &index, x, y, area.width) {
                continue;
            }
            drops.push((x, y));
        }
    }
    for (x, y) in drops {
        let Some(cell) = buf.cell_mut(Position::new(area.x + x, area.y + y)) else {
            continue;
        };
        let Some((glyph, color, bright)) = rain_glyph(x, y, area.height, tick) else {
            continue;
        };
        cell.set_symbol(glyph);
        let mut style = Style::default().fg(color).bg(Color::Black);
        if bright {
            style = style.add_modifier(Modifier::BOLD);
        }
        cell.set_style(style);
    }
}

const RAIN_GLYPHS: &[&str] = &[
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "A", "B", "C", "D", "E", "F", "Z", "ｱ", "ｲ",
    "ｳ", "ｴ", "ｵ", "ｶ", "ｷ", "ｸ", "ｹ", "ｺ", "ｻ", "ｼ", "ｽ", "ｾ", "ｿ", "ﾀ", "ﾁ", "ﾂ", "ﾃ", "ﾄ", "ﾅ",
    "ﾆ", "ﾇ", "ﾈ", "ﾉ", "ﾊ", "ﾋ", "ﾌ", "ﾍ", "ﾎ", "ﾏ", "ﾐ", "ﾑ", "ﾒ", "ﾓ", "ﾔ", "ﾕ", "ﾖ", "ﾗ", "ﾘ",
    "ﾙ", "ﾚ", "ﾛ", "ﾜ", "ﾝ", ":", "+", "*",
];

fn rain_glyph(x: u16, y: u16, height: u16, tick: u64) -> Option<(&'static str, Color, bool)> {
    let seed = column_seed(x);
    let speed = 2 + (seed % 3);
    let fall = tick / speed;
    let span = height as u64 + 16;
    let head = fall.wrapping_add(seed) % span;
    let head_b = (head + span / 2) % span;
    let trail = (height as u64 * 2 / 3).max(10);
    let age = streak_age(y as u64, head, trail).or_else(|| streak_age(y as u64, head_b, trail))?;
    let glyph_index =
        seed.wrapping_add(y as u64).wrapping_add(tick / 4) as usize % RAIN_GLYPHS.len();
    let color = match age {
        0 => Color::Rgb(245, 255, 245),
        1 => Color::Rgb(210, 255, 220),
        2..=4 => Color::Rgb(150, 255, 170),
        5..=10 => Color::Rgb(90, 230, 120),
        _ => Color::Rgb(50, 180, 80),
    };
    Some((RAIN_GLYPHS[glyph_index], color, age == 0))
}

fn clear_of_text(
    open: &[bool],
    index: &impl Fn(u16, u16) -> usize,
    x: u16,
    y: u16,
    width: u16,
) -> bool {
    let start = x.saturating_sub(2);
    let end = x.saturating_add(3).min(width);
    (start..end).all(|nx| open[index(nx, y)])
}

fn streak_age(y: u64, head: u64, trail: u64) -> Option<u64> {
    if head >= y && head - y <= trail {
        Some(head - y)
    } else {
        None
    }
}

fn column_seed(x: u16) -> u64 {
    let mut n = (x as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B1_85EB_CA87);
    n ^= n >> 30;
    n.wrapping_mul(0xBF58_476D_1CE4_E5B9)
}
