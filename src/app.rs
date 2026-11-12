use std::path::{Path, PathBuf};
use egui::{CentralPanel, DragAndDrop, Key, Panel, Ui};

use crate::config::{AppConfig, ViewMode};
use crate::fs::drives::AsyncDriveManager;
use crate::fs::entry::{open_file_with_default_app, FileItem};
use crate::fs::operations::{
    copy_recursively, get_unique_path, move_path, trash_path, ClipboardMode, FileClipboard,
};
use crate::fs::scanner::{read_directory, sort_items};
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::fs::watcher::DirWatcher;
use crate::ui::context_menu::{render_context_menu, ContextMenuAction, ContextMenuState};
use crate::ui::dialogs::{NewFolderModal, NotificationToast, RenameModal};
use crate::ui::quicklook::QuickLookModal;
use crate::ui::sidebar::{render_sidebar, TagEditorModal};
use crate::ui::tab_bar::{render_tab_bar, TabBarAction, TabState};
use crate::ui::topbar::render_topbar;
use crate::ui::views::{
    render_column_view, render_grid_view, render_list_view,
};

pub struct RocofileApp {
    pub config: AppConfig,
    pub tag_manager: TagManager,
    pub tabs: Vec<TabState>,
    pub active_tab_index: usize,
    pub next_tab_id: u64,
    pub quicklook: QuickLookModal,
    pub context_menu: ContextMenuState,
    pub tag_editor: TagEditorModal,
    pub thumbnail_manager: ThumbnailManager,
    pub clipboard: Option<FileClipboard>,
    pub dir_watcher: DirWatcher,
    pub new_folder_modal: NewFolderModal,
    pub rename_modal: RenameModal,
    pub toast: Option<NotificationToast>,
    pub drive_manager: AsyncDriveManager,
}

impl RocofileApp {
    pub fn new(_cc: &eframe::CreationContext) -> Self {
        let config = AppConfig::load();
        let tag_manager = TagManager::new();
        let mut dir_watcher = DirWatcher::new();
        dir_watcher.watch(&config.current_path);

        let drive_manager = AsyncDriveManager::new();

        let initial_tab = TabState::new(1, config.current_path.clone(), config.view_mode);

        let mut app = Self {
            tabs: vec![initial_tab],
            active_tab_index: 0,
            next_tab_id: 2,
            quicklook: QuickLookModal::new(),
            context_menu: ContextMenuState::default(),
            tag_editor: TagEditorModal::default(),
            thumbnail_manager: ThumbnailManager::new(),
            clipboard: None,
            dir_watcher,
            new_folder_modal: NewFolderModal::default(),
            rename_modal: RenameModal::default(),
            toast: None,
            drive_manager,
            config,
            tag_manager,
        };

        app.refresh_directory();
        app
    }

    #[inline]
    pub fn active_tab(&self) -> &TabState {
        let idx = self.active_tab_index.min(self.tabs.len().saturating_sub(1));
        &self.tabs[idx]
    }

    #[inline]
    pub fn active_tab_mut(&mut self) -> &mut TabState {
        let idx = self.active_tab_index.min(self.tabs.len().saturating_sub(1));
        &mut self.tabs[idx]
    }

    pub fn navigate_to(&mut self, new_path: PathBuf) {
        if !new_path.exists() {
            return;
        }

        let current = self.active_tab().path.clone();
        if new_path != current {
            let tab = self.active_tab_mut();
            tab.history_back.push(current);
            tab.history_forward.clear();
            tab.path = new_path.clone();
            self.config.current_path = new_path.clone();
            self.config.save();
        }

        self.dir_watcher.watch(&new_path);
        let tab = self.active_tab_mut();
        tab.active_tag_filter = None;
        tab.selected_item = None;
        self.refresh_directory();
    }

    pub fn go_back(&mut self) {
        let tab = self.active_tab_mut();
        if let Some(prev) = tab.history_back.pop() {
            let curr = tab.path.clone();
            tab.history_forward.push(curr);
            tab.path = prev.clone();
            self.config.current_path = prev.clone();
            self.config.save();
            self.dir_watcher.watch(&prev);
            self.refresh_directory();
        }
    }

    pub fn go_forward(&mut self) {
        let tab = self.active_tab_mut();
        if let Some(next) = tab.history_forward.pop() {
            let curr = tab.path.clone();
            tab.history_back.push(curr);
            tab.path = next.clone();
            self.config.current_path = next.clone();
            self.config.save();
            self.dir_watcher.watch(&next);
            self.refresh_directory();
        }
    }

    pub fn refresh_directory(&mut self) {
        let show_hidden = self.config.show_hidden;
        let sort_by = self.config.sort_by;
        let sort_ascending = self.config.sort_ascending;
        let current_path = self.active_tab().path.clone();
        let active_tag_filter = self.active_tab().active_tag_filter.clone();

        if let Some(tag_id) = &active_tag_filter {
            let paths = self.tag_manager.get_tagged_file_paths(tag_id);
            let items: Vec<FileItem> = paths.into_iter().filter_map(|p| FileItem::from_path(&p)).collect();
            let tab = self.active_tab_mut();
            tab.current_items = items;
        } else {
            let mut items = read_directory(&current_path, show_hidden);
            sort_items(&mut items, sort_by, sort_ascending);
            let tab = self.active_tab_mut();
            tab.current_items = items;
        }

        let path = current_path.clone();
        self.active_tab_mut().column_state.sync_with_path(&path, show_hidden, sort_by, sort_ascending);
    }

    pub fn filtered_items(&self) -> Vec<FileItem> {
        let tab = self.active_tab();
        if tab.search_query.trim().is_empty() {
            tab.current_items.clone()
        } else {
            let query = tab.search_query.to_lowercase();
            tab.current_items
                .iter()
                .filter(|item| item.name.to_lowercase().contains(&query))
                .cloned()
                .collect()
        }
    }

    pub fn open_tab(&mut self, path: PathBuf) {
        if !path.exists() {
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let view_mode = self.active_tab().view_mode;
        let mut new_tab = TabState::new(id, path.clone(), view_mode);

        let mut items = read_directory(&path, self.config.show_hidden);
        sort_items(&mut items, self.config.sort_by, self.config.sort_ascending);
        new_tab.current_items = items;
        new_tab.column_state.sync_with_path(&path, self.config.show_hidden, self.config.sort_by, self.config.sort_ascending);

        self.tabs.push(new_tab);
        self.active_tab_index = self.tabs.len() - 1;
        self.config.current_path = path.clone();
        self.config.save();
        self.dir_watcher.watch(&path);
    }

    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.len() <= 1 {
            let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
            self.navigate_to(home);
            return;
        }

        self.tabs.remove(index);
        if self.active_tab_index >= self.tabs.len() {
            self.active_tab_index = self.tabs.len() - 1;
        } else if index < self.active_tab_index {
            self.active_tab_index = self.active_tab_index.saturating_sub(1);
        }

        let current_path = self.active_tab().path.clone();
        let current_view_mode = self.active_tab().view_mode;
        self.config.current_path = current_path.clone();
        self.config.view_mode = current_view_mode;
        self.config.save();
        self.dir_watcher.watch(&current_path);
        self.refresh_directory();
    }

    pub fn switch_tab(&mut self, index: usize) {
        if index < self.tabs.len() && index != self.active_tab_index {
            self.active_tab_index = index;
            let current_path = self.active_tab().path.clone();
            let current_view_mode = self.active_tab().view_mode;
            self.config.current_path = current_path.clone();
            self.config.view_mode = current_view_mode;
            self.dir_watcher.watch(&current_path);
            self.refresh_directory();
        }
    }

    pub fn close_other_tabs(&mut self, keep_index: usize) {
        if keep_index < self.tabs.len() {
            let kept = self.tabs.remove(keep_index);
            self.tabs = vec![kept];
            self.active_tab_index = 0;
            let current_path = self.active_tab().path.clone();
            let current_view_mode = self.active_tab().view_mode;
            self.config.current_path = current_path.clone();
            self.config.view_mode = current_view_mode;
            self.config.save();
            self.dir_watcher.watch(&current_path);
            self.refresh_directory();
        }
    }

    pub fn duplicate_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            let mut tab_clone = self.tabs[index].clone();
            tab_clone.id = self.next_tab_id;
            self.next_tab_id += 1;
            self.tabs.insert(index + 1, tab_clone);
            self.switch_tab(index + 1);
        }
    }

    pub fn show_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(NotificationToast::new(message.into(), is_error));
    }

    pub fn perform_copy(&mut self, paths: Vec<PathBuf>) {
        let count = paths.len();
        self.clipboard = Some(FileClipboard::new(paths, ClipboardMode::Copy));
        self.show_toast(
            format!("{} copiado al portapapeles", if count == 1 { "Elemento" } else { "Elementos" }),
            false,
        );
    }

    pub fn perform_cut(&mut self, paths: Vec<PathBuf>) {
        let count = paths.len();
        self.clipboard = Some(FileClipboard::new(paths, ClipboardMode::Cut));
        self.show_toast(
            format!("{} cortado al portapapeles", if count == 1 { "Elemento" } else { "Elementos" }),
            false,
        );
    }

    pub fn perform_paste(&mut self, dest_dir: &Path) {
        let clipboard = match self.clipboard.take() {
            Some(c) => c,
            None => return,
        };

        let mut success_count = 0;
        let mut err_msg = None;

        for src in &clipboard.paths {
            if !src.exists() {
                continue;
            }
            let file_name = match src.file_name() {
                Some(n) => n,
                None => continue,
            };

            let target = dest_dir.join(file_name);

            match clipboard.mode {
                ClipboardMode::Copy => {
                    let unique_target = get_unique_path(&target);
                    if let Err(e) = copy_recursively(src, &unique_target) {
                        err_msg = Some(format!("Error al copiar: {}", e));
                    } else {
                        success_count += 1;
                    }
                }
                ClipboardMode::Cut => {
                    let unique_target = if target.exists() && &target != src {
                        get_unique_path(&target)
                    } else {
                        target
                    };
                    if let Err(e) = move_path(src, &unique_target) {
                        err_msg = Some(format!("Error al mover: {}", e));
                    } else {
                        success_count += 1;
                    }
                }
            }
        }

        // Retain clipboard if in copy mode for multiple pastes
        if clipboard.mode == ClipboardMode::Copy {
            self.clipboard = Some(clipboard);
        }

        if let Some(err) = err_msg {
            self.show_toast(err, true);
        } else if success_count > 0 {
            self.show_toast(
                format!("{} pegado correctamente", if success_count == 1 { "Elemento" } else { "Elementos" }),
                false,
            );
        }

        self.refresh_directory();
    }

    pub fn perform_trash(&mut self, path: &Path) {
        match trash_path(path) {
            Ok(()) => {
                self.show_toast("Movido a la papelera", false);
                if self.active_tab().selected_item.as_ref().map_or(false, |s| &s.path == path) {
                    self.active_tab_mut().selected_item = None;
                }
                self.refresh_directory();
            }
            Err(e) => {
                self.show_toast(e, true);
            }
        }
    }

    pub fn perform_move(&mut self, src: &Path, dest_folder: &Path) {
        if !src.exists() || !dest_folder.exists() || !dest_folder.is_dir() {
            return;
        }

        if dest_folder.starts_with(src) {
            self.show_toast("No se puede mover una carpeta dentro de sí misma", true);
            return;
        }

        let file_name = match src.file_name() {
            Some(n) => n,
            None => return,
        };

        let target = dest_folder.join(file_name);
        let unique_target = if target.exists() && &target != src {
            get_unique_path(&target)
        } else {
            target
        };

        match move_path(src, &unique_target) {
            Ok(()) => {
                let folder_name = dest_folder
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "/".to_string());
                self.show_toast(format!("Movido a {}", folder_name), false);
                self.refresh_directory();
            }
            Err(e) => {
                self.show_toast(format!("Error al mover: {}", e), true);
            }
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }

        let modifiers = ctx.input(|i| i.modifiers);

        // Ctrl / Cmd shortcuts
        if modifiers.command || modifiers.ctrl {
            // Ctrl + T: New Tab
            if ctx.input(|i| i.key_pressed(Key::T)) {
                let curr = self.active_tab().path.clone();
                self.open_tab(curr);
                return;
            }

            // Ctrl + W: Close Tab
            if ctx.input(|i| i.key_pressed(Key::W)) {
                self.close_tab(self.active_tab_index);
                return;
            }

            // Ctrl + Tab: Next Tab
            if !modifiers.shift && ctx.input(|i| i.key_pressed(Key::Tab)) {
                if self.tabs.len() > 1 {
                    let next = (self.active_tab_index + 1) % self.tabs.len();
                    self.switch_tab(next);
                }
                return;
            }

            // Ctrl + Shift + Tab: Previous Tab
            if modifiers.shift && ctx.input(|i| i.key_pressed(Key::Tab)) {
                if self.tabs.len() > 1 {
                    let prev = (self.active_tab_index + self.tabs.len() - 1) % self.tabs.len();
                    self.switch_tab(prev);
                }
                return;
            }

            // Ctrl + 1..9: Switch directly to Tab
            let numbers = [
                (1, Key::Num1), (2, Key::Num2), (3, Key::Num3),
                (4, Key::Num4), (5, Key::Num5), (6, Key::Num6),
                (7, Key::Num7), (8, Key::Num8), (9, Key::Num9),
            ];
            for (idx, key) in numbers {
                if ctx.input(|i| i.key_pressed(key)) {
                    if idx <= self.tabs.len() {
                        self.switch_tab(idx - 1);
                        return;
                    }
                }
            }

            if modifiers.shift && ctx.input(|i| i.key_pressed(Key::N)) {
                self.new_folder_modal.open(self.config.current_path.clone());
                return;
            }

            if ctx.input(|i| i.key_pressed(Key::C)) {
                if let Some(item) = &self.active_tab().selected_item {
                    let path = item.path.clone();
                    self.perform_copy(vec![path]);
                    return;
                }
            }

            if ctx.input(|i| i.key_pressed(Key::X)) {
                if let Some(item) = &self.active_tab().selected_item {
                    let path = item.path.clone();
                    self.perform_cut(vec![path]);
                    return;
                }
            }

            if ctx.input(|i| i.key_pressed(Key::V)) {
                self.perform_paste(&self.config.current_path.clone());
                return;
            }
        }

        // F2 to Rename
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            if let Some(item) = &self.active_tab().selected_item {
                let item = item.clone();
                self.rename_modal.open(item);
                return;
            }
        }

        // Delete to Trash
        if ctx.input(|i| i.key_pressed(Key::Delete)) {
            if let Some(item) = &self.active_tab().selected_item {
                let path = item.path.clone();
                self.perform_trash(&path);
                return;
            }
        }

        // Spacebar triggers Quick Look
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.active_tab().selected_item.is_none() {
                let filtered = self.filtered_items();
                if let Some(first) = filtered.into_iter().find(|i| !i.is_dir) {
                    self.active_tab_mut().selected_item = Some(first);
                }
            }
            let sel = self.active_tab().selected_item.clone();
            self.quicklook.toggle(sel);
            return;
        }

        // Enter opens folder or file
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(item) = &self.active_tab().selected_item {
                if item.is_dir {
                    let p = item.path.clone();
                    self.navigate_to(p);
                } else {
                    let p = item.path.clone();
                    open_file_with_default_app(&p);
                }
                return;
            }
        }

        // Backspace goes to parent folder
        if ctx.input(|i| i.key_pressed(Key::Backspace)) {
            if let Some(parent) = self.config.current_path.parent() {
                let p = parent.to_path_buf();
                self.navigate_to(p);
                return;
            }
        }

        // Arrow navigation
        let items = self.filtered_items();
        if !items.is_empty() {
            let current_idx = self
                .active_tab()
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
                self.active_tab_mut().selected_item = Some(item.clone());
                self.quicklook.set_file(item);
            }
        }
    }
}

impl eframe::App for RocofileApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.thumbnail_manager.update(&ctx);

        // Update async drives
        let (mounted, unmounted, drive_err) = self.drive_manager.update(&ctx);
        if let Some((drive, path)) = mounted {
            self.show_toast(format!("{} montado correctamente", drive.name), false);
            self.navigate_to(path);
        }
        if let Some(drive) = unmounted {
            self.show_toast(format!("{} desmontado", drive.name), false);
            if let Some(p) = &drive.path {
                if self.config.current_path.starts_with(p) {
                    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
                    self.navigate_to(home);
                }
            }
        }
        if let Some(err) = drive_err {
            self.show_toast(err, true);
        }

        // File system watcher check
        if self.dir_watcher.poll_changes() {
            self.refresh_directory();
            self.drive_manager.trigger_detect();
            ctx.request_repaint();
        }

        // External Drag & Drop from OS
        let dropped_files = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped_files.is_empty() {
            let mut imported = 0;
            for file in dropped_files {
                let src = file.path();
                if src.exists() {
                    if let Some(file_name) = src.file_name() {
                        let target = self.config.current_path.join(file_name);
                        let unique_target = get_unique_path(&target);
                        if copy_recursively(src, &unique_target).is_ok() {
                            imported += 1;
                        }
                    }
                }
            }
            if imported > 0 {
                self.show_toast(
                    format!("{} importado correctamente", if imported == 1 { "Elemento" } else { "Elementos" }),
                    false,
                );
                self.refresh_directory();
            }
        }

        self.handle_keyboard_shortcuts(&ctx);

        // Top Navigation Bar
        let can_back = !self.active_tab().history_back.is_empty();
        let can_fwd = !self.active_tab().history_forward.is_empty();
        let mut search_buf = self.active_tab().search_query.clone();

        Panel::top("top_panel").show(ui, |ui| {
            ui.add_space(6.0);
            let action = render_topbar(
                ui,
                &mut self.config,
                can_back,
                can_fwd,
                &mut search_buf,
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
            if action.new_folder {
                self.new_folder_modal.open(self.config.current_path.clone());
            }
        });

        self.active_tab_mut().search_query = search_buf;
        self.active_tab_mut().view_mode = self.config.view_mode;

        // Tab Bar Panel
        Panel::top("tab_bar_panel").show(ui, |ui| {
            if let Some(tab_action) = render_tab_bar(ui, &self.tabs, self.active_tab_index) {
                match tab_action {
                    TabBarAction::Select(idx) => {
                        self.switch_tab(idx);
                    }
                    TabBarAction::Close(idx) => {
                        self.close_tab(idx);
                    }
                    TabBarAction::NewTab => {
                        let curr = self.active_tab().path.clone();
                        self.open_tab(curr);
                    }
                    TabBarAction::CloseOthers(keep_idx) => {
                        self.close_other_tabs(keep_idx);
                    }
                    TabBarAction::Duplicate(idx) => {
                        self.duplicate_tab(idx);
                    }
                }
            }
        });

        // Sidebar
        let current_path = self.config.current_path.clone();
        let current_tag_filter = self.active_tab().active_tag_filter.clone();

        Panel::left("sidebar_panel")
            .resizable(true)
            .default_size(self.config.sidebar_width)
            .size_range(160.0..=320.0)
            .show(ui, |ui| {
                let action = render_sidebar(
                    ui,
                    &mut self.config,
                    &mut self.tag_manager,
                    &self.drive_manager.cloud_drives,
                    &self.drive_manager.disk_drives,
                    &current_path,
                    current_tag_filter.as_deref(),
                    &mut self.tag_editor,
                );

                if let Some(path) = action.navigate_to {
                    self.navigate_to(path);
                }

                if let Some(path) = action.open_in_new_tab {
                    self.open_tab(path);
                }

                if let Some(tag_id) = action.filter_by_tag {
                    if tag_id.is_empty() {
                        self.active_tab_mut().active_tag_filter = None;
                    } else {
                        self.active_tab_mut().active_tag_filter = Some(tag_id);
                    }
                    self.refresh_directory();
                }

                if let Some((src, dest)) = action.move_item {
                    self.perform_move(&src, &dest);
                }

                if let Some(drive) = action.mount_drive {
                    self.show_toast(format!("Montando {}...", drive.name), false);
                    self.drive_manager.request_mount(drive);
                }

                if let Some(drive) = action.unmount_drive {
                    self.show_toast(format!("Desmontando {}...", drive.name), false);
                    self.drive_manager.request_unmount(drive);
                }
            });

        // Main Content Panel
        CentralPanel::default().show(ui, |ui| {
            let full_height = ui.available_height();
            ui.set_height(full_height);

            let items = self.filtered_items();
            let sel_path_buf = self.active_tab().selected_item.as_ref().map(|i| i.path.clone());
            let sel_path = sel_path_buf.as_deref();
            let view_mode = self.active_tab().view_mode;

            match view_mode {
                ViewMode::List => {
                    let action = render_list_view(
                        ui,
                        &items,
                        sel_path,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                    );
                    if let Some(item) = action.selected {
                        self.active_tab_mut().selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(path) = action.open_in_new_tab {
                        self.open_tab(path);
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
                        self.context_menu.target_folder = self.config.current_path.clone();
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.target_folder = self.config.current_path.clone();
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((src, dest)) = action.move_item {
                        self.perform_move(&src, &dest);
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
                        self.active_tab_mut().selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(path) = action.open_in_new_tab {
                        self.open_tab(path);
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
                        self.context_menu.target_folder = self.config.current_path.clone();
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.target_folder = self.config.current_path.clone();
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((src, dest)) = action.move_item {
                        self.perform_move(&src, &dest);
                    }
                }
                ViewMode::Columns => {
                    let action = render_column_view(
                        ui,
                        &mut self.tabs[self.active_tab_index].column_state,
                        &self.config,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        self.config.show_hidden,
                    );
                    if let Some(item) = action.selected {
                        self.active_tab_mut().selected_item = Some(item.clone());
                        self.quicklook.set_file(item);
                    }
                    if let Some(path) = action.open_in_new_tab {
                        self.open_tab(path);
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
                        self.context_menu.target_folder = self.config.current_path.clone();
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some(folder) = action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.target_folder = folder;
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((src, dest)) = action.move_item {
                        self.perform_move(&src, &dest);
                    }
                    if let Some(item) = action.request_preview {
                        self.quicklook.open(item);
                    }
                }
            }
        });

        // Context Menu
        let has_clipboard = self.clipboard.is_some();
        if let Some(menu_action) = render_context_menu(&ctx, &mut self.context_menu, &mut self.tag_manager, has_clipboard) {
            match menu_action {
                ContextMenuAction::Open(item) => {
                    if item.is_dir {
                        self.navigate_to(item.path);
                    } else {
                        open_file_with_default_app(&item.path);
                    }
                }
                ContextMenuAction::OpenInNewTab(path) => {
                    self.open_tab(path);
                }
                ContextMenuAction::Preview(item) => {
                    self.quicklook.open(item);
                }
                ContextMenuAction::Copy(path) => {
                    self.perform_copy(vec![path]);
                }
                ContextMenuAction::Cut(path) => {
                    self.perform_cut(vec![path]);
                }
                ContextMenuAction::Paste(target_dir) => {
                    self.perform_paste(&target_dir);
                }
                ContextMenuAction::CopyPath(path) => {
                    ctx.copy_text(path.to_string_lossy().to_string());
                    self.show_toast("Ruta copiada al portapapeles", false);
                }
                ContextMenuAction::Rename(item) => {
                    self.rename_modal.open(item);
                }
                ContextMenuAction::Trash(path) => {
                    self.perform_trash(&path);
                }
                ContextMenuAction::AddFavorite(path) => {
                    self.config.add_favorite(path);
                    self.show_toast("Añadido a Favoritos", false);
                }
                ContextMenuAction::NewFolder(folder) => {
                    self.new_folder_modal.open(folder);
                }
                ContextMenuAction::Refresh => {
                    self.refresh_directory();
                }
            }
        }

        // Drag & Drop floating cursor indicator
        if DragAndDrop::has_payload_of_type::<PathBuf>(&ctx) {
            if let Some(pos) = ctx.pointer_interact_pos() {
                if let Some(payload) = DragAndDrop::payload::<PathBuf>(&ctx) {
                    let name = payload.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    egui::Area::new(egui::Id::unique("drag_tooltip"))
                        .fixed_pos(pos + egui::vec2(16.0, 16.0))
                        .order(egui::Order::Tooltip)
                        .show(&ctx, |ui| {
                            egui::Frame::popup(ui.style())
                                .fill(egui::Color32::from_black_alpha(210))
                                .corner_radius(egui::CornerRadius::same(6))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(40)))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("📄").size(12.0));
                                        ui.label(egui::RichText::new(name).size(12.0).color(egui::Color32::WHITE));
                                    });
                                });
                        });
                }
            }
        }

        // Overlay indication when external files from OS are hovered over window
        let has_hovered_os_files = !ctx.input(|i| i.raw.hovered_files.is_empty());
        if has_hovered_os_files {
            let screen_rect = ctx.viewport_rect();
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop_overlay")))
                .rect_filled(screen_rect, 0.0, egui::Color32::from_rgba_unmultiplied(20, 100, 200, 70));
            ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop_overlay")))
                .rect_stroke(screen_rect.shrink(10.0), 12.0, egui::Stroke::new(3.0, egui::Color32::from_rgb(100, 180, 255)), egui::StrokeKind::Inside);
        }

        // Dialog Modals
        if let Some(_new_dir) = self.new_folder_modal.ui(&ctx) {
            self.refresh_directory();
            self.show_toast("Carpeta creada", false);
        }

        if let Some(_renamed) = self.rename_modal.ui(&ctx) {
            self.refresh_directory();
            self.show_toast("Elemento renombrado", false);
        }

        // Notification Toast
        if let Some(toast) = &self.toast {
            toast.ui(&ctx);
        }

        // Quick Look Overlay Modal (Spacebar)
        self.quicklook.ui(&ctx, &self.tag_manager);

        // Custom Tag Creator / Editor Modal
        self.tag_editor.ui(&ctx, &mut self.tag_manager);
    }
}
