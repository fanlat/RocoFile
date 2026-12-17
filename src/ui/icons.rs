use egui::{Color32, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui};
use crate::config::SortBy;
use crate::fs::entry::{FileCategory, FileItem};

pub fn draw_folder_icon(painter: &Painter, rect: Rect) {
    let w = rect.width();
    let h = rect.height();

    // Folder colors (GNOME Adwaita soft blue)
    let back_color = Color32::from_rgb(53, 132, 228);
    let front_color = Color32::from_rgb(98, 160, 234);
    let tab_color = Color32::from_rgb(44, 114, 200);
    let stroke_color = Color32::from_rgba_unmultiplied(26, 95, 180, 90);

    // Tab at top left
    let tab_w = w * 0.45;
    let tab_h = h * 0.28;
    let tab_rect = Rect::from_min_size(
        rect.min + egui::vec2(0.0, 0.0),
        egui::vec2(tab_w, tab_h),
    );
    painter.rect_filled(tab_rect, (w * 0.14).clamp(4.0, 7.0), tab_color);

    // Back body
    let body_r = (w * 0.16).clamp(5.0, 9.0);
    let back_rect = Rect::from_min_size(
        rect.min + egui::vec2(0.0, tab_h * 0.5),
        egui::vec2(w, h - tab_h * 0.5),
    );
    painter.rect_filled(back_rect, body_r, back_color);

    // Front flap (slightly shifted for depth)
    let flap_y = rect.min.y + tab_h * 0.65;
    let flap_rect = Rect::from_min_max(
        Pos2::new(rect.min.x, flap_y),
        rect.max,
    );
    painter.rect_filled(flap_rect, body_r, front_color);
    painter.rect_stroke(flap_rect, body_r, Stroke::new(1.0, stroke_color), egui::StrokeKind::Inside);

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
    let size = egui::vec2(30.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());

    let painter = ui.painter();

    // Soft Libadwaita flat/ghost button styling (no harsh borders)
    let radius = 7.0;
    if active {
        painter.rect_filled(rect, radius, Color32::from_rgba_unmultiplied(53, 132, 228, 55));
    } else if resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, radius, Color32::from_white_alpha(32));
    } else if resp.hovered() {
        painter.rect_filled(rect, radius, Color32::from_white_alpha(20));
    }

    let color = if active {
        Color32::from_rgb(138, 194, 255)
    } else if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(208)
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
            // 2x2 grid of softly rounded squares
            for (dx, dy) in [(-5.0, -5.0), (1.5, -5.0), (-5.0, 1.5), (1.5, 1.5)] {
                let sq = Rect::from_min_size(center + egui::vec2(dx, dy), egui::vec2(4.5, 4.5));
                painter.rect_filled(sq, 1.5, color);
            }
        }
        "menu" => {
            // 3 clean horizontal hamburger lines (GNOME headerbar menu)
            for y_off in [-4.5, 0.0, 4.5] {
                painter.line_segment(
                    [center + egui::vec2(-6.0, y_off), center + egui::vec2(6.0, y_off)],
                    Stroke::new(1.7, color),
                );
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
        "sort_asc" => {
            // Upward arrow on left + 3 ascending bars on right
            let ax = center.x - 4.5;
            painter.line_segment(
                [egui::pos2(ax, center.y + 5.0), egui::pos2(ax, center.y - 5.0)],
                Stroke::new(1.7, color),
            );
            painter.line_segment(
                [egui::pos2(ax - 3.0, center.y - 2.0), egui::pos2(ax, center.y - 5.0)],
                Stroke::new(1.7, color),
            );
            painter.line_segment(
                [egui::pos2(ax + 3.0, center.y - 2.0), egui::pos2(ax, center.y - 5.0)],
                Stroke::new(1.7, color),
            );
            // Shortest bar at top, longest at bottom (ascending)
            let bx = center.x + 1.0;
            painter.line_segment([egui::pos2(bx, center.y - 4.0), egui::pos2(bx + 3.5, center.y - 4.0)], Stroke::new(1.6, color));
            painter.line_segment([egui::pos2(bx, center.y), egui::pos2(bx + 5.5, center.y)], Stroke::new(1.6, color));
            painter.line_segment([egui::pos2(bx, center.y + 4.0), egui::pos2(bx + 7.5, center.y + 4.0)], Stroke::new(1.6, color));
        }
        "sort_desc" => {
            // Downward arrow on left + 3 descending bars on right
            let ax = center.x - 4.5;
            painter.line_segment(
                [egui::pos2(ax, center.y - 5.0), egui::pos2(ax, center.y + 5.0)],
                Stroke::new(1.7, color),
            );
            painter.line_segment(
                [egui::pos2(ax - 3.0, center.y + 2.0), egui::pos2(ax, center.y + 5.0)],
                Stroke::new(1.7, color),
            );
            painter.line_segment(
                [egui::pos2(ax + 3.0, center.y + 2.0), egui::pos2(ax, center.y + 5.0)],
                Stroke::new(1.7, color),
            );
            // Longest bar at top, shortest at bottom (descending)
            let bx = center.x + 1.0;
            painter.line_segment([egui::pos2(bx, center.y - 4.0), egui::pos2(bx + 7.5, center.y - 4.0)], Stroke::new(1.6, color));
            painter.line_segment([egui::pos2(bx, center.y), egui::pos2(bx + 5.5, center.y)], Stroke::new(1.6, color));
            painter.line_segment([egui::pos2(bx, center.y + 4.0), egui::pos2(bx + 3.5, center.y + 4.0)], Stroke::new(1.6, color));
        }
        "favorite_on" => {
            draw_star_icon(
                painter,
                center,
                7.2,
                3.2,
                Some(Color32::from_rgb(255, 204, 0)),
                Stroke::new(1.2, Color32::from_rgb(255, 220, 80)),
            );
        }
        "favorite_off" => {
            draw_star_icon(
                painter,
                center,
                7.2,
                3.2,
                None,
                Stroke::new(1.4, color),
            );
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
        "open_with" => {
            // App window with outward launch arrow
            let r = Rect::from_center_size(ic + egui::vec2(-0.5, 0.5), egui::vec2(9.5, 8.0));
            painter.rect_stroke(r, 1.2, Stroke::new(1.15, icon_color), egui::StrokeKind::Inside);
            painter.line_segment(
                [r.left_top() + egui::vec2(0.0, 2.2), r.right_top() + egui::vec2(0.0, 2.2)],
                Stroke::new(1.0, icon_color),
            );
            let tip = ic + egui::vec2(4.5, -4.0);
            painter.line_segment([ic + egui::vec2(0.5, 0.0), tip], Stroke::new(1.3, icon_color));
            painter.line_segment([tip + egui::vec2(-3.0, 0.0), tip], Stroke::new(1.3, icon_color));
            painter.line_segment([tip + egui::vec2(0.0, 3.0), tip], Stroke::new(1.3, icon_color));
        }
        "extract_here" => {
            // Archive box with upward extraction arrow
            let box_rect = Rect::from_center_size(ic + egui::vec2(0.0, 2.2), egui::vec2(10.0, 6.5));
            painter.rect_stroke(box_rect, 1.2, Stroke::new(1.2, Color32::from_rgb(255, 180, 70)), egui::StrokeKind::Inside);
            painter.line_segment([ic + egui::vec2(0.0, 1.5), ic + egui::vec2(0.0, -5.0)], Stroke::new(1.4, icon_color));
            painter.line_segment([ic + egui::vec2(-2.6, -2.5), ic + egui::vec2(0.0, -5.0)], Stroke::new(1.4, icon_color));
            painter.line_segment([ic + egui::vec2(2.6, -2.5), ic + egui::vec2(0.0, -5.0)], Stroke::new(1.4, icon_color));
        }
        "extract_folder" => {
            // Folder outline with outward arrow
            let f_rect = Rect::from_center_size(ic + egui::vec2(0.0, 1.2), egui::vec2(10.5, 7.5));
            let tab = Rect::from_min_max(f_rect.left_top() + egui::vec2(0.0, -2.0), f_rect.left_top() + egui::vec2(4.2, 0.0));
            painter.rect_filled(tab, 0.5, Color32::from_rgb(255, 180, 70));
            painter.rect_stroke(f_rect, 1.2, Stroke::new(1.2, Color32::from_rgb(255, 180, 70)), egui::StrokeKind::Inside);
            painter.line_segment([ic + egui::vec2(0.0, 3.2), ic + egui::vec2(0.0, -2.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-2.2, 0.2), ic + egui::vec2(0.0, -2.0)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(2.2, 0.2), ic + egui::vec2(0.0, -2.0)], Stroke::new(1.3, icon_color));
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
            draw_star_icon(
                painter,
                ic,
                5.8,
                2.6,
                Some(Color32::from_rgb(255, 204, 0)),
                Stroke::new(1.0, Color32::from_rgb(255, 220, 80)),
            );
        }
        "favorite_remove" => {
            draw_star_icon(
                painter,
                ic,
                5.8,
                2.6,
                None,
                Stroke::new(1.2, icon_color),
            );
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
        "select_all" => {
            // Selection box frame with 4 corner brackets + inner highlight dots
            let r = Rect::from_center_size(ic, egui::vec2(10.0, 10.0));
            let s = Stroke::new(1.3, icon_color);
            let corner = 3.0;
            // Top-left
            painter.line_segment([r.left_top(), r.left_top() + egui::vec2(corner, 0.0)], s);
            painter.line_segment([r.left_top(), r.left_top() + egui::vec2(0.0, corner)], s);
            // Top-right
            painter.line_segment([r.right_top(), r.right_top() + egui::vec2(-corner, 0.0)], s);
            painter.line_segment([r.right_top(), r.right_top() + egui::vec2(0.0, corner)], s);
            // Bottom-left
            painter.line_segment([r.left_bottom(), r.left_bottom() + egui::vec2(corner, 0.0)], s);
            painter.line_segment([r.left_bottom(), r.left_bottom() + egui::vec2(0.0, -corner)], s);
            // Bottom-right
            painter.line_segment([r.right_bottom(), r.right_bottom() + egui::vec2(-corner, 0.0)], s);
            painter.line_segment([r.right_bottom(), r.right_bottom() + egui::vec2(0.0, -corner)], s);
            // Inner miniature selected squares
            let inner = Rect::from_center_size(ic, egui::vec2(4.5, 4.5));
            painter.rect_filled(inner, 1.0, icon_color);
        }
        "remove_tags" => {
            // Cross X
            painter.line_segment([ic + egui::vec2(-3.5, -3.5), ic + egui::vec2(3.5, 3.5)], Stroke::new(1.4, icon_color));
            painter.line_segment([ic + egui::vec2(-3.5, 3.5), ic + egui::vec2(3.5, -3.5)], Stroke::new(1.4, icon_color));
        }
        "properties" => {
            // Info circle 'i'
            painter.circle_stroke(ic, 5.5, Stroke::new(1.25, icon_color));
            painter.circle_filled(ic + egui::vec2(0.0, -2.5), 0.9, icon_color);
            painter.line_segment(
                [ic + egui::vec2(0.0, -0.5), ic + egui::vec2(0.0, 3.2)],
                Stroke::new(1.5, icon_color),
            );
        }
        "cloud_free" => {
            // Sky-blue cloud with upward arrow (free up space / send to cloud)
            let c_col = Color32::from_rgb(95, 190, 255);
            painter.circle_filled(ic + egui::vec2(-2.5, -0.2), 3.0, c_col);
            painter.circle_filled(ic + egui::vec2(0.8, -1.6), 3.5, c_col);
            painter.circle_filled(ic + egui::vec2(3.5, 0.4), 2.5, c_col);
            painter.rect_filled(
                Rect::from_min_max(ic + egui::vec2(-3.8, -0.2), ic + egui::vec2(4.5, 2.9)),
                1.2,
                c_col,
            );
            // Upward arrow cutout/accent
            let ax = ic.x + 0.5;
            painter.line_segment(
                [egui::pos2(ax, ic.y + 5.5), egui::pos2(ax, ic.y + 0.2)],
                Stroke::new(1.4, Color32::from_rgb(24, 28, 36)),
            );
            painter.line_segment(
                [egui::pos2(ax - 2.2, ic.y + 2.2), egui::pos2(ax, ic.y + 0.2)],
                Stroke::new(1.4, Color32::from_rgb(24, 28, 36)),
            );
            painter.line_segment(
                [egui::pos2(ax + 2.2, ic.y + 2.2), egui::pos2(ax, ic.y + 0.2)],
                Stroke::new(1.4, Color32::from_rgb(24, 28, 36)),
            );
        }
        "cloud_pin" => {
            // Solid green circle with white checkmark (always keep on this device)
            let g_col = Color32::from_rgb(65, 185, 95);
            painter.circle_filled(ic, 5.5, g_col);
            painter.line_segment(
                [ic + egui::vec2(-2.6, 0.2), ic + egui::vec2(-0.6, 2.3)],
                Stroke::new(1.6, Color32::WHITE),
            );
            painter.line_segment(
                [ic + egui::vec2(-0.6, 2.3), ic + egui::vec2(3.0, -2.0)],
                Stroke::new(1.6, Color32::WHITE),
            );
        }
        "cloud_download" => {
            // Sky-blue cloud with downward arrow (download from cloud)
            let c_col = Color32::from_rgb(95, 190, 255);
            painter.circle_filled(ic + egui::vec2(-2.5, -1.2), 2.8, c_col);
            painter.circle_filled(ic + egui::vec2(0.8, -2.5), 3.3, c_col);
            painter.circle_filled(ic + egui::vec2(3.5, -0.6), 2.3, c_col);
            painter.rect_filled(
                Rect::from_min_max(ic + egui::vec2(-3.8, -1.2), ic + egui::vec2(4.5, 1.8)),
                1.2,
                c_col,
            );
            // Downward arrow below cloud
            let ax = ic.x + 0.4;
            painter.line_segment(
                [egui::pos2(ax, ic.y + 1.0), egui::pos2(ax, ic.y + 5.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
            painter.line_segment(
                [egui::pos2(ax - 2.2, ic.y + 3.6), egui::pos2(ax, ic.y + 5.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
            painter.line_segment(
                [egui::pos2(ax + 2.2, ic.y + 3.6), egui::pos2(ax, ic.y + 5.6)],
                Stroke::new(1.4, Color32::WHITE),
            );
        }
        "sort_active" => {
            // Checkmark dot for active sort criterion
            painter.circle_filled(ic, 3.2, Color32::from_rgb(100, 180, 255));
        }
        "sort_inactive" => {
            // Subtle hollow circle
            painter.circle_stroke(ic, 2.8, Stroke::new(1.1, Color32::from_gray(110)));
        }
        "sort_name" => {
            draw_sort_criterion_icon(painter, ic, SortBy::Name, icon_color);
        }
        "sort_date" => {
            draw_sort_criterion_icon(painter, ic, SortBy::Date, icon_color);
        }
        "sort_size" => {
            draw_sort_criterion_icon(painter, ic, SortBy::Size, icon_color);
        }
        "sort_type" => {
            draw_sort_criterion_icon(painter, ic, SortBy::Type, icon_color);
        }
        "sort_asc" => {
            draw_sort_direction_icon(painter, ic, true, icon_color);
        }
        "sort_desc" => {
            draw_sort_direction_icon(painter, ic, false, icon_color);
        }
        "sort_flip" => {
            // Up & down opposite arrows
            painter.line_segment([ic + egui::vec2(-2.5, 3.5), ic + egui::vec2(-2.5, -3.5)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-4.5, -1.5), ic + egui::vec2(-2.5, -3.5)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(-0.5, -1.5), ic + egui::vec2(-2.5, -3.5)], Stroke::new(1.3, icon_color));

            painter.line_segment([ic + egui::vec2(2.5, -3.5), ic + egui::vec2(2.5, 3.5)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(0.5, 1.5), ic + egui::vec2(2.5, 3.5)], Stroke::new(1.3, icon_color));
            painter.line_segment([ic + egui::vec2(4.5, 1.5), ic + egui::vec2(2.5, 3.5)], Stroke::new(1.3, icon_color));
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

    // Shortcut or submenu indicator
    if let Some(sc) = shortcut {
        if sc == "▶" {
            let ac = egui::pos2(rect.right() - 12.0, rect.center().y);
            let arrow_color = if resp.hovered() {
                Color32::from_gray(220)
            } else {
                Color32::from_gray(145)
            };
            let p1 = ac + egui::vec2(-2.5, -4.0);
            let p2 = ac + egui::vec2(-2.5, 4.0);
            let p3 = ac + egui::vec2(2.5, 0.0);
            painter.add(egui::Shape::convex_polygon(
                vec![p1, p2, p3],
                arrow_color,
                Stroke::NONE,
            ));
        } else {
            painter.text(
                egui::pos2(rect.right() - 8.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                sc,
                egui::FontId::proportional(11.0),
                Color32::from_gray(120),
            );
        }
    }

    resp
}

pub fn draw_star_icon(
    painter: &Painter,
    center: Pos2,
    outer_r: f32,
    inner_r: f32,
    fill: Option<Color32>,
    stroke: Stroke,
) {
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        pts.push(egui::pos2(
            center.x + r * angle.cos(),
            center.y + r * angle.sin(),
        ));
    }
    if let Some(fill_color) = fill {
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            painter.add(egui::Shape::convex_polygon(
                vec![center, a, b],
                fill_color,
                Stroke::NONE,
            ));
        }
    }
    painter.add(egui::Shape::closed_line(pts, stroke));
}

pub fn draw_sort_criterion_icon(painter: &Painter, center: Pos2, sort_by: SortBy, color: Color32) {
    match sort_by {
        SortBy::Name => {
            // Crisp stylized "A" + horizontal lines
            let ax = center.x - 2.5;
            let top = egui::pos2(ax, center.y - 4.5);
            let bl = egui::pos2(ax - 3.2, center.y + 4.5);
            let br = egui::pos2(ax + 3.2, center.y + 4.5);
            painter.line_segment([bl, top], Stroke::new(1.4, color));
            painter.line_segment([top, br], Stroke::new(1.4, color));
            painter.line_segment(
                [egui::pos2(ax - 1.9, center.y + 1.5), egui::pos2(ax + 1.9, center.y + 1.5)],
                Stroke::new(1.2, color),
            );
            // Small lines on the right
            painter.line_segment([egui::pos2(center.x + 2.5, center.y - 3.0), egui::pos2(center.x + 6.0, center.y - 3.0)], Stroke::new(1.3, color));
            painter.line_segment([egui::pos2(center.x + 2.5, center.y + 0.5), egui::pos2(center.x + 6.0, center.y + 0.5)], Stroke::new(1.3, color));
            painter.line_segment([egui::pos2(center.x + 2.5, center.y + 4.0), egui::pos2(center.x + 5.0, center.y + 4.0)], Stroke::new(1.3, color));
        }
        SortBy::Date => {
            // Calendar icon with rings & grid dots
            let cal = Rect::from_center_size(center + egui::vec2(0.0, 0.8), egui::vec2(10.5, 9.5));
            painter.rect_stroke(cal, 1.5, Stroke::new(1.2, color), egui::StrokeKind::Inside);
            // Header divider
            painter.line_segment(
                [egui::pos2(cal.left(), cal.top() + 3.0), egui::pos2(cal.right(), cal.top() + 3.0)],
                Stroke::new(1.1, color),
            );
            // Two top calendar pins
            painter.line_segment(
                [egui::pos2(cal.left() + 2.8, cal.top() - 1.8), egui::pos2(cal.left() + 2.8, cal.top() + 0.8)],
                Stroke::new(1.3, color),
            );
            painter.line_segment(
                [egui::pos2(cal.right() - 2.8, cal.top() - 1.8), egui::pos2(cal.right() - 2.8, cal.top() + 0.8)],
                Stroke::new(1.3, color),
            );
            // Tiny date squares inside
            for dx in [-2.2, 0.0, 2.2] {
                painter.circle_filled(egui::pos2(center.x + dx, cal.bottom() - 2.8), 0.9, color);
            }
        }
        SortBy::Size => {
            // 3 vertical size bars (small, medium, tall)
            let bottom = center.y + 4.8;
            let bar_w = 2.4;
            let b1 = Rect::from_min_max(egui::pos2(center.x - 5.2, bottom - 4.0), egui::pos2(center.x - 5.2 + bar_w, bottom));
            let b2 = Rect::from_min_max(egui::pos2(center.x - 1.2, bottom - 7.0), egui::pos2(center.x - 1.2 + bar_w, bottom));
            let b3 = Rect::from_min_max(egui::pos2(center.x + 2.8, bottom - 10.0), egui::pos2(center.x + 2.8 + bar_w, bottom));
            painter.rect_filled(b1, 0.8, color);
            painter.rect_filled(b2, 0.8, color);
            painter.rect_filled(b3, 0.8, color);
        }
        SortBy::Type => {
            // Mini document with folded corner & horizontal detail line
            let doc = Rect::from_center_size(center, egui::vec2(8.5, 10.5));
            painter.rect_stroke(doc, 1.2, Stroke::new(1.2, color), egui::StrokeKind::Inside);
            painter.line_segment(
                [egui::pos2(doc.right() - 3.0, doc.top()), egui::pos2(doc.right() - 3.0, doc.top() + 3.0)],
                Stroke::new(1.0, color),
            );
            painter.line_segment(
                [egui::pos2(doc.right() - 3.0, doc.top() + 3.0), egui::pos2(doc.right(), doc.top() + 3.0)],
                Stroke::new(1.0, color),
            );
            painter.line_segment(
                [egui::pos2(doc.left() + 2.0, center.y + 1.2), egui::pos2(doc.right() - 2.0, center.y + 1.2)],
                Stroke::new(1.2, color),
            );
            painter.line_segment(
                [egui::pos2(doc.left() + 2.0, center.y + 3.4), egui::pos2(doc.right() - 3.2, center.y + 3.4)],
                Stroke::new(1.2, color),
            );
        }
    }
}

pub fn draw_sort_direction_icon(painter: &Painter, center: Pos2, ascending: bool, color: Color32) {
    let ax = center.x - 3.0;
    if ascending {
        // Up arrow
        painter.line_segment([egui::pos2(ax, center.y + 4.2), egui::pos2(ax, center.y - 4.2)], Stroke::new(1.4, color));
        painter.line_segment([egui::pos2(ax - 2.4, center.y - 1.6), egui::pos2(ax, center.y - 4.2)], Stroke::new(1.4, color));
        painter.line_segment([egui::pos2(ax + 2.4, center.y - 1.6), egui::pos2(ax, center.y - 4.2)], Stroke::new(1.4, color));
        // Short-to-long bars
        let bx = center.x + 1.2;
        painter.line_segment([egui::pos2(bx, center.y - 3.2), egui::pos2(bx + 2.6, center.y - 3.2)], Stroke::new(1.3, color));
        painter.line_segment([egui::pos2(bx, center.y), egui::pos2(bx + 4.2, center.y)], Stroke::new(1.3, color));
        painter.line_segment([egui::pos2(bx, center.y + 3.2), egui::pos2(bx + 5.8, center.y + 3.2)], Stroke::new(1.3, color));
    } else {
        // Down arrow
        painter.line_segment([egui::pos2(ax, center.y - 4.2), egui::pos2(ax, center.y + 4.2)], Stroke::new(1.4, color));
        painter.line_segment([egui::pos2(ax - 2.4, center.y + 1.6), egui::pos2(ax, center.y + 4.2)], Stroke::new(1.4, color));
        painter.line_segment([egui::pos2(ax + 2.4, center.y + 1.6), egui::pos2(ax, center.y + 4.2)], Stroke::new(1.4, color));
        // Long-to-short bars
        let bx = center.x + 1.2;
        painter.line_segment([egui::pos2(bx, center.y - 3.2), egui::pos2(bx + 5.8, center.y - 3.2)], Stroke::new(1.3, color));
        painter.line_segment([egui::pos2(bx, center.y), egui::pos2(bx + 4.2, center.y)], Stroke::new(1.3, color));
        painter.line_segment([egui::pos2(bx, center.y + 3.2), egui::pos2(bx + 2.6, center.y + 3.2)], Stroke::new(1.3, color));
    }
}

pub fn draw_small_arrow(painter: &Painter, center: Pos2, up: bool, color: Color32) {
    if up {
        painter.line_segment([egui::pos2(center.x, center.y + 3.5), egui::pos2(center.x, center.y - 3.5)], Stroke::new(1.5, color));
        painter.line_segment([egui::pos2(center.x - 2.5, center.y - 1.0), egui::pos2(center.x, center.y - 3.5)], Stroke::new(1.5, color));
        painter.line_segment([egui::pos2(center.x + 2.5, center.y - 1.0), egui::pos2(center.x, center.y - 3.5)], Stroke::new(1.5, color));
    } else {
        painter.line_segment([egui::pos2(center.x, center.y - 3.5), egui::pos2(center.x, center.y + 3.5)], Stroke::new(1.5, color));
        painter.line_segment([egui::pos2(center.x - 2.5, center.y + 1.0), egui::pos2(center.x, center.y + 3.5)], Stroke::new(1.5, color));
        painter.line_segment([egui::pos2(center.x + 2.5, center.y + 1.0), egui::pos2(center.x, center.y + 3.5)], Stroke::new(1.5, color));
    }
}

/// Draws a Windows OneDrive / Google Drive style status badge at `center` with `radius`:
/// - `CloudOnly`: sky-blue cloud icon (online-only, not on PC)
/// - `LocalCached`: green outlined circle with checkmark (downloaded locally)
/// - `AlwaysLocal`: solid green circle with white checkmark (pinned always on device)
pub fn draw_cloud_status_badge(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    status: crate::fs::cloud::CloudStatus,
    with_backdrop: bool,
) {
    use crate::fs::cloud::CloudStatus;

    match status {
        CloudStatus::None => {}
        CloudStatus::CloudOnly => {
            if with_backdrop {
                painter.circle_filled(center, radius + 1.5, Color32::from_rgba_unmultiplied(18, 22, 30, 225));
                painter.circle_stroke(center, radius + 1.5, Stroke::new(0.8, Color32::from_white_alpha(35)));
            }
            let s = radius / 6.5;
            let c_col = Color32::from_rgb(95, 195, 255);
            painter.circle_filled(center + egui::vec2(-2.6 * s, 0.4 * s), 2.7 * s, c_col);
            painter.circle_filled(center + egui::vec2(0.2 * s, -1.2 * s), 3.3 * s, c_col);
            painter.circle_filled(center + egui::vec2(3.1 * s, 0.6 * s), 2.3 * s, c_col);
            painter.rect_filled(
                Rect::from_min_max(
                    center + egui::vec2(-3.8 * s, 0.3 * s),
                    center + egui::vec2(4.1 * s, 2.9 * s),
                ),
                1.2 * s,
                c_col,
            );
        }
        CloudStatus::LocalCached => {
            if with_backdrop {
                painter.circle_filled(center, radius + 0.5, Color32::from_rgba_unmultiplied(18, 22, 30, 225));
            }
            let g_col = Color32::from_rgb(95, 205, 120);
            painter.circle_stroke(center, radius * 0.88, Stroke::new(1.3, g_col));
            let s = radius / 6.5;
            painter.line_segment(
                [center + egui::vec2(-2.4 * s, 0.2 * s), center + egui::vec2(-0.5 * s, 2.2 * s)],
                Stroke::new(1.4, g_col),
            );
            painter.line_segment(
                [center + egui::vec2(-0.5 * s, 2.2 * s), center + egui::vec2(2.8 * s, -2.0 * s)],
                Stroke::new(1.4, g_col),
            );
        }
        CloudStatus::AlwaysLocal => {
            if with_backdrop {
                painter.circle_filled(center, radius + 0.8, Color32::from_rgba_unmultiplied(18, 22, 30, 225));
            }
            let g_col = Color32::from_rgb(65, 185, 95);
            painter.circle_filled(center, radius * 0.9, g_col);
            let s = radius / 6.5;
            painter.line_segment(
                [center + egui::vec2(-2.4 * s, 0.2 * s), center + egui::vec2(-0.5 * s, 2.2 * s)],
                Stroke::new(1.5, Color32::WHITE),
            );
            painter.line_segment(
                [center + egui::vec2(-0.5 * s, 2.2 * s), center + egui::vec2(2.8 * s, -2.0 * s)],
                Stroke::new(1.5, Color32::WHITE),
            );
        }
    }
}

