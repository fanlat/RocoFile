use egui::{Color32, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui};
use crate::fs::entry::{FileCategory, FileItem};

pub fn draw_folder_icon(painter: &Painter, rect: Rect) {
    let w = rect.width();
    let h = rect.height();

    // Folder colors (macOS style soft blue)
    let back_color = Color32::from_rgb(45, 120, 205);
    let front_color = Color32::from_rgb(60, 150, 240);
    let tab_color = Color32::from_rgb(40, 110, 195);
    let stroke_color = Color32::from_rgba_unmultiplied(20, 60, 120, 120);

    // Tab at top left
    let tab_w = w * 0.45;
    let tab_h = h * 0.28;
    let tab_rect = Rect::from_min_size(
        rect.min + egui::vec2(0.0, 0.0),
        egui::vec2(tab_w, tab_h),
    );
    painter.rect_filled(tab_rect, 3.0, tab_color);

    // Back body
    let back_rect = Rect::from_min_size(
        rect.min + egui::vec2(0.0, tab_h * 0.5),
        egui::vec2(w, h - tab_h * 0.5),
    );
    painter.rect_filled(back_rect, 4.0, back_color);

    // Front flap (slightly shifted for depth)
    let flap_y = rect.min.y + tab_h * 0.65;
    let flap_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, flap_y),
        rect.max,
    );
    painter.rect_filled(flap_rect, 4.0, front_color);
    painter.rect_stroke(flap_rect, 4.0, Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);

    // Subtle gloss highlight on top of front flap
    let gloss_rect = Rect::from_min_size(
        Pos2::new(flap_rect.min.x + 2.0, flap_rect.min.y + 1.0),
        egui::vec2(flap_rect.width() - 4.0, 1.5),
    );
    painter.rect_filled(gloss_rect, 1.0, Color32::from_white_alpha(70));
}

pub fn draw_file_icon(painter: &Painter, rect: Rect, item: &FileItem) {
    let w = rect.width();
    let h = rect.height();

    // Document page shape
    let page_w = w * 0.75;
    let page_h = h * 0.90;
    let page_x = rect.center().x - page_w * 0.5;
    let page_y = rect.center().y - page_h * 0.5;

    let fold_size = (page_w * 0.3).min(14.0);

    let doc_rect = Rect::from_min_size(Pos2::new(page_x, page_y), egui::vec2(page_w, page_h));

    let (accent_color, bg_color) = match item.category {
        FileCategory::Model3D => (
            Color32::from_rgb(0, 180, 216), // Cyan / Teal
            Color32::from_rgb(32, 44, 52),
        ),
        FileCategory::Pdf => (
            Color32::from_rgb(239, 68, 68), // Crimson / Red
            Color32::from_rgb(52, 34, 34),
        ),
        FileCategory::Image => (
            Color32::from_rgb(255, 112, 67), // Orange / Amber
            Color32::from_rgb(52, 38, 35),
        ),
        FileCategory::Video => (
            Color32::from_rgb(171, 71, 188), // Purple
            Color32::from_rgb(46, 35, 52),
        ),
        FileCategory::Audio => (
            Color32::from_rgb(102, 187, 106), // Green
            Color32::from_rgb(35, 48, 38),
        ),
        FileCategory::Text => (
            Color32::from_rgb(120, 144, 156), // Slate
            Color32::from_rgb(40, 44, 48),
        ),
        FileCategory::Archive => (
            Color32::from_rgb(255, 167, 38), // Yellow-Orange
            Color32::from_rgb(48, 42, 32),
        ),
        _ => (
            Color32::from_rgb(140, 150, 160),
            Color32::from_rgb(38, 40, 45),
        ),
    };

    // Body
    painter.rect_filled(doc_rect, 3.0, bg_color);
    painter.rect_stroke(
        doc_rect,
        3.0,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 30)),
        egui::StrokeKind::Inside,
    );

    // Folded corner top-right
    let fold_p1 = Pos2::new(doc_rect.right() - fold_size, doc_rect.top());
    let fold_p2 = Pos2::new(doc_rect.right(), doc_rect.top() + fold_size);
    let fold_corner = Pos2::new(doc_rect.right() - fold_size, doc_rect.top() + fold_size);

    painter.line_segment([fold_p1, fold_corner], Stroke::new(1.0, Color32::from_white_alpha(50)));
    painter.line_segment([fold_corner, fold_p2], Stroke::new(1.0, Color32::from_white_alpha(50)));

    // Accent header or badge
    let badge_h = (page_h * 0.32).clamp(14.0, 24.0);
    let badge_rect = Rect::from_min_max(
        Pos2::new(doc_rect.left(), doc_rect.bottom() - badge_h),
        Pos2::new(doc_rect.right(), doc_rect.bottom()),
    );
    painter.rect_filled(badge_rect, 2.0, accent_color);

    // Extension text in badge
    let ext_str = if item.extension.is_empty() {
        "FILE"
    } else {
        item.extension.as_str()
    };
    let display_ext = ext_str.to_uppercase();
    let text_to_show = if display_ext.len() > 4 {
        &display_ext[..4]
    } else {
        &display_ext
    };

    let font_size = (badge_h * 0.65).clamp(8.0, 11.0);
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        text_to_show,
        FontId::proportional(font_size),
        Color32::WHITE,
    );

    // Interior visual motif depending on category
    let center = Pos2::new(doc_rect.center().x, doc_rect.top() + (page_h - badge_h) * 0.5);

    match item.category {
        FileCategory::Model3D => {
            let size = (page_w * 0.22).clamp(6.0, 16.0);
            draw_mini_cube(painter, center, size, accent_color);
        }
        FileCategory::Pdf => {
            // Document lines with red accent
            let line_w = page_w * 0.55;
            let line_y = center.y - 4.0;
            painter.line_segment(
                [Pos2::new(center.x - line_w * 0.5, line_y), Pos2::new(center.x + line_w * 0.5, line_y)],
                Stroke::new(1.5, accent_color),
            );
            painter.line_segment(
                [Pos2::new(center.x - line_w * 0.5, line_y + 6.0), Pos2::new(center.x + line_w * 0.2, line_y + 6.0)],
                Stroke::new(1.5, accent_color),
            );
        }
        FileCategory::Video => {
            let tri_size = (page_w * 0.18).clamp(5.0, 12.0);
            let p1 = center + egui::vec2(-tri_size * 0.6, -tri_size);
            let p2 = center + egui::vec2(-tri_size * 0.6, tri_size);
            let p3 = center + egui::vec2(tri_size * 0.8, 0.0);
            painter.add(egui::Shape::convex_polygon(
                vec![p1, p2, p3],
                accent_color,
                Stroke::NONE,
            ));
        }
        FileCategory::Image => {
            let icon_w = page_w * 0.45;
            let icon_h = icon_w * 0.6;
            let icon_rect = Rect::from_center_size(center, egui::vec2(icon_w, icon_h));
            painter.rect_stroke(icon_rect, 1.0, Stroke::new(1.0, accent_color), egui::StrokeKind::Inside);
            painter.circle_filled(icon_rect.left_top() + egui::vec2(icon_w * 0.3, icon_h * 0.35), 2.0, accent_color);
        }
        _ => {
            let line_w = page_w * 0.55;
            let line_y = center.y - 4.0;
            painter.line_segment(
                [Pos2::new(center.x - line_w * 0.5, line_y), Pos2::new(center.x + line_w * 0.5, line_y)],
                Stroke::new(1.5, Color32::from_white_alpha(60)),
            );
            painter.line_segment(
                [Pos2::new(center.x - line_w * 0.5, line_y + 6.0), Pos2::new(center.x + line_w * 0.3, line_y + 6.0)],
                Stroke::new(1.5, Color32::from_white_alpha(40)),
            );
        }
    }
}

fn draw_mini_cube(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let top = center + egui::vec2(0.0, -size);
    let left = center + egui::vec2(-size * 0.866, -size * 0.5);
    let right = center + egui::vec2(size * 0.866, -size * 0.5);
    let bottom_left = center + egui::vec2(-size * 0.866, size * 0.5);
    let bottom_right = center + egui::vec2(size * 0.866, size * 0.5);
    let bottom = center + egui::vec2(0.0, size);

    let stroke = Stroke::new(1.5, color);
    painter.line_segment([top, left], stroke);
    painter.line_segment([top, right], stroke);
    painter.line_segment([left, center], stroke);
    painter.line_segment([right, center], stroke);
    painter.line_segment([center, bottom], stroke);
    painter.line_segment([left, bottom_left], stroke);
    painter.line_segment([bottom_left, bottom], stroke);
    painter.line_segment([right, bottom_right], stroke);
    painter.line_segment([bottom_right, bottom], stroke);
}

pub fn draw_sidebar_icon(painter: &Painter, rect: Rect, icon_type: &str, active: bool) {
    let color = if active {
        Color32::from_rgb(100, 180, 255)
    } else {
        Color32::from_gray(180)
    };

    let center = rect.center();
    let size = rect.width().min(rect.height()) * 0.6;

    match icon_type {
        "home" => {
            let p_top = center + egui::vec2(0.0, -size * 0.7);
            let p_l = center + egui::vec2(-size * 0.7, -size * 0.1);
            let p_r = center + egui::vec2(size * 0.7, -size * 0.1);
            painter.line_segment([p_top, p_l], Stroke::new(1.5, color));
            painter.line_segment([p_top, p_r], Stroke::new(1.5, color));

            let body_rect = Rect::from_min_max(
                center + egui::vec2(-size * 0.5, -size * 0.1),
                center + egui::vec2(size * 0.5, size * 0.7),
            );
            painter.rect_stroke(body_rect, 1.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
        }
        "download" => {
            let line_top = center + egui::vec2(0.0, -size * 0.6);
            let line_bot = center + egui::vec2(0.0, size * 0.3);
            painter.line_segment([line_top, line_bot], Stroke::new(1.8, color));
            painter.line_segment([line_bot + egui::vec2(-size * 0.35, -size * 0.35), line_bot], Stroke::new(1.8, color));
            painter.line_segment([line_bot + egui::vec2(size * 0.35, -size * 0.35), line_bot], Stroke::new(1.8, color));

            let tray_y = center.y + size * 0.6;
            painter.line_segment(
                [Pos2::new(center.x - size * 0.6, tray_y), Pos2::new(center.x + size * 0.6, tray_y)],
                Stroke::new(1.8, color),
            );
        }
        "document" => {
            let doc_rect = Rect::from_center_size(center, egui::vec2(size * 0.9, size * 1.2));
            painter.rect_stroke(doc_rect, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
        }
        "picture" => {
            let pic_rect = Rect::from_center_size(center, egui::vec2(size * 1.2, size * 0.9));
            painter.rect_stroke(pic_rect, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
            painter.circle_filled(pic_rect.left_top() + egui::vec2(size * 0.3, size * 0.25), 1.8, color);
        }
        "video" => {
            let vid_rect = Rect::from_center_size(center, egui::vec2(size * 1.2, size * 0.85));
            painter.rect_stroke(vid_rect, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
            let p1 = center + egui::vec2(-size * 0.2, -size * 0.25);
            let p2 = center + egui::vec2(-size * 0.2, size * 0.25);
            let p3 = center + egui::vec2(size * 0.25, 0.0);
            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], color, Stroke::NONE));
        }
        "music" => {
            let n_center = center + egui::vec2(-size * 0.2, size * 0.2);
            painter.circle_filled(n_center, size * 0.25, color);
            painter.line_segment([n_center + egui::vec2(size * 0.2, 0.0), center + egui::vec2(size * 0.2, -size * 0.5)], Stroke::new(1.5, color));
            painter.line_segment([center + egui::vec2(size * 0.2, -size * 0.5), center + egui::vec2(size * 0.5, -size * 0.4)], Stroke::new(1.5, color));
        }
        "root" => {
            let d_rect = Rect::from_center_size(center, egui::vec2(size * 1.3, size * 0.8));
            painter.rect_stroke(d_rect, 2.0, Stroke::new(1.5, color), egui::StrokeKind::Inside);
            painter.circle_filled(d_rect.right_center() + egui::vec2(-size * 0.3, 0.0), 1.5, color);
        }
        "cloud" | "cloud_google" | "cloud_onedrive" => {
            // Stylized cloud
            let c_col = if icon_type == "cloud_google" {
                Color32::from_rgb(66, 133, 244)
            } else if icon_type == "cloud_onedrive" {
                Color32::from_rgb(0, 120, 212)
            } else {
                color
            };
            let c1 = center + egui::vec2(-size * 0.25, size * 0.1);
            let c2 = center + egui::vec2(0.0, -size * 0.15);
            let c3 = center + egui::vec2(size * 0.25, size * 0.1);
            painter.circle_filled(c1, size * 0.3, c_col);
            painter.circle_filled(c2, size * 0.38, c_col);
            painter.circle_filled(c3, size * 0.28, c_col);
            let base_rect = Rect::from_min_max(center + egui::vec2(-size * 0.4, size * 0.0), center + egui::vec2(size * 0.4, size * 0.35));
            painter.rect_filled(base_rect, 2.0, c_col);
        }
        "disk" => {
            // HDD / Drive icon
            let d_rect = Rect::from_center_size(center, egui::vec2(size * 1.3, size * 0.85));
            painter.rect_filled(d_rect, 2.0, Color32::from_rgba_unmultiplied(80, 120, 160, 40));
            painter.rect_stroke(d_rect, 2.0, Stroke::new(1.4, color), egui::StrokeKind::Inside);
            // Drive platter indicator
            painter.circle_filled(d_rect.left_center() + egui::vec2(size * 0.35, 0.0), 2.5, color);
            // Activity LED dot
            painter.circle_filled(d_rect.right_center() + egui::vec2(-size * 0.25, 0.0), 1.5, Color32::from_rgb(50, 215, 75));
        }
        "disk_unmounted" => {
            let d_rect = Rect::from_center_size(center, egui::vec2(size * 1.3, size * 0.85));
            painter.rect_stroke(d_rect, 2.0, Stroke::new(1.2, Color32::from_gray(130)), egui::StrokeKind::Inside);
            painter.circle_stroke(d_rect.left_center() + egui::vec2(size * 0.35, 0.0), 2.2, Stroke::new(1.0, Color32::from_gray(130)));
            // Small orange unmounted dot
            painter.circle_filled(d_rect.right_center() + egui::vec2(-size * 0.25, 0.0), 1.5, Color32::from_rgb(255, 160, 40));
        }
        _ => {
            draw_folder_icon(painter, rect);
        }
    }
}

pub fn draw_topbar_button(
    ui: &mut Ui,
    icon_type: &str,
    active: bool,
    tooltip: &str,
) -> Response {
    let size = egui::vec2(32.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let painter = ui.painter();

    // Background & border
    if active {
        painter.rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(60, 120, 220, 60));
        painter.rect_stroke(rect, 5.0, Stroke::new(1.2, Color32::from_rgb(100, 180, 255)), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        painter.rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 18));
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, Color32::from_white_alpha(40)), egui::StrokeKind::Inside);
    } else {
        painter.rect_filled(rect, 5.0, Color32::from_rgba_unmultiplied(255, 255, 255, 8));
        painter.rect_stroke(rect, 5.0, Stroke::new(1.0, Color32::from_white_alpha(15)), egui::StrokeKind::Inside);
    }

    let color = if active {
        Color32::from_rgb(120, 190, 255)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(190)
    };

    let center = rect.center();

    match icon_type {
        "nav_back" => {
            // Left arrow <
            let p1 = center + egui::vec2(2.5, -5.0);
            let p2 = center + egui::vec2(-3.5, 0.0);
            let p3 = center + egui::vec2(2.5, 5.0);
            painter.line_segment([p1, p2], Stroke::new(2.0, color));
            painter.line_segment([p2, p3], Stroke::new(2.0, color));
        }
        "nav_forward" => {
            // Right arrow >
            let p1 = center + egui::vec2(-2.5, -5.0);
            let p2 = center + egui::vec2(3.5, 0.0);
            let p3 = center + egui::vec2(-2.5, 5.0);
            painter.line_segment([p1, p2], Stroke::new(2.0, color));
            painter.line_segment([p2, p3], Stroke::new(2.0, color));
        }
        "view_list" => {
            // 3 horizontal bars with dots
            for y_off in [-4.5, 0.0, 4.5] {
                painter.circle_filled(center + egui::vec2(-6.0, y_off), 1.2, color);
                painter.line_segment(
                    [center + egui::vec2(-3.0, y_off), center + egui::vec2(6.5, y_off)],
                    Stroke::new(1.6, color),
                );
            }
        }
        "view_grid" => {
            // 2x2 grid of small squares
            for (dx, dy) in [(-5.0, -5.0), (1.5, -5.0), (-5.0, 1.5), (1.5, 1.5)] {
                let sq = Rect::from_min_size(center + egui::vec2(dx, dy), egui::vec2(4.5, 4.5));
                painter.rect_filled(sq, 1.0, color);
            }
        }
        "view_columns" => {
            // 3 vertical column bars
            for x_off in [-5.5, -0.5, 4.5] {
                let bar = Rect::from_min_size(center + egui::vec2(x_off, -6.0), egui::vec2(2.8, 12.0));
                painter.rect_filled(bar, 1.0, color);
            }
        }
        "hidden_on" => {
            // Open Eye icon
            let eye_w = 8.0;
            let eye_h = 5.0;
            let top_arc = [
                center + egui::vec2(-eye_w, 0.0),
                center + egui::vec2(0.0, -eye_h),
                center + egui::vec2(eye_w, 0.0),
            ];
            let bot_arc = [
                center + egui::vec2(-eye_w, 0.0),
                center + egui::vec2(0.0, eye_h),
                center + egui::vec2(eye_w, 0.0),
            ];
            painter.line_segment([top_arc[0], top_arc[1]], Stroke::new(1.6, color));
            painter.line_segment([top_arc[1], top_arc[2]], Stroke::new(1.6, color));
            painter.line_segment([bot_arc[0], bot_arc[1]], Stroke::new(1.6, color));
            painter.line_segment([bot_arc[1], bot_arc[2]], Stroke::new(1.6, color));
            painter.circle_filled(center, 2.2, color);
        }
        "hidden_off" => {
            // Closed / Slashed Eye icon
            let eye_w = 8.0;
            let eye_h = 5.0;
            let top_arc = [
                center + egui::vec2(-eye_w, 0.0),
                center + egui::vec2(0.0, -eye_h),
                center + egui::vec2(eye_w, 0.0),
            ];
            let bot_arc = [
                center + egui::vec2(-eye_w, 0.0),
                center + egui::vec2(0.0, eye_h),
                center + egui::vec2(eye_w, 0.0),
            ];
            painter.line_segment([top_arc[0], top_arc[1]], Stroke::new(1.4, color));
            painter.line_segment([top_arc[1], top_arc[2]], Stroke::new(1.4, color));
            painter.line_segment([bot_arc[0], bot_arc[1]], Stroke::new(1.4, color));
            painter.line_segment([bot_arc[1], bot_arc[2]], Stroke::new(1.4, color));
            painter.circle_filled(center, 1.8, color);

            // Diagonal slash
            painter.line_segment(
                [center + egui::vec2(-eye_w + 1.0, -eye_h - 1.0), center + egui::vec2(eye_w - 1.0, eye_h + 1.0)],
                Stroke::new(1.8, Color32::from_rgb(255, 100, 100)),
            );
        }
        "new_folder" => {
            // Folder icon with plus badge
            let f_w = 14.0;
            let f_h = 10.0;
            let f_rect = Rect::from_center_size(center + egui::vec2(-1.5, 0.5), egui::vec2(f_w, f_h));
            // Folder tab
            let tab = Rect::from_min_max(
                f_rect.left_top() + egui::vec2(0.0, -2.5),
                f_rect.left_top() + egui::vec2(5.5, 0.0),
            );
            painter.rect_filled(tab, 1.0, color);
            painter.rect_stroke(f_rect, 1.5, Stroke::new(1.4, color), egui::StrokeKind::Inside);

            // Plus badge
            let plus_c = center + egui::vec2(5.0, 3.5);
            painter.circle_filled(plus_c, 4.0, Color32::from_rgb(10, 132, 255));
            painter.line_segment([plus_c + egui::vec2(-2.2, 0.0), plus_c + egui::vec2(2.2, 0.0)], Stroke::new(1.4, Color32::WHITE));
            painter.line_segment([plus_c + egui::vec2(0.0, -2.2), plus_c + egui::vec2(0.0, 2.2)], Stroke::new(1.4, Color32::WHITE));
        }
        _ => {}
    }

    resp.on_hover_text(tooltip)
}

pub fn render_context_menu_item(
    ui: &mut Ui,
    icon_type: &str,
    label: &str,
    shortcut: Option<&str>,
    enabled: bool,
) -> Response {
    let height = 24.0;
    let width = ui.available_width().max(200.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());

    let painter = ui.painter();

    if enabled && resp.hovered() {
        painter.rect_filled(rect, 4.0, Color32::from_rgba_unmultiplied(60, 120, 220, 60));
    }

    let icon_color = if !enabled {
        Color32::from_gray(90)
    } else if resp.hovered() {
        Color32::from_rgb(120, 190, 255)
    } else {
        Color32::from_gray(200)
    };

    let text_color = if !enabled {
        Color32::from_gray(100)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(220)
    };

    // Draw vector icon in 16x16 box on the left
    let ic = egui::pos2(rect.left() + 13.0, rect.center().y);

    match icon_type {
        "preview" => {
            // Eye icon
            let eye_w = 6.0;
            let eye_h = 3.5;
            painter.line_segment([ic + egui::vec2(-eye_w, 0.0), ic + egui::vec2(0.0, -eye_h)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(0.0, -eye_h), ic + egui::vec2(eye_w, 0.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-eye_w, 0.0), ic + egui::vec2(0.0, eye_h)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(0.0, eye_h), ic + egui::vec2(eye_w, 0.0)], Stroke::new(1.3, icon_color));
            painter.circle_filled(ic, 1.8, icon_color);
        }
        "open" => {
            // Right play triangle
            let p1 = ic + egui::vec2(-3.5, -4.5);
            let p2 = ic + egui::vec2(-3.5, 4.5);
            let p3 = ic + egui::vec2(4.5, 0.0);
            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3], icon_color, Stroke::NONE));
        }
        "open_in_tab" => {
            // Window/tab box with plus
            let r = Rect::from_center_size(ic + egui::vec2(-1.0, 1.0), egui::vec2(8.5, 7.5));
            painter.rect_stroke(r, 1.0, Stroke::new(1.1, icon_color), egui::StrokeKind::Inside);
            painter.line_segment([r.left_top() + egui::vec2(0.0, 2.0), r.right_top() + egui::vec2(0.0, 2.0)], Stroke::new(1.0, icon_color));
            let pc = ic + egui::vec2(3.5, -3.5);
            painter.line_segment([pc + egui::vec2(-2.5, 0.0), pc + egui::vec2(2.5, 0.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([pc + egui::vec2(0.0, -2.5), pc + egui::vec2(0.0, 2.5)], Stroke::new(1.3, icon_color));
        }
        "cut" => {
            // Scissors
            painter.circle_stroke(ic + egui::vec2(-3.0, 3.0), 2.2, Stroke::new(1.2, icon_color));
            painter.circle_stroke(ic + egui::vec2(-3.0, -3.0), 2.2, Stroke::new(1.2, icon_color));
            painter.line_segment([ic + egui::vec2(-1.5, -2.0), ic + egui::vec2(4.5, 3.5)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-1.5, 2.0), ic + egui::vec2(4.5, -3.5)], Stroke::new(1.3, icon_color));
        }
        "copy" => {
            // Double stacked documents
            let r1 = Rect::from_center_size(ic + egui::vec2(-1.5, -1.5), egui::vec2(7.5, 9.0));
            painter.rect_stroke(r1, 1.0, Stroke::new(1.1, icon_color), egui::StrokeKind::Inside);
            let r2 = Rect::from_center_size(ic + egui::vec2(1.5, 1.5), egui::vec2(7.5, 9.0));
            painter.rect_filled(r2, 1.0, Color32::from_rgb(30, 32, 40));
            painter.rect_stroke(r2, 1.0, Stroke::new(1.3, icon_color), egui::StrokeKind::Inside);
        }
        "copy_path" => {
            // Link chain
            painter.line_segment([ic + egui::vec2(-4.0, -2.5), ic + egui::vec2(2.5, 3.5)], Stroke::new(1.4, icon_color));
            painter.circle_stroke(ic + egui::vec2(-2.5, -1.5), 2.5, Stroke::new(1.2, icon_color));
            painter.circle_stroke(ic + egui::vec2(1.5, 2.0), 2.5, Stroke::new(1.2, icon_color));
        }
        "paste" => {
            // Clipboard with down arrow
            let clip = Rect::from_center_size(ic + egui::vec2(0.0, 0.5), egui::vec2(8.5, 10.5));
            painter.rect_stroke(clip, 1.0, Stroke::new(1.2, icon_color), egui::StrokeKind::Inside);
            let top_tab = Rect::from_center_size(ic + egui::vec2(0.0, -5.0), egui::vec2(4.5, 2.0));
            painter.rect_filled(top_tab, 1.0, icon_color);
            // Small down arrow
            painter.line_segment([ic + egui::vec2(0.0, -2.0), ic + egui::vec2(0.0, 3.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-2.0, 1.0), ic + egui::vec2(0.0, 3.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(2.0, 1.0), ic + egui::vec2(0.0, 3.0)], Stroke::new(1.3, icon_color));
        }
        "rename" => {
            // Pencil
            painter.line_segment([ic + egui::vec2(-4.0, 4.0), ic + egui::vec2(3.5, -3.5)], Stroke::new(1.8, icon_color));
            painter.circle_filled(ic + egui::vec2(4.5, -4.5), 1.5, icon_color);
        }
        "trash" => {
            // Trash bin
            let bin = Rect::from_center_size(ic + egui::vec2(0.0, 1.5), egui::vec2(7.5, 8.5));
            painter.rect_stroke(bin, 1.0, Stroke::new(1.2, Color32::from_rgb(255, 90, 90)), egui::StrokeKind::Inside);
            // Lid
            painter.line_segment([ic + egui::vec2(-5.0, -3.5), ic + egui::vec2(5.0, -3.5)], Stroke::new(1.4, Color32::from_rgb(255, 90, 90)));
            painter.line_segment([ic + egui::vec2(-1.5, -5.0), ic + egui::vec2(1.5, -5.0)], Stroke::new(1.2, Color32::from_rgb(255, 90, 90)));
        }
        "favorite" => {
            // Star
            let st_col = Color32::from_rgb(255, 204, 0);
            painter.circle_filled(ic, 3.5, st_col);
        }
        "new_folder" => {
            let f_rect = Rect::from_center_size(ic + egui::vec2(-1.0, 0.5), egui::vec2(10.0, 8.0));
            painter.rect_stroke(f_rect, 1.0, Stroke::new(1.2, icon_color), egui::StrokeKind::Inside);
            let tab = Rect::from_min_max(f_rect.left_top() + egui::vec2(0.0, -2.0), f_rect.left_top() + egui::vec2(4.0, 0.0));
            painter.rect_filled(tab, 0.5, icon_color);
            // Plus
            painter.line_segment([ic + egui::vec2(3.0, 2.0), ic + egui::vec2(3.0, 6.0)], Stroke::new(1.3, Color32::from_rgb(10, 132, 255)));
            painter.line_segment([ic + egui::vec2(1.0, 4.0), ic + egui::vec2(5.0, 4.0)], Stroke::new(1.3, Color32::from_rgb(10, 132, 255)));
        }
        "refresh" => {
            // Circular arrow
            painter.circle_stroke(ic, 4.0, Stroke::new(1.2, icon_color));
            painter.line_segment([ic + egui::vec2(3.0, -4.5), ic + egui::vec2(5.5, -2.0)], Stroke::new(1.3, icon_color));
        }
        "remove_tags" => {
            // Cross X
            painter.line_segment([ic + egui::vec2(-3.5, -3.5), ic + egui::vec2(3.5, 3.5)], Stroke::new(1.4, icon_color));
            painter.line_segment([ic + egui::vec2(-3.5, 3.5), ic + egui::vec2(3.5, -3.5)], Stroke::new(1.4, icon_color));
        }
        _ => {}
    }

    // Label
    painter.text(
        egui::pos2(rect.left() + 27.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        text_color,
    );

    // Shortcut
    if let Some(sc) = shortcut {
        painter.text(
            egui::pos2(rect.right() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            sc,
            egui::FontId::proportional(11.0),
            Color32::from_gray(120),
        );
    }

    resp
}

