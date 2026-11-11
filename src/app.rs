use std::path::PathBuf;
use egui::{CentralPanel, Key, Panel, Ui};

use crate::config::{AppConfig, ViewMode};
use crate::fs::entry::{open_file_with_default_app, FileItem};
use crate::fs::scanner::{read_directory, sort_items};
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::ui::context_menu::{render_context_menu, ContextMenuAction, ContextMenuState};
use crate::ui::quicklook::QuickLookModal;
use crate::ui::sidebar::{render_sidebar, TagEditorModal};
use crate::ui::topbar::render_topbar;
use crate::ui::views::{
    render_column_view, render_grid_view, render_list_view, ColumnViewState,
};

pub struct ExplorerApp {
    pub config: AppConfig,
    pub tag_manager: TagManager,
    pub current_items: Vec<FileItem>,
    pub selected_item: Option<FileItem>,
    pub history_back: Vec<PathBuf>,
    pub history_forward: Vec<PathBuf>,
    pub search_query: String,
    pub active_tag_filter: Option<String>,
    pub quicklook: QuickLookModal,
    pub column_state: ColumnViewState,
    pub context_menu: ContextMenuState,
    pub tag_editor: TagEditorModal,
    pub thumbnail_manager: ThumbnailManager,
}

impl ExplorerApp {
    pub fn new(_cc: &eframe::CreationContext) -> Self {
        let config = AppConfig::load();
        let tag_manager = TagManager::new();
        let mut app = Self {
            current_items: Vec::new(),
            selected_item: None,
            history_back: Vec::new(),
            history_forward: Vec::new(),
            search_query: String::new(),
            active_tag_filter: None,
            quicklook: QuickLookModal::new(),
            column_state: ColumnViewState::default(),
            context_menu: ContextMenuState::default(),
            tag_editor: TagEditorModal::default(),
            thumbnail_manager: ThumbnailManager::new(),
            config,
            tag_manager,
        };

        app.refresh_directory();
        app
    }

    pub fn navigate_to(&mut self, new_path: PathBuf) {
        if !new_path.exists() {
            return;
        }

        if new_path != self.config.current_path {
            self.history_back.push(self.config.current_path.clone());
            self.history_forward.clear();
            self.config.current_path = new_path;
            self.config.save();
        }

        self.active_tag_filter = None;
        self.selected_item = None;
        self.refresh_directory();
    }

    pub fn go_back(&mut self) {
        if let Some(prev) = self.history_back.pop() {
            self.history_forward.push(self.config.current_path.clone());
            self.config.current_path = prev;
            self.config.save();
            self.refresh_directory();
        }
    }

    pub fn go_forward(&mut self) {
        if let Some(next) = self.history_forward.pop() {
            self.history_back.push(self.config.current_path.clone());
            self.config.current_path = next;
            self.config.save();
            self.refresh_directory();
        }
    }

    pub fn refresh_directory(&mut self) {
        if let Some(tag_id) = &self.active_tag_filter {
            let paths = self.tag_manager.get_tagged_file_paths(tag_id);
            self.current_items = paths.into_iter().filter_map(|p| FileItem::from_path(&p)).collect();
        } else {
            let mut items = read_directory(&self.config.current_path, self.config.show_hidden);
            sort_items(&mut items, self.config.sort_by, self.config.sort_ascending);
            self.current_items = items;
        }

        self.column_state.sync_with_path(&self.config.current_path, self.config.show_hidden, &self.config);
    }

    pub fn filtered_items(&self) -> Vec<FileItem> {
        if self.search_query.trim().is_empty() {
            self.current_items.clone()
        } else {
            let query = self.search_query.to_lowercase();
            self.current_items
                .iter()
                .filter(|item| item.name.to_lowercase().contains(&query))
                .cloned()
                .collect()
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        // Spacebar triggers Quick Look (only if not typing in a text field)
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.selected_item.is_none() {
                let filtered = self.filtered_items();
                if let Some(first) = filtered.into_iter().find(|i| !i.is_dir) {
                    self.selected_item = Some(first);
                }
            }
            self.quicklook.toggle(self.selected_item.clone());
        }

        // Enter opens folder or file
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(item) = &self.selected_item {
                if item.is_dir {
                    let p = item.path.clone();
                    self.navigate_to(p);
                } else {
                    open_file_with_default_app(&item.path);
                }
            }
        }

        // Backspace goes to parent folder
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Backspace)) {
            if let Some(parent) = self.config.current_path.parent() {
                let p = parent.to_path_buf();
                self.navigate_to(p);
            }
        }

        // Arrow navigation
        if !ctx.egui_wants_keyboard_input() {
            let items = self.filtered_items();
            if !items.is_empty() {
                let current_idx = self
                    .selected_item
                    .as_ref()
                    .and_then(|sel| items.iter().position(|i| i.path == sel.path));

                let new_idx = if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                    match current_idx {
                        Some(idx) => Some((idx + 1).min(items.len() - 1)),
                        None => Some(0),
                    }
                } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                    match current_idx {
                        Some(idx) => Some(idx.saturating_sub(1)),
                        None => Some(items.len().saturating_sub(1)),
                    }
                } else {
                    None
                };

                if let Some(idx) = new_idx {
                    let item = items[idx].clone();
                    self.selected_item = Some(item.clone());
                    self.quicklook.set_file(item);
                }
            }
        }
    }
}

impl eframe::App for ExplorerApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.thumbnail_manager.update(&ctx);
        self.handle_keyboard_shortcuts(&ctx);

        // Top Navigation Bar
        Panel::top("top_panel").show(ui, |ui| {
            ui.add_space(6.0);
            let action = render_topbar(
                ui,
                &mut self.config,
                !self.history_back.is_empty(),
                !self.history_forward.is_empty(),
                &mut self.search_query,
            );
            ui.add_space(6.0);

            if let Some(path) = action.navigate_to {
                self.navigate_to(path);
            }
            if action.go_back {
                self.go_back();
            }
            if action.go_forward {
                self.go_forward();
            }
            if action.toggle_hidden {
                self.refresh_directory();
            }
        });

        // Sidebar
        let current_path = self.config.current_path.clone();
        Panel::left("sidebar_panel")
            .resizable(true)
            .default_size(self.config.sidebar_width)
            .size_range(160.0..=320.0)
            .show(ui, |ui| {
                let action = render_sidebar(
                    ui,
                    &mut self.config,
                    &mut self.tag_manager,
                    &current_path,
                    self.active_tag_filter.as_deref(),
                    &mut self.tag_editor,
                );

                if let Some(path) = action.navigate_to {
                    self.navigate_to(path);
                }

                if let Some(tag_id) = action.filter_by_tag {
                    if tag_id.is_empty() {
                        self.active_tag_filter = None;
                    } else {
                        self.active_tag_filter = Some(tag_id);
                    }
                    self.refresh_directory();
                }
            });

        // Main Content Panel
        CentralPanel::default().show(ui, |ui| {
            let full_height = ui.available_height();
            ui.set_height(full_height);

            let items = self.filtered_items();
            let sel_path = self.selected_item.as_ref().map(|i| i.path.as_path());

            match self.config.view_mode {
                ViewMode::List => {
                    let action = render_list_view(
                        ui,
                        &items,
                        sel_path,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                    );
                    if let Some(item) = action.selected {
                        self.selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(item) = action.activated {
                        if item.is_dir {
                            self.navigate_to(item.path);
                        } else {
                            open_file_with_default_app(&item.path);
                        }
                    }
                    if let Some(item) = action.right_clicked {
                        self.context_menu.item = Some(item);
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                }
                ViewMode::Grid => {
                    let action = render_grid_view(
                        ui,
                        &items,
                        sel_path,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        self.config.grid_icon_size,
                    );
                    if let Some(item) = action.selected {
                        self.selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(item) = action.activated {
                        if item.is_dir {
                            self.navigate_to(item.path);
                        } else {
                            open_file_with_default_app(&item.path);
                        }
                    }
                    if let Some(item) = action.right_clicked {
                        self.context_menu.item = Some(item);
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                }
                ViewMode::Columns => {
                    let action = render_column_view(
                        ui,
                        &mut self.column_state,
                        &self.config,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        self.config.show_hidden,
                    );
                    if let Some(item) = action.selected {
                        self.selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(item) = action.activated {
                        if item.is_dir {
                            self.navigate_to(item.path);
                        } else {
                            open_file_with_default_app(&item.path);
                        }
                    }
                    if let Some(item) = action.right_clicked {
                        self.context_menu.item = Some(item);
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some(item) = action.request_preview {
                        self.quicklook.open(item);
                    }
                }
            }
        });

        // Context Menu
        if let Some(menu_action) = render_context_menu(&ctx, &mut self.context_menu, &mut self.tag_manager) {
            match menu_action {
                ContextMenuAction::Open(item) => {
                    if item.is_dir {
                        self.navigate_to(item.path);
                    } else {
                        open_file_with_default_app(&item.path);
                    }
                }
                ContextMenuAction::Preview(item) => {
                    self.quicklook.open(item);
                }
                ContextMenuAction::CopyPath(path) => {
                    ctx.copy_text(path.to_string_lossy().to_string());
                }
                ContextMenuAction::AddFavorite(path) => {
                    self.config.add_favorite(path);
                }
                ContextMenuAction::DeleteFile(path) => {
                    let _ = std::fs::remove_file(path);
                    self.refresh_directory();
                }
            }
        }

        // Quick Look Overlay Modal (Spacebar)
        self.quicklook.ui(&ctx, &self.tag_manager);

        // Custom Tag Creator / Editor Modal
        self.tag_editor.ui(&ctx, &mut self.tag_manager);
    }
}
