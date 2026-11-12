use std::path::PathBuf;
use egui::{Color32, RichText, Sense};
use crate::fs::entry::FileItem;
use crate::fs::tags::TagManager;
use crate::ui::icons::render_context_menu_item;

pub struct ContextMenuState {
    pub is_open: bool,
    pub item: Option<FileItem>,
    pub position: egui::Pos2,
    pub target_folder: PathBuf,
}

impl Default for ContextMenuState {
    fn default() -> Self {
        Self {
            is_open: false,
            item: None,
            position: egui::Pos2::ZERO,
            target_folder: PathBuf::new(),
        }
    }
}

pub enum ContextMenuAction {
    Open(FileItem),
    OpenInNewTab(PathBuf),
    Preview(FileItem),
    Copy(PathBuf),
    Cut(PathBuf),
    Paste(PathBuf),
    CopyPath(PathBuf),
    Rename(FileItem),
    Trash(PathBuf),
    AddFavorite(PathBuf),
    NewFolder(PathBuf),
    Refresh,
}

pub fn render_context_menu(
    ctx: &egui::Context,
    state: &mut ContextMenuState,
    tag_manager: &mut TagManager,
    has_clipboard: bool,
) -> Option<ContextMenuAction> {
    if !state.is_open {
        return None;
    }

    let mut action = None;
    let mut close_menu = false;

    egui::Area::new(egui::Id::unique("file_context_menu"))
        .fixed_pos(state.position)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style())
                .fill(Color32::from_rgb(26, 28, 35))
                .corner_radius(egui::CornerRadius::same(8))
                .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(35)))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 14,
                    spread: 2,
                    color: Color32::from_black_alpha(160),
                })
                .show(ui, |ui| {
                    ui.set_width(225.0);

                    if let Some(item) = &state.item {
                        let item = item.clone();
                        let display_title = if item.name.len() > 24 {
                            format!("{}…", &item.name[..22])
                        } else {
                            item.name.clone()
                        };
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new(display_title).strong().size(12.0).color(Color32::from_gray(210)));
                        });
                        ui.add_space(2.0);
                        ui.separator();

                        // Tags Section: Finder style horizontal color dots
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new("Etiquetas:").size(11.0).color(Color32::from_gray(150)));
                            let defs = tag_manager.data.definitions.clone();
                            for def in defs {
                                let has_this_tag = tag_manager.has_tag(&item.path, &def.id);
                                let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::click());

                                let color = def.to_egui_color();
                                ui.painter().circle_filled(rect.center(), 5.5, color);

                                if has_this_tag {
                                    ui.painter().circle_stroke(
                                        rect.center(),
                                        6.0,
                                        egui::Stroke::new(1.8, Color32::WHITE),
                                    );
                                }

                                if resp.clicked() {
                                    tag_manager.toggle_tag(&item.path, &def.id);
                                }

                                resp.on_hover_text(format!("Etiqueta: {}", def.name));
                            }
                        });

                        ui.separator();

                        // Item Actions with crisp vector icons
                        if render_context_menu_item(ui, "preview", "Vista Previa", Some("Espacio"), true).clicked() {
                            action = Some(ContextMenuAction::Preview(item.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "open", "Abrir", None, true).clicked() {
                            action = Some(ContextMenuAction::Open(item.clone()));
                            close_menu = true;
                        }

                        if item.is_dir {
                            if render_context_menu_item(ui, "open_in_tab", "Abrir en nueva pestaña", Some("Ctrl+T"), true).clicked() {
                                action = Some(ContextMenuAction::OpenInNewTab(item.path.clone()));
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "cut", "Cortar", Some("Ctrl+X"), true).clicked() {
                            action = Some(ContextMenuAction::Cut(item.path.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "copy", "Copiar", Some("Ctrl+C"), true).clicked() {
                            action = Some(ContextMenuAction::Copy(item.path.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "copy_path", "Copiar ruta completa", None, true).clicked() {
                            action = Some(ContextMenuAction::CopyPath(item.path.clone()));
                            close_menu = true;
                        }

                        if item.is_dir && has_clipboard {
                            if render_context_menu_item(ui, "paste", "Pegar dentro", Some("Ctrl+V"), true).clicked() {
                                action = Some(ContextMenuAction::Paste(item.path.clone()));
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "rename", "Renombrar", Some("F2"), true).clicked() {
                            action = Some(ContextMenuAction::Rename(item.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "trash", "Mover a la papelera", Some("Supr"), true).clicked() {
                            action = Some(ContextMenuAction::Trash(item.path.clone()));
                            close_menu = true;
                        }

                        if item.is_dir {
                            if render_context_menu_item(ui, "favorite", "Anclar a Favoritos", None, true).clicked() {
                                action = Some(ContextMenuAction::AddFavorite(item.path.clone()));
                                close_menu = true;
                            }
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "remove_tags", "Quitar todas las etiquetas", None, true).clicked() {
                            tag_manager.remove_all_tags_for_path(&item.path);
                            close_menu = true;
                        }
                    } else {
                        // Empty space context menu
                        let folder_name = state
                            .target_folder
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "/".to_string());
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(6.0);
                            ui.label(RichText::new(format!("📁 {}", folder_name)).strong().size(12.0).color(Color32::from_gray(210)));
                        });
                        ui.add_space(2.0);
                        ui.separator();

                        if render_context_menu_item(ui, "new_folder", "Nueva carpeta", Some("Ctrl+Shift+N"), true).clicked() {
                            action = Some(ContextMenuAction::NewFolder(state.target_folder.clone()));
                            close_menu = true;
                        }

                        if render_context_menu_item(ui, "paste", "Pegar", Some("Ctrl+V"), has_clipboard).clicked() && has_clipboard {
                            action = Some(ContextMenuAction::Paste(state.target_folder.clone()));
                            close_menu = true;
                        }

                        ui.separator();

                        if render_context_menu_item(ui, "refresh", "Actualizar", None, true).clicked() {
                            action = Some(ContextMenuAction::Refresh);
                            close_menu = true;
                        }
                    }
                });
        });

    // Close menu when clicked outside
    if ctx.input(|i| i.pointer.any_pressed()) && !ctx.egui_wants_pointer_input() {
        close_menu = true;
    }

    if close_menu {
        state.is_open = false;
    }

    action
}
