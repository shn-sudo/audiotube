use ratatui::layout::{Alignment, Constraint, Layout, Rect, Size};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::Image;

use crate::app::{App, DetailTarget, Focus, Playback};

pub fn draw(frame: &mut Frame, app: &mut App) {
    app.request_thumbnail();

    let area = frame.area();
    let [search_area, main_area, footer_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(5),
        Constraint::Length(2),
    ])
    .areas(area);

    draw_search(frame, app, search_area);

    let detail_width = if area.width >= 72 {
        (area.width / 2).clamp(34, 44)
    } else if area.width >= 50 {
        26
    } else {
        0
    };

    let (list_area, detail_area) = if detail_width > 0 {
        let [list, detail] = Layout::horizontal([
            Constraint::Min(24),
            Constraint::Length(detail_width),
        ])
        .areas(main_area);
        (list, Some(detail))
    } else {
        (main_area, None)
    };

    draw_list(frame, app, list_area);

    if let Some(detail_area) = detail_area {
        draw_details(frame, app, detail_area);
    }

    draw_footer(frame, app, footer_area);
}

fn draw_search(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Search;
    let border_style = if focused {
        Style::new().fg(Color::Red)
    } else {
        Style::new().fg(Color::DarkGray)
    };

    let title = Line::from(vec![
        Span::styled(
            " AudioTube ",
            Style::new()
                .fg(Color::Black)
                .bg(Color::Red)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" audio-only YouTube ", Style::new().fg(Color::DarkGray)),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(title);

    let inner_width = area.width.saturating_sub(5) as usize;
    let query = tail(&app.query, inner_width);

    let mut spans = vec![Span::styled(
        " > ",
        Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
    )];

    if app.query.is_empty() {
        let hint = if focused {
            "type a search and press enter"
        } else {
            "press / to search"
        };
        spans.push(Span::styled(hint, Style::new().fg(Color::DarkGray)));
    } else {
        spans.push(Span::styled(query, Style::new().fg(Color::White)));
    }

    if focused {
        spans.push(Span::styled("▌", Style::new().fg(Color::Red)));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).block(block),
        area,
    );
}

fn draw_list(frame: &mut Frame, app: &mut App, area: Rect) {
    let focused = app.focus == Focus::List;
    let border_style = if focused {
        Style::new().fg(Color::Red)
    } else {
        Style::new().fg(Color::DarkGray)
    };

    let title = if app.searching {
        format!(" {} searching YouTube… ", app.spinner())
    } else if app.results.is_empty() {
        " Results ".to_string()
    } else {
        format!(" Results ({}) ", app.results.len())
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(Line::from(Span::styled(
            title,
            Style::new().fg(Color::Gray),
        )));

    let inner = block.inner(area);

    let items: Vec<ListItem> = app
        .results
        .iter()
        .enumerate()
        .map(|(index, video)| {
            let is_playing = app
                .now_playing
                .as_ref()
                .is_some_and(|now| now.id == video.id);

            let marker = if is_playing {
                match app.playback {
                    Playback::Paused => "‖",
                    Playback::Loading => "…",
                    _ => "▶",
                }
            } else if index == app.selected {
                "›"
            } else {
                " "
            };

            let title_style = if is_playing {
                Style::new()
                    .fg(Color::Red)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::White)
            };

            let title_line = Line::from(vec![
                Span::styled(
                    format!(" {marker} "),
                    Style::new().fg(if is_playing { Color::Red } else { Color::Gray }),
                ),
                Span::styled(video.title.clone(), title_style),
            ]);

            let mut meta = vec![
                Span::raw("   "),
                Span::styled(video.channel.clone(), Style::new().fg(Color::DarkGray)),
                Span::styled(
                    format!("  ·  {}", format_duration(video.duration, video.live)),
                    Style::new().fg(if video.live {
                        Color::Red
                    } else {
                        Color::DarkGray
                    }),
                ),
            ];

            if is_playing {
                let state = match app.playback {
                    Playback::Paused => "paused",
                    Playback::Loading => "loading",
                    Playback::Stopped => "stopped",
                    Playback::Playing => "playing",
                };
                meta.push(Span::styled(
                    format!("  ·  {state}"),
                    Style::new().fg(Color::Red),
                ));
            }

            ListItem::new(vec![title_line, Line::from(meta)])
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::new()
                .bg(Color::DarkGray)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        );

    frame.render_stateful_widget(list, area, &mut app.list_state);

    if app.results.is_empty() && inner.height >= 2 {
        let lines = if app.searching {
            vec![Line::from(Span::styled(
                format!("{} searching YouTube…", app.spinner()),
                Style::new().fg(Color::Yellow),
            ))]
        } else {
            vec![
                Line::from(Span::styled(
                    "Search YouTube, audio only",
                    Style::new()
                        .fg(Color::Gray)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "Type a query above and press Enter",
                    Style::new().fg(Color::DarkGray),
                )),
            ]
        };

        let height = (lines.len() as u16).min(inner.height);
        let y = inner.y + inner.height.saturating_sub(height) / 2;
        let rect = Rect::new(inner.x, y, inner.width, height);
        frame.render_widget(
            Paragraph::new(lines).alignment(Alignment::Center),
            rect,
        );
    }
}

fn draw_details(frame: &mut Frame, app: &mut App, area: Rect) {
    let target = app.detail_target();

    let title = if target.as_ref().is_some_and(|target| target.playing) {
        " Now Playing "
    } else {
        " Details "
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(Color::DarkGray))
        .title(Line::from(Span::styled(title, Style::new().fg(Color::Gray))));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let Some(target) = target else {
        frame.render_widget(
            Paragraph::new("Nothing selected")
                .alignment(Alignment::Center)
                .style(Style::new().fg(Color::DarkGray)),
            Rect::new(inner.x, inner.y + inner.height / 2, inner.width, 1),
        );
        return;
    };

    draw_thumbnail(frame, app, &target, inner);
    draw_detail_text(frame, app, &target, inner);
}

fn draw_thumbnail(frame: &mut Frame, app: &mut App, target: &DetailTarget, inner: Rect) {
    let font = app.picker.font_size();
    let max_thumbnail_rows = inner.height.saturating_sub(5).max(3);
    let desired_rows = (inner.width as f32 * (font.width as f32 / font.height as f32) * 9.0 / 16.0)
        .round() as u16;
    let thumbnail_rows = desired_rows
        .clamp(1, max_thumbnail_rows)
        .min(inner.height);

    let [thumbnail_area, _info_area] = Layout::vertical([
        Constraint::Length(thumbnail_rows),
        Constraint::Min(0),
    ])
    .areas(inner);

    if thumbnail_area.height == 0 {
        return;
    }

    let has_image = app.thumb_images.contains_key(&target.id);
    let pending = app.thumb_pending.contains(&target.id);
    let failed = app.thumb_failed.contains(&target.id);

    if has_image {
        let protocol = app.thumbnail_protocol(
            &target.id,
            Size::new(thumbnail_area.width, thumbnail_area.height),
        );

        if let Some(protocol) = protocol {
            let size = protocol.size();
            let width = size.width.min(thumbnail_area.width);
            let height = size.height.min(thumbnail_area.height);
            let x = thumbnail_area.x + thumbnail_area.width.saturating_sub(width) / 2;
            let rect = Rect::new(x, thumbnail_area.y, width, height);
            frame.render_widget(Image::new(protocol), rect);
            return;
        }
    }

    let message = if pending {
        format!("{} loading thumbnail…", app.spinner())
    } else if failed {
        "thumbnail unavailable".to_string()
    } else {
        "no thumbnail".to_string()
    };

    frame.render_widget(
        Paragraph::new(message)
            .alignment(Alignment::Center)
            .style(Style::new().fg(Color::DarkGray)),
        Rect::new(
            thumbnail_area.x,
            thumbnail_area.y + thumbnail_area.height / 2,
            thumbnail_area.width,
            1,
        ),
    );
}

fn draw_detail_text(frame: &mut Frame, app: &App, target: &DetailTarget, inner: Rect) {
    let font = app.picker.font_size();
    let max_thumbnail_rows = inner.height.saturating_sub(5).max(3);
    let desired_rows = (inner.width as f32 * (font.width as f32 / font.height as f32) * 9.0 / 16.0)
        .round() as u16;
    let thumbnail_rows = desired_rows
        .clamp(1, max_thumbnail_rows)
        .min(inner.height);

    let [_thumbnail_area, info_area] = Layout::vertical([
        Constraint::Length(thumbnail_rows),
        Constraint::Min(0),
    ])
    .areas(inner);

    if info_area.height == 0 {
        return;
    }

    let mut lines = vec![Line::from(Span::styled(
        target.title.clone(),
        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
    ))];

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        target.channel.clone(),
        Style::new().fg(Color::Gray),
    )));

    let mut meta = vec![Span::styled(
        format_duration(target.duration, target.live),
        Style::new().fg(Color::DarkGray),
    )];

    if target.playing {
        let state = match app.playback {
            Playback::Loading => "loading",
            Playback::Paused => "paused",
            Playback::Stopped => "stopped",
            Playback::Playing => "playing",
        };
        meta.push(Span::styled(
            format!("  ·  {state}"),
            Style::new().fg(Color::Red),
        ));
    }

    lines.push(Line::from(meta));

    frame.render_widget(
        Paragraph::new(Text::from(lines)).wrap(Wrap { trim: true }),
        info_area,
    );
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let [status_area, help_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);

    if let Some(now) = &app.now_playing {
        let ratio = if app.duration > 0.0 {
            (app.position / app.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let (icon, color, state) = match app.playback {
            Playback::Loading => (app.spinner(), Color::Yellow, "loading"),
            Playback::Playing => ("▶", Color::Red, "playing"),
            Playback::Paused => ("‖", Color::Yellow, "paused"),
            Playback::Stopped => ("■", Color::DarkGray, "stopped"),
        };

        let title_budget = (status_area.width as usize).saturating_sub(34);
        let mut label = format!(
            " {icon} {}   {} / {}   ·  {state} ",
            tail(&now.title, title_budget),
            format_time(app.position),
            format_time(app.duration),
        );
        if app.volume != 100 {
            label.push_str(&format!(" ·  vol {}% ", app.volume));
        }

        let gauge = Gauge::default()
            .gauge_style(Style::new().fg(color).bg(Color::DarkGray))
            .ratio(ratio)
            .label(Span::styled(label, Style::new().fg(Color::White)));

        frame.render_widget(gauge, status_area);
    } else if let Some(status) = &app.status {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(" {status}"),
                Style::new().fg(Color::Red),
            ))),
            status_area,
        );
    } else {
        let summary = if app.results.is_empty() {
            " ready".to_string()
        } else {
            format!(" {} results  ·  enter to play", app.results.len())
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                summary,
                Style::new().fg(Color::DarkGray),
            ))),
            status_area,
        );
    }

    let help = match app.focus {
        Focus::Search => {
            " enter search  ·  esc back  ·  ctrl+u clear  ·  ctrl+c quit"
        }
        Focus::List => {
            " ↑↓ move  ·  enter play  ·  space pause  ·  n/p skip  ·  ←/→ seek  ·  +/- volume  ·  / search  ·  q quit"
        }
    };

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            help,
            Style::new().fg(Color::DarkGray),
        ))),
        help_area,
    );
}

fn format_time(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    if total >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            total / 3600,
            (total % 3600) / 60,
            total % 60
        )
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

fn format_duration(seconds: Option<u64>, live: bool) -> String {
    if live {
        return "LIVE".to_string();
    }
    match seconds {
        Some(seconds) => format_time(seconds as f64),
        None => "--:--".to_string(),
    }
}

/// Keep the end of a long string visible, which is what matters while typing.
fn tail(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }

    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }

    let mut out = String::from("…");
    out.extend(text.chars().skip(count - max_chars));
    out
}
