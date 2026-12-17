pub mod column_view;
pub mod grid_view;
pub mod list_view;

pub use column_view::{render_column_view, ColumnViewState};
pub use grid_view::render_grid_view;
pub use list_view::render_list_view;

use std::path::PathBuf;
use egui::{Color32, FontId, Sense, Stroke, Ui};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    Replace,
    Toggle,
    Range,
}

pub fn selection_mode_from_modifiers(modifiers: egui::Modifiers) -> SelectionMode {
    if modifiers.shift {
        SelectionMode::Range
    } else if modifiers.command || modifiers.ctrl {
        SelectionMode::Toggle
    } else {
        SelectionMode::Replace
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridNavDirection {
    Up,
    Down,
    Left,
    Right,
}

/// Computes the next flat item index when navigating a 2D grid with arrow keys.
/// `section_sizes` lists the item count per visual grid section (e.g. `[items.len()]` when
/// ungrouped, or one entry per date group when sorted by date).
pub fn compute_grid_arrow_target(
    current_idx: Option<usize>,
    section_sizes: &[usize],
    columns: usize,
    dir: GridNavDirection,
) -> Option<usize> {
    let total: usize = section_sizes.iter().sum();
    if total == 0 {
        return None;
    }

    let Some(curr) = current_idx.filter(|&i| i < total) else {
        return match dir {
            GridNavDirection::Down | GridNavDirection::Right => Some(0),
            GridNavDirection::Up | GridNavDirection::Left => Some(total - 1),
        };
    };

    match dir {
        GridNavDirection::Right => Some((curr + 1).min(total - 1)),
        GridNavDirection::Left => Some(curr.saturating_sub(1)),
        GridNavDirection::Up | GridNavDirection::Down => {
            let cols = columns.max(1);
            let mut rows: Vec<(usize, usize)> = Vec::new();
            let mut offset = 0usize;
            for &sec_len in section_sizes {
                let mut rem = sec_len;
                while rem > 0 {
                    let take = rem.min(cols);
                    rows.push((offset, take));
                    offset += take;
                    rem -= take;
                }
            }

            let row_pos = rows
                .iter()
                .position(|&(start, len)| curr >= start && curr < start + len)?;
            let col_in_row = curr - rows[row_pos].0;

            match dir {
                GridNavDirection::Down => {
                    if row_pos + 1 < rows.len() {
                        let (next_start, next_len) = rows[row_pos + 1];
                        Some(next_start + col_in_row.min(next_len - 1))
                    } else {
                        Some(curr)
                    }
                }
                GridNavDirection::Up => {
                    if row_pos > 0 {
                        let (prev_start, prev_len) = rows[row_pos - 1];
                        Some(prev_start + col_in_row.min(prev_len - 1))
                    } else {
                        Some(curr)
                    }
                }
                _ => unreachable!(),
            }
        }
    }
}

/// Shared Drag & Drop payload carrying one or more dragged file/folder paths.
#[derive(Clone, Debug)]
pub struct DragPayloadPaths(pub Vec<PathBuf>);

/// Truncates `text` with a trailing `…` so its rendered width in `font_id` fits within `max_width`
/// pixels, using exact glyph metrics rather than hardcoded character counts.
pub fn truncate_text_to_width(
    painter: &egui::Painter,
    text: &str,
    font_id: &FontId,
    max_width: f32,
) -> String {
    if max_width <= 2.0 || text.is_empty() {
        return String::new();
    }

    let full_w = painter
        .layout_no_wrap(text.to_string(), font_id.clone(), Color32::WHITE)
        .size()
        .x;
    if full_w <= max_width {
        return text.to_string();
    }

    let ellipsis_w = painter
        .layout_no_wrap("…".to_string(), font_id.clone(), Color32::WHITE)
        .size()
        .x;
    if ellipsis_w >= max_width {
        return "…".to_string();
    }

    let char_ends: Vec<usize> = text
        .char_indices()
        .map(|(idx, ch)| idx + ch.len_utf8())
        .collect();

    let mut lo = 0usize;
    let mut hi = char_ends.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate = format!("{}…", &text[..char_ends[mid - 1]]);
        let w = painter
            .layout_no_wrap(candidate, font_id.clone(), Color32::WHITE)
            .size()
            .x;
        if w <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }

    if lo == 0 {
        "…".to_string()
    } else {
        format!("{}…", &text[..char_ends[lo - 1]])
    }
}

/// Draws a Windows Explorer-style date group separator header (e.g. "Hoy (4) ───────").
pub fn draw_date_group_header(
    ui: &mut Ui,
    label: &str,
    count: usize,
    width: f32,
    is_first: bool,
) {
    if !is_first {
        ui.add_space(8.0);
    } else {
        ui.add_space(2.0);
    }

    let header_height = 24.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width.max(80.0), header_height), Sense::hover());

    let painter = ui.painter();
    let title_galley = painter.layout_no_wrap(
        label.to_string(),
        FontId::proportional(12.5),
        Color32::from_rgb(125, 190, 255),
    );
    let title_width = title_galley.size().x;
    let title_pos = egui::pos2(rect.left() + 6.0, rect.center().y - title_galley.size().y * 0.5);
    painter.galley(title_pos, title_galley, Color32::from_rgb(125, 190, 255));

    let count_text = format!("({})", count);
    let count_galley = painter.layout_no_wrap(
        count_text,
        FontId::proportional(11.0),
        Color32::from_gray(130),
    );
    let count_width = count_galley.size().x;
    let count_x = rect.left() + 6.0 + title_width + 6.0;
    let count_pos = egui::pos2(count_x, rect.center().y - count_galley.size().y * 0.5);
    painter.galley(count_pos, count_galley, Color32::from_gray(130));

    let line_start_x = count_x + count_width + 10.0;
    let line_end_x = rect.right() - 6.0;
    if line_end_x > line_start_x + 8.0 {
        painter.line_segment(
            [
                egui::pos2(line_start_x, rect.center().y + 0.5),
                egui::pos2(line_end_x, rect.center().y + 0.5),
            ],
            Stroke::new(1.0, Color32::from_white_alpha(28)),
        );
    }

    ui.add_space(2.0);
}
