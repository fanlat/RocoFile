use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use chrono::{DateTime, Local};
use egui::{Color32, Id, Key, RichText, Sense};
use crate::config::AppConfig;
use crate::fs::entry::{format_size, FileItem};
use crate::fs::open_with::{
    find_apps_for_path, open_file_with_app, open_file_with_command, AppEntry, OpenWithDiscovery,
};
use crate::fs::operations::{create_folder, rename_path};
use crate::fs::tags::TagManager;
use crate::ui::icons::{draw_file_icon, draw_folder_icon};
use crate::ui::system_icons::SystemIconTheme;

#[derive(Default)]
pub struct NewFolderModal {
    pub is_open: bool,
    pub parent_dir: PathBuf,
    pub name: String,
    pub error: Option<String>,
    needs_initial_focus: bool,
}

impl NewFolderModal {
    pub fn open(&mut self, parent: PathBuf) {
        self.is_open = true;
        self.parent_dir = parent;
        self.name = "Nueva carpeta".to_string();
        self.error = None;
        self.needs_initial_focus = true;
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> Option<PathBuf> {
        if !self.is_open {
            return None;
        }

        let mut confirmed_path = None;
        let mut close = false;

        egui::Window::new("Nueva Carpeta")
            .open(&mut self.is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([340.0, 130.0])
            .min_width(300.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label("Introduce el nombre de la carpeta:");
                let output = egui::TextEdit::singleline(&mut self.name)
                    .hint_text("Nombre de carpeta")
                    .desired_width(f32::INFINITY)
                    .id_salt("new_folder_input")
                    .show(ui);

                if self.needs_initial_focus {
                    output.response.request_focus();
                    let end = self.name.chars().count();
                    let mut state = output.state.clone();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(end),
                    )));
                    state.store(ctx, output.response.id);
                    self.needs_initial_focus = false;
                }

                render_text_input_context_menu(ctx, &output, &mut self.name);

                if let Some(err) = &self.error {
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("Crear").clicked() || enter_pressed {
                        let trimmed = self.name.trim();
                        if trimmed.is_empty() {
                            self.error = Some("El nombre no puede estar vacío".to_string());
                        } else {
                            match create_folder(&self.parent_dir, trimmed) {
                                Ok(new_dir) => {
                                    confirmed_path = Some(new_dir);
                                    close = true;
                                }
                                Err(e) => {
                                    self.error = Some(format!("Error: {}", e));
                                }
                            }
                        }
                    }

                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if close {
            self.is_open = false;
            self.needs_initial_focus = false;
        }

        confirmed_path
    }
}

/// Computes the character index where initial selection should end when opening the rename modal:
/// selects the stem before the last extension for regular files (e.g. "foto" in "foto.png"),
/// or the full name for folders, extensionless files, and dotfiles (e.g. ".gitignore").
pub fn rename_initial_selection_end(name: &str, is_dir: bool) -> usize {
    let total_chars = name.chars().count();
    if is_dir || total_chars == 0 {
        return total_chars;
    }
    if let Some(dot_byte_idx) = name.rfind('.') {
        let dot_char_idx = name[..dot_byte_idx].chars().count();
        if dot_char_idx > 0 && dot_byte_idx + 1 < name.len() {
            return dot_char_idx;
        }
    }
    total_chars
}

/// Extracts the currently selected substring (if non-empty) from a `TextEdit` cursor range,
/// or returns the full text when no range is selected.
pub fn selected_or_full_text<'a>(
    text: &'a str,
    range: Option<egui::text::CCursorRange>,
) -> &'a str {
    if let Some(r) = range {
        if !r.is_empty() {
            let [min_c, max_c] = r.sorted_cursors();
            let start_byte = char_index_to_byte_offset(text, min_c.index.into());
            let end_byte = char_index_to_byte_offset(text, max_c.index.into());
            if start_byte < end_byte {
                return &text[start_byte..end_byte];
            }
        }
    }
    text
}

fn char_index_to_byte_offset(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(byte_idx, _)| byte_idx)
        .unwrap_or(text.len())
}

fn render_text_input_context_menu(
    ctx: &egui::Context,
    output: &egui::text_edit::TextEditOutput,
    buffer: &mut String,
) -> bool {
    let mut copied = false;
    let id = output.response.id;
    let current_range = output.state.cursor.char_range();

    output.response.context_menu(|ui| {
        ui.set_min_width(175.0);
        let has_selection = current_range.map_or(false, |r| !r.is_empty());

        if ui.button("Copiar (Ctrl+C)").clicked() {
            let to_copy = selected_or_full_text(buffer, current_range).to_owned();
            ctx.copy_text(to_copy);
            copied = true;
            ui.close();
        }

        if ui.button("Copiar nombre completo").clicked() {
            ctx.copy_text(buffer.clone());
            copied = true;
            ui.close();
        }

        if ui
            .add_enabled(has_selection, egui::Button::new("Cortar (Ctrl+X)"))
            .clicked()
        {
            if let Some(r) = current_range {
                let [min_c, max_c] = r.sorted_cursors();
                let start_b = char_index_to_byte_offset(buffer, min_c.index.into());
                let end_b = char_index_to_byte_offset(buffer, max_c.index.into());
                if start_b < end_b {
                    let cut_str = buffer[start_b..end_b].to_owned();
                    ctx.copy_text(cut_str);
                    buffer.replace_range(start_b..end_b, "");
                    let mut state = output.state.clone();
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::one(min_c)));
                    state.store(ctx, id);
                    copied = true;
                }
            }
            ui.close();
        }

        ui.separator();

        if ui.button("Seleccionar todo (Ctrl+A)").clicked() {
            let end = buffer.chars().count();
            let mut state = output.state.clone();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(end),
            )));
            state.store(ctx, id);
            output.response.request_focus();
            ui.close();
        }
    });

    copied
}

#[derive(Default)]
pub struct RenameModalOutcome {
    pub confirmed_path: Option<PathBuf>,
    pub copied_name: bool,
}

#[derive(Default)]
pub struct RenameModal {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub new_name: String,
    pub error: Option<String>,
    needs_initial_focus: bool,
}

impl RenameModal {
    pub fn open(&mut self, item: FileItem) {
        self.is_open = true;
        self.new_name = item.name.clone();
        self.item = Some(item);
        self.error = None;
        self.needs_initial_focus = true;
    }

    pub fn ui(&mut self, ctx: &egui::Context) -> RenameModalOutcome {
        if !self.is_open {
            return RenameModalOutcome::default();
        }

        let item = match &self.item {
            Some(i) => i.clone(),
            None => {
                self.is_open = false;
                return RenameModalOutcome::default();
            }
        };

        let mut outcome = RenameModalOutcome::default();
        let mut close = false;

        egui::Window::new("Renombrar")
            .open(&mut self.is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([400.0, 140.0])
            .min_width(320.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(format!("Nuevo nombre para \"{}\":", item.name))
                        .truncate(),
                );
                ui.add_space(4.0);

                let copy_btn_w = 68.0;
                let input_w = (ui.available_width() - copy_btn_w - 8.0).max(160.0);

                let mut current_selection = None;
                let mut input_id = None;
                ui.horizontal(|ui| {
                    let output = egui::TextEdit::singleline(&mut self.new_name)
                        .desired_width(input_w)
                        .id_salt("rename_input")
                        .show(ui);

                    if self.needs_initial_focus {
                        output.response.request_focus();
                        let sel_end = rename_initial_selection_end(&self.new_name, item.is_dir);
                        let mut state = output.state.clone();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(sel_end),
                        )));
                        state.store(ctx, output.response.id);
                        self.needs_initial_focus = false;
                    }

                    current_selection = output.state.cursor.char_range();
                    input_id = Some(output.response.id);

                    if render_text_input_context_menu(ctx, &output, &mut self.new_name) {
                        outcome.copied_name = true;
                    }

                    if ui
                        .add_sized([copy_btn_w, 22.0], egui::Button::new("Copiar"))
                        .on_hover_text("Copiar nombre (o texto seleccionado) al portapapeles")
                        .clicked()
                    {
                        let text_to_copy =
                            selected_or_full_text(&self.new_name, current_selection).to_owned();
                        ctx.copy_text(text_to_copy);
                        outcome.copied_name = true;
                        if let Some(id) = input_id {
                            ctx.memory_mut(|mem| mem.request_focus(id));
                        }
                    }
                });

                if let Some(err) = &self.error {
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("Guardar").clicked() || enter_pressed {
                        let trimmed = self.new_name.trim();
                        if trimmed.is_empty() {
                            self.error = Some("El nombre no puede estar vacío".to_string());
                        } else if trimmed == item.name {
                            close = true;
                        } else {
                            match rename_path(&item.path, trimmed) {
                                Ok(new_path) => {
                                    outcome.confirmed_path = Some(new_path);
                                    close = true;
                                }
                                Err(e) => {
                                    self.error = Some(format!("Error: {}", e));
                                }
                            }
                        }
                    }

                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if close {
            self.is_open = false;
            self.needs_initial_focus = false;
        }

        outcome
    }
}

pub struct NotificationToast {
    pub message: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

impl NotificationToast {
    pub fn new(message: String, is_error: bool) -> Self {
        Self {
            message,
            is_error,
            expires_at: Instant::now() + Duration::from_secs(3),
        }
    }

    pub fn is_expired(&self) -> bool {
        Instant::now() >= self.expires_at
    }

    pub fn ui(&self, ctx: &egui::Context) {
        if self.is_expired() {
            return;
        }

        let bg_color = if self.is_error {
            Color32::from_rgb(180, 40, 40)
        } else {
            Color32::from_rgb(30, 110, 60)
        };

        let screen_rect = ctx.viewport_rect();
        let toast_pos = egui::pos2(screen_rect.right() - 20.0, screen_rect.bottom() - 20.0);

        egui::Area::new(Id::unique("toast_notification"))
            .fixed_pos(toast_pos)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .fill(bg_color)
                    .corner_radius(egui::CornerRadius::same(6))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            let c = icon_rect.center();
                            let p = ui.painter();
                            if self.is_error {
                                // Crisp vector warning triangle with '!'
                                let top = c + egui::vec2(0.0, -7.0);
                                let bl = c + egui::vec2(-7.5, 6.0);
                                let br = c + egui::vec2(7.5, 6.0);
                                p.add(egui::Shape::convex_polygon(
                                    vec![top, br, bl],
                                    Color32::from_rgb(255, 210, 75),
                                    egui::Stroke::new(1.0, Color32::from_rgb(120, 30, 30)),
                                ));
                                p.line_segment(
                                    [c + egui::vec2(0.0, -3.2), c + egui::vec2(0.0, 1.4)],
                                    egui::Stroke::new(1.8, Color32::from_rgb(50, 20, 20)),
                                );
                                p.circle_filled(
                                    c + egui::vec2(0.0, 3.8),
                                    1.1,
                                    Color32::from_rgb(50, 20, 20),
                                );
                            } else {
                                // Crisp vector check badge
                                p.circle_filled(c, 7.5, Color32::from_white_alpha(45));
                                p.circle_stroke(c, 7.5, egui::Stroke::new(1.2, Color32::WHITE));
                                p.line_segment(
                                    [c + egui::vec2(-3.4, 0.2), c + egui::vec2(-0.8, 2.8)],
                                    egui::Stroke::new(1.8, Color32::WHITE),
                                );
                                p.line_segment(
                                    [c + egui::vec2(-0.8, 2.8), c + egui::vec2(3.8, -2.6)],
                                    egui::Stroke::new(1.8, Color32::WHITE),
                                );
                            }
                            ui.label(RichText::new(&self.message).color(Color32::WHITE).size(13.0));
                        });
                    });
            });
    }
}

#[derive(Default)]
pub struct OpenWithModal {
    pub is_open: bool,
    pub target_item: Option<FileItem>,
    pub discovery: OpenWithDiscovery,
    pub search_query: String,
    pub selected_app_id: Option<String>,
    pub custom_command: String,
    pub error: Option<String>,
    needs_initial_focus: bool,
}

impl OpenWithModal {
    pub fn open(&mut self, item: FileItem, cached_discovery: Option<OpenWithDiscovery>) {
        self.discovery = match cached_discovery {
            Some(d) => d,
            None => find_apps_for_path(&item.path),
        };
        self.selected_app_id = self
            .discovery
            .recommended_apps
            .first()
            .map(|a| a.id.clone());
        self.target_item = Some(item);
        self.search_query.clear();
        self.custom_command.clear();
        self.error = None;
        self.is_open = true;
        self.needs_initial_focus = true;
    }

    /// Returns `Some(Ok(app_name))` or `Some(Err(err_msg))` when a launch was attempted.
    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        system_icons: &mut SystemIconTheme,
    ) -> Option<Result<String, String>> {
        if !self.is_open {
            return None;
        }

        let Some(target) = self.target_item.clone() else {
            self.is_open = false;
            return None;
        };

        let mut outcome: Option<Result<String, String>> = None;
        let mut close = false;
        let mut launch_app: Option<AppEntry> = None;

        let mut is_open = self.is_open;
        egui::Window::new("Abrir con")
            .open(&mut is_open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.viewport_rect().center())
            .default_size([430.0, 440.0])
            .min_width(360.0)
            .min_height(320.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Archivo: {}", target.name))
                            .strong()
                            .size(13.0),
                    );
                    if let Some(mime) = &self.discovery.mime_type {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(mime)
                                    .size(11.0)
                                    .color(Color32::from_gray(145)),
                            );
                        });
                    }
                });

                ui.add_space(6.0);
                let search_out = egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Buscar aplicación…")
                    .desired_width(f32::INFINITY)
                    .id_salt("open_with_search_input")
                    .show(ui);
                if self.needs_initial_focus {
                    search_out.response.request_focus();
                    self.needs_initial_focus = false;
                }

                ui.add_space(6.0);
                let query = self.search_query.trim().to_lowercase();
                let matches_query = |app: &AppEntry| -> bool {
                    if query.is_empty() {
                        return true;
                    }
                    app.name.to_lowercase().contains(&query)
                        || app
                            .generic_name
                            .as_ref()
                            .map_or(false, |g| g.to_lowercase().contains(&query))
                        || app.exec.to_lowercase().contains(&query)
                };

                let rec_filtered: Vec<AppEntry> = self
                    .discovery
                    .recommended_apps
                    .iter()
                    .filter(|a| matches_query(a))
                    .cloned()
                    .collect();
                let other_filtered: Vec<AppEntry> = self
                    .discovery
                    .other_apps
                    .iter()
                    .filter(|a| matches_query(a))
                    .cloned()
                    .collect();

                egui::Frame::group(ui.style())
                    .fill(Color32::from_rgb(22, 24, 30))
                    .corner_radius(egui::CornerRadius::same(6))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if rec_filtered.is_empty() && other_filtered.is_empty() {
                                    ui.add_space(16.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            RichText::new("No se encontraron aplicaciones")
                                                .color(Color32::from_gray(140)),
                                        );
                                    });
                                    ui.add_space(16.0);
                                } else {
                                    if !rec_filtered.is_empty() {
                                        ui.label(
                                            RichText::new("APLICACIONES RECOMENDADAS / SIMILARES")
                                                .size(10.5)
                                                .strong()
                                                .color(Color32::from_rgb(130, 185, 255)),
                                        );
                                        ui.add_space(2.0);
                                        for app in &rec_filtered {
                                            let selected =
                                                self.selected_app_id.as_deref() == Some(app.id.as_str());
                                            let resp = render_modal_app_row(ui, app, selected, system_icons);
                                            if resp.clicked() {
                                                self.selected_app_id = Some(app.id.clone());
                                            }
                                            if resp.double_clicked() {
                                                launch_app = Some(app.clone());
                                            }
                                        }
                                    }

                                    if !other_filtered.is_empty() {
                                        if !rec_filtered.is_empty() {
                                            ui.add_space(6.0);
                                            ui.separator();
                                        }
                                        ui.label(
                                            RichText::new("OTRAS APLICACIONES")
                                                .size(10.5)
                                                .strong()
                                                .color(Color32::from_gray(140)),
                                        );
                                        ui.add_space(2.0);
                                        for app in &other_filtered {
                                            let selected =
                                                self.selected_app_id.as_deref() == Some(app.id.as_str());
                                            let resp = render_modal_app_row(ui, app, selected, system_icons);
                                            if resp.clicked() {
                                                self.selected_app_id = Some(app.id.clone());
                                            }
                                            if resp.double_clicked() {
                                                launch_app = Some(app.clone());
                                            }
                                        }
                                    }
                                }
                            });
                    });

                ui.add_space(8.0);
                ui.label(
                    RichText::new("O ejecutar comando personalizado:")
                        .size(11.5)
                        .color(Color32::from_gray(175)),
                );
                let cmd_out = egui::TextEdit::singleline(&mut self.custom_command)
                    .hint_text("Ej: code, gimp, vlc")
                    .desired_width(f32::INFINITY)
                    .id_salt("open_with_custom_cmd_input")
                    .show(ui);

                if let Some(err) = &self.error {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                    let has_custom = !self.custom_command.trim().is_empty();
                    let can_open = has_custom || self.selected_app_id.is_some();

                    if ui
                        .add_enabled(can_open, egui::Button::new("Abrir"))
                        .clicked()
                        || (enter_pressed && (cmd_out.response.has_focus() || can_open))
                    {
                        if has_custom {
                            let cmd_str = self.custom_command.trim().to_string();
                            match open_file_with_command(&target.path, &cmd_str) {
                                Ok(()) => {
                                    outcome = Some(Ok(cmd_str));
                                    close = true;
                                }
                                Err(e) => {
                                    self.error = Some(e);
                                }
                            }
                        } else if let Some(sel_id) = &self.selected_app_id {
                            if let Some(app) = self
                                .discovery
                                .recommended_apps
                                .iter()
                                .chain(self.discovery.other_apps.iter())
                                .find(|a| &a.id == sel_id)
                                .cloned()
                            {
                                launch_app = Some(app);
                            }
                        }
                    }

                    #[cfg(target_os = "windows")]
                    {
                        if ui.button("Diálogo de Windows…").clicked() {
                            match crate::fs::open_with::open_native_windows_open_with(&target.path) {
                                Ok(()) => close = true,
                                Err(e) => self.error = Some(e),
                            }
                        }
                    }

                    if ui.button("Cancelar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if let Some(app) = launch_app {
            match open_file_with_app(&target.path, &app) {
                Ok(()) => {
                    outcome = Some(Ok(app.name));
                    close = true;
                }
                Err(e) => {
                    self.error = Some(e);
                }
            }
        }

        if close || !is_open {
            self.is_open = false;
            self.needs_initial_focus = false;
        }

        outcome
    }
}

fn render_modal_app_row(
    ui: &mut egui::Ui,
    app: &AppEntry,
    selected: bool,
    system_icons: &mut SystemIconTheme,
) -> egui::Response {
    let height = 34.0;
    let width = ui.available_width().max(240.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());

    if selected {
        ui.painter().rect_filled(
            rect,
            4.0,
            Color32::from_rgba_unmultiplied(60, 120, 220, 110),
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            4.0,
            Color32::from_rgba_unmultiplied(60, 120, 220, 50),
        );
    }

    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 18.0, rect.center().y),
        egui::vec2(20.0, 20.0),
    );
    let mut painted_icon = false;
    if let Some(icon_name) = &app.icon {
        if let Some(tex) = system_icons.get_app_icon(ui.ctx(), icon_name) {
            SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
            painted_icon = true;
        }
    }
    if !painted_icon {
        ui.painter().rect_stroke(
            egui::Rect::from_center_size(icon_rect.center(), egui::vec2(14.0, 12.0)),
            2.0,
            egui::Stroke::new(1.2, Color32::from_gray(170)),
            egui::StrokeKind::Inside,
        );
    }

    let text_x = rect.left() + 36.0;
    if let Some(generic) = &app.generic_name {
        ui.painter().text(
            egui::pos2(text_x, rect.center().y - 6.0),
            egui::Align2::LEFT_CENTER,
            &app.name,
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
        ui.painter().text(
            egui::pos2(text_x, rect.center().y + 7.5),
            egui::Align2::LEFT_CENTER,
            generic,
            egui::FontId::proportional(10.5),
            Color32::from_gray(150),
        );
    } else {
        ui.painter().text(
            egui::pos2(text_x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            &app.name,
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }

    if app.is_default {
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            "Predeterminada",
            egui::FontId::proportional(10.5),
            Color32::from_rgb(130, 185, 255),
        );
    }

    resp
}

#[derive(Debug, Clone, Default)]
pub struct FolderStats {
    pub total_bytes: u64,
    pub file_count: usize,
    pub dir_count: usize,
}

pub fn compute_folder_stats(root: &Path) -> FolderStats {
    let mut stats = FolderStats::default();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stats.dir_count += 1;
                stack.push(p);
            } else {
                stats.file_count += 1;
                stats.total_bytes = stats.total_bytes.saturating_add(meta.len());
            }
        }
    }
    stats
}

#[derive(Default)]
pub struct PropertiesOutcome {
    pub renamed: Option<(PathBuf, PathBuf)>,
    pub icon_changed: bool,
    pub copied_path: bool,
}

pub struct PropertiesModal {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub name_input: String,
    pub custom_icon_input: String,
    pub created_str: String,
    pub modified_str: String,
    pub accessed_str: String,
    pub permissions_str: String,
    pub folder_stats: Option<FolderStats>,
    stats_rx: Option<Receiver<FolderStats>>,
    pub icon_search: String,
    theme_icons_cache_name: String,
    theme_icons_cache: Vec<String>,
    icon_picker_rx: Option<Receiver<PathBuf>>,
    pub error: Option<String>,
}

impl Default for PropertiesModal {
    fn default() -> Self {
        Self {
            is_open: false,
            item: None,
            name_input: String::new(),
            custom_icon_input: String::new(),
            created_str: String::new(),
            modified_str: String::new(),
            accessed_str: String::new(),
            permissions_str: String::new(),
            folder_stats: None,
            stats_rx: None,
            icon_search: String::new(),
            theme_icons_cache_name: String::new(),
            theme_icons_cache: Vec::new(),
            icon_picker_rx: None,
            error: None,
        }
    }
}

const PRESET_FOLDER_ICONS: &[(&str, &str)] = &[
    ("folder", "Predet."),
    ("folder-documents", "Docs"),
    ("folder-download", "Descargas"),
    ("folder-pictures", "Imágenes"),
    ("folder-music", "Música"),
    ("folder-videos", "Videos"),
    ("user-home", "Inicio"),
    ("folder-cloud", "Nube"),
    ("emblem-favorite", "Favorito"),
    ("applications-development", "Código"),
    ("applications-games", "Juegos"),
    ("preferences-system", "Sistema"),
];

impl PropertiesModal {
    pub fn open(&mut self, path: &Path, config: &AppConfig) {
        let Some(item) = FileItem::from_path(path) else {
            return;
        };

        self.name_input = item.name.clone();
        self.custom_icon_input = config
            .custom_folder_icons
            .get(&item.path)
            .cloned()
            .unwrap_or_default();

        let (created_str, modified_str, accessed_str, permissions_str) =
            read_metadata_strings(&item.path);
        self.created_str = created_str;
        self.modified_str = modified_str;
        self.accessed_str = accessed_str;
        self.permissions_str = permissions_str;
        self.error = None;
        self.folder_stats = None;
        self.stats_rx = None;
        self.icon_search.clear();
        self.icon_picker_rx = None;

        if item.is_dir {
            let (tx, rx) = mpsc::channel();
            let dir_path = item.path.clone();
            std::thread::spawn(move || {
                let stats = compute_folder_stats(&dir_path);
                let _ = tx.send(stats);
            });
            self.stats_rx = Some(rx);
        }

        self.item = Some(item);
        self.is_open = true;
    }

    pub fn ui(
        &mut self,
        ctx: &egui::Context,
        config: &mut AppConfig,
        tag_manager: &mut TagManager,
        system_icons: &mut SystemIconTheme,
    ) -> PropertiesOutcome {
        let mut outcome = PropertiesOutcome::default();
        if !self.is_open {
            return outcome;
        }

        if let Some(rx) = &self.stats_rx {
            if let Ok(stats) = rx.try_recv() {
                self.folder_stats = Some(stats);
                self.stats_rx = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }

        let Some(item) = self.item.clone() else {
            self.is_open = false;
            return outcome;
        };

        let mut is_open = self.is_open;
        let mut close = false;
        let mut apply_rename = false;

        egui::Window::new(format!("Propiedades — {}", item.name))
            .id(Id::unique("properties_modal_window"))
            .open(&mut is_open)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_size([440.0, if item.is_dir { 520.0 } else { 380.0 }])
            .min_width(380.0)
            .max_width(460.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                // Header: icon preview + editable name + type
                ui.horizontal(|ui| {
                    let (icon_rect, _) =
                        ui.allocate_exact_size(egui::vec2(52.0, 52.0), Sense::hover());
                    if let Some(tex) = system_icons.get_file_icon(ctx, &item) {
                        SystemIconTheme::paint_icon(ui.painter(), icon_rect, tex);
                    } else if item.is_dir {
                        draw_folder_icon(ui.painter(), icon_rect);
                    } else {
                        draw_file_icon(ui.painter(), icon_rect, &item);
                    }

                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let name_resp = ui.add(
                                egui::TextEdit::singleline(&mut self.name_input)
                                    .desired_width(260.0)
                                    .id_salt("properties_name_input"),
                            );
                            let name_changed = self.name_input.trim() != item.name;
                            if ui
                                .add_enabled(name_changed, egui::Button::new("Renombrar"))
                                .clicked()
                                || (name_changed
                                    && name_resp.lost_focus()
                                    && ui.input(|i| i.key_pressed(Key::Enter)))
                            {
                                apply_rename = true;
                            }
                        });
                        ui.add_space(2.0);
                        let type_label = if item.is_dir {
                            "Carpeta".to_string()
                        } else if item.extension.is_empty() {
                            item.category.display_name().to_string()
                        } else {
                            format!(
                                "{} (.{})",
                                item.category.display_name(),
                                item.extension
                            )
                        };
                        ui.label(
                            RichText::new(type_label)
                                .size(12.0)
                                .color(Color32::from_gray(165)),
                        );
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Metadata grid
                egui::Grid::new("properties_meta_grid")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        let parent_str = item
                            .path
                            .parent()
                            .map(|p| p.to_string_lossy().to_string())
                            .unwrap_or_else(|| "/".to_string());
                        ui.label(RichText::new("Ubicación:").strong().color(Color32::from_gray(180)));
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&parent_str)
                                        .size(12.0)
                                        .color(Color32::from_gray(220)),
                                )
                                .truncate(),
                            );
                            if ui
                                .small_button("Copiar")
                                .on_hover_text("Copiar ruta completa")
                                .clicked()
                            {
                                ctx.copy_text(item.path.to_string_lossy().to_string());
                                outcome.copied_path = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new("Tamaño:").strong().color(Color32::from_gray(180)));
                        if item.is_dir {
                            let size_text = if let Some(stats) = &self.folder_stats {
                                format!(
                                    "{} ({} archivos, {} carpetas)",
                                    format_size(stats.total_bytes),
                                    stats.file_count,
                                    stats.dir_count
                                )
                            } else {
                                "Calculando…".to_string()
                            };
                            ui.label(RichText::new(size_text).size(12.0));
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{} ({} bytes)",
                                    format_size(item.size),
                                    item.size
                                ))
                                .size(12.0),
                            );
                        }
                        ui.end_row();

                        ui.label(
                            RichText::new("Creación:")
                                .strong()
                                .color(Color32::from_gray(180)),
                        );
                        ui.label(RichText::new(&self.created_str).size(12.0));
                        ui.end_row();

                        ui.label(
                            RichText::new("Modificación:")
                                .strong()
                                .color(Color32::from_gray(180)),
                        );
                        ui.label(RichText::new(&self.modified_str).size(12.0));
                        ui.end_row();

                        ui.label(
                            RichText::new("Último acceso:")
                                .strong()
                                .color(Color32::from_gray(180)),
                        );
                        ui.label(RichText::new(&self.accessed_str).size(12.0));
                        ui.end_row();

                        ui.label(
                            RichText::new("Permisos:")
                                .strong()
                                .color(Color32::from_gray(180)),
                        );
                        ui.label(RichText::new(&self.permissions_str).size(12.0));
                        ui.end_row();

                        ui.label(
                            RichText::new("Atributos:")
                                .strong()
                                .color(Color32::from_gray(180)),
                        );
                        let mut attrs = Vec::new();
                        if item.is_hidden {
                            attrs.push("Oculto");
                        }
                        if item._is_symlink {
                            attrs.push("Enlace simbólico");
                        }
                        if attrs.is_empty() {
                            attrs.push("Normal");
                        }
                        ui.label(RichText::new(attrs.join(", ")).size(12.0));
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                // Tags section
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Etiquetas:").strong().color(Color32::from_gray(180)));
                    let defs = tag_manager.data.definitions.clone();
                    for def in defs {
                        let has_tag = tag_manager.has_tag(&item.path, &def.id);
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                        ui.painter().circle_filled(rect.center(), 6.0, def.to_egui_color());
                        if has_tag {
                            ui.painter().circle_stroke(
                                rect.center(),
                                7.0,
                                egui::Stroke::new(1.8, Color32::WHITE),
                            );
                        }
                        if resp.clicked() {
                            tag_manager.toggle_tag(&item.path, &def.id);
                        }
                        resp.on_hover_text(&def.name);
                    }
                });

                // Custom folder icon section
                if item.is_dir {
                    if let Some(rx) = &self.icon_picker_rx {
                        if let Ok(chosen_path) = rx.try_recv() {
                            let val_str = chosen_path.to_string_lossy().to_string();
                            self.custom_icon_input = val_str.clone();
                            config.set_custom_folder_icon(item.path.clone(), Some(val_str));
                            system_icons.sync_custom_folder_icons(&config.custom_folder_icons);
                            outcome.icon_changed = true;
                            self.icon_picker_rx = None;
                        }
                    }

                    if self.theme_icons_cache_name != system_icons.theme_name {
                        self.theme_icons_cache_name = system_icons.theme_name.clone();
                        self.theme_icons_cache = system_icons.list_theme_icons();
                    }

                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Icono de carpeta ({}):",
                                if system_icons.theme_name.is_empty() {
                                    "Sistema"
                                } else {
                                    &system_icons.theme_name
                                }
                            ))
                            .strong()
                            .color(Color32::from_gray(180)),
                        );
                        if config.custom_folder_icons.contains_key(&item.path) {
                            if ui.small_button("Restablecer").clicked() {
                                config.set_custom_folder_icon(item.path.clone(), None);
                                system_icons.sync_custom_folder_icons(&config.custom_folder_icons);
                                self.custom_icon_input.clear();
                                outcome.icon_changed = true;
                            }
                        }
                    });
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.icon_search)
                                .hint_text("Buscar en todos los iconos del tema...")
                                .desired_width(290.0)
                                .id_salt("properties_icon_theme_search"),
                        );
                        if !self.icon_search.is_empty() && ui.small_button("✕").clicked() {
                            self.icon_search.clear();
                        }
                    });
                    ui.add_space(4.0);

                    let q = self.icon_search.trim().to_lowercase();
                    let filtered_icons: Vec<String> = if q.is_empty() && self.theme_icons_cache.is_empty() {
                        PRESET_FOLDER_ICONS.iter().map(|(n, _)| (*n).to_string()).collect()
                    } else if q.is_empty() {
                        let mut all = Vec::with_capacity(self.theme_icons_cache.len() + 1);
                        all.push("folder".to_string());
                        for name in &self.theme_icons_cache {
                            if name != "folder" {
                                all.push(name.clone());
                            }
                        }
                        all
                    } else {
                        self.theme_icons_cache
                            .iter()
                            .filter(|n| n.to_lowercase().contains(&q))
                            .cloned()
                            .collect()
                    };

                    let current_custom = config.custom_folder_icons.get(&item.path).cloned();
                    const COLS: usize = 6;
                    let total_rows = filtered_icons.len().div_ceil(COLS).max(1);

                    egui::ScrollArea::vertical()
                        .id_salt("properties_all_theme_icons_scroll")
                        .max_height(175.0)
                        .show_rows(ui, 48.0, total_rows, |ui, row_range| {
                            if filtered_icons.is_empty() {
                                ui.label(
                                    RichText::new("No se encontraron iconos con ese nombre.")
                                        .size(12.0)
                                        .color(Color32::from_gray(145)),
                                );
                                return;
                            }
                            for row_idx in row_range {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let start = row_idx * COLS;
                                    let end = (start + COLS).min(filtered_icons.len());
                                    for icon_name in &filtered_icons[start..end] {
                                        let is_selected = if icon_name == "folder" {
                                            current_custom.is_none()
                                        } else {
                                            current_custom.as_deref() == Some(icon_name.as_str())
                                        };
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(58.0, 44.0),
                                            Sense::click(),
                                        );
                                        if is_selected {
                                            ui.painter().rect_filled(
                                                rect,
                                                6.0,
                                                Color32::from_rgba_unmultiplied(60, 120, 220, 110),
                                            );
                                            ui.painter().rect_stroke(
                                                rect,
                                                6.0,
                                                egui::Stroke::new(1.5, Color32::from_rgb(110, 175, 255)),
                                                egui::StrokeKind::Inside,
                                            );
                                        } else if resp.hovered() {
                                            ui.painter().rect_filled(
                                                rect,
                                                6.0,
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                                            );
                                        }

                                        let ir = egui::Rect::from_center_size(
                                            egui::pos2(rect.center().x, rect.top() + 16.0),
                                            egui::vec2(22.0, 22.0),
                                        );
                                        if let Some(tex) = system_icons.get_app_icon(ctx, icon_name) {
                                            SystemIconTheme::paint_icon(ui.painter(), ir, tex);
                                        } else {
                                            draw_folder_icon(ui.painter(), ir);
                                        }

                                        let short_label = if icon_name == "folder" {
                                            "Predet.".to_string()
                                        } else {
                                            let stripped = icon_name.strip_prefix("folder-").unwrap_or(icon_name);
                                            if stripped.chars().count() > 8 {
                                                let t: String = stripped.chars().take(7).collect();
                                                format!("{t}…")
                                            } else {
                                                stripped.to_string()
                                            }
                                        };
                                        ui.painter().text(
                                            egui::pos2(rect.center().x, rect.bottom() - 8.0),
                                            egui::Align2::CENTER_CENTER,
                                            short_label,
                                            egui::FontId::proportional(9.5),
                                            Color32::from_gray(205),
                                        );

                                        if resp.clone().on_hover_text(icon_name).clicked() {
                                            let val = if icon_name == "folder" {
                                                None
                                            } else {
                                                Some(icon_name.clone())
                                            };
                                            config.set_custom_folder_icon(item.path.clone(), val.clone());
                                            system_icons.sync_custom_folder_icons(&config.custom_folder_icons);
                                            self.custom_icon_input = val.unwrap_or_default();
                                            outcome.icon_changed = true;
                                        }
                                    }
                                });
                            }
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.custom_icon_input)
                                .hint_text("Nombre de icono o ruta (.png/.svg)")
                                .desired_width(220.0)
                                .id_salt("properties_custom_icon_input"),
                        );
                        if ui.button("Elegir archivo…").clicked() {
                            let (tx, rx) = mpsc::channel();
                            self.icon_picker_rx = Some(rx);
                            let ctx_bg = ctx.clone();
                            std::thread::spawn(move || {
                                if let Some(picked) = pick_custom_icon_file() {
                                    let _ = tx.send(picked);
                                    ctx_bg.request_repaint();
                                }
                            });
                        }
                        if ui.button("Aplicar").clicked() {
                            let trimmed = self.custom_icon_input.trim().to_string();
                            let val = if trimmed.is_empty() {
                                None
                            } else {
                                Some(trimmed)
                            };
                            config.set_custom_folder_icon(item.path.clone(), val);
                            system_icons.sync_custom_folder_icons(&config.custom_folder_icons);
                            outcome.icon_changed = true;
                        }
                    });
                }

                if let Some(err) = &self.error {
                    ui.add_space(4.0);
                    ui.colored_label(Color32::from_rgb(255, 100, 100), err);
                }

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Cerrar").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });

        if apply_rename {
            let trimmed = self.name_input.trim();
            if trimmed.is_empty() {
                self.error = Some("El nombre no puede estar vacío".to_string());
            } else {
                match rename_path(&item.path, trimmed) {
                    Ok(new_path) => {
                        config.rename_custom_folder_icon(&item.path, new_path.clone());
                        system_icons.sync_custom_folder_icons(&config.custom_folder_icons);
                        outcome.renamed = Some((item.path.clone(), new_path.clone()));
                        if let Some(updated) = FileItem::from_path(&new_path) {
                            self.name_input = updated.name.clone();
                            self.item = Some(updated);
                        }
                        self.error = None;
                    }
                    Err(e) => {
                        self.error = Some(format!("Error al renombrar: {}", e));
                    }
                }
            }
        }

        if close || !is_open {
            self.is_open = false;
            self.stats_rx = None;
        }

        outcome
    }
}

fn format_system_time(res: std::io::Result<std::time::SystemTime>) -> String {
    match res {
        Ok(t) => {
            let dt: DateTime<Local> = t.into();
            dt.format("%d/%m/%Y %H:%M:%S").to_string()
        }
        Err(_) => "No disponible".to_string(),
    }
}

fn read_metadata_strings(path: &Path) -> (String, String, String, String) {
    let Ok(meta) = std::fs::metadata(path) else {
        return (
            "No disponible".into(),
            "No disponible".into(),
            "No disponible".into(),
            "No disponible".into(),
        );
    };
    let created = format_system_time(meta.created());
    let modified = format_system_time(meta.modified());
    let accessed = format_system_time(meta.accessed());

    #[cfg(unix)]
    let perms = {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode() & 0o777;
        let rwx = |bits: u32| -> String {
            format!(
                "{}{}{}",
                if bits & 4 != 0 { 'r' } else { '-' },
                if bits & 2 != 0 { 'w' } else { '-' },
                if bits & 1 != 0 { 'x' } else { '-' },
            )
        };
        let symbolic = format!("{}{}{}", rwx((mode >> 6) & 7), rwx((mode >> 3) & 7), rwx(mode & 7));
        let ro = if meta.permissions().readonly() {
            " (Solo lectura)"
        } else {
            ""
        };
        format!("{} ({:03o}){}", symbolic, mode, ro)
    };
    #[cfg(not(unix))]
    let perms = {
        if meta.permissions().readonly() {
            "Solo lectura".to_string()
        } else {
            "Lectura y escritura".to_string()
        }
    };

    (created, modified, accessed, perms)
}

fn pick_custom_icon_file() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Seleccionar icono personalizado",
                "--file-filter=Imágenes e iconos | *.png *.svg *.jpg *.jpeg *.webp *.ico",
            ])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
        if let Ok(out) = std::process::Command::new("kdialog")
            .args([
                "--getopenfilename",
                ".",
                "*.png *.svg *.jpg *.jpeg *.webp *.ico|Imágenes e iconos",
            ])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
        None
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
