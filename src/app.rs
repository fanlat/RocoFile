use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use egui::{CentralPanel, Color32, DragAndDrop, Event, Key, Panel, RichText, Ui};

use crate::config::{AppConfig, SortBy, ViewMode};
use crate::fs::drives::AsyncDriveManager;
use crate::fs::entry::{open_file_with_default_app, FileItem};
use crate::fs::operations::{
    copy_recursively, extract_archive, get_unique_path, is_same_or_descendant, move_path,
    parse_clipboard_file_uris, trash_path, ClipboardMode, FileClipboard,
};
use crate::fs::scanner::{group_items_by_date, read_directory, sort_items};
use crate::fs::tags::TagManager;
use crate::fs::thumbnails::ThumbnailManager;
use crate::fs::watcher::DirWatcher;
use crate::os_dnd::{format_uri_list, OsDndManager};
use crate::ui::appearance::{apply_appearance_to_ctx, AppearanceModal, AppliedAppearanceState};
use crate::ui::context_menu::{render_context_menu, ContextMenuAction, ContextMenuState};
use crate::ui::dialogs::{
    NewFolderModal, NotificationToast, OpenWithModal, PropertiesModal, RenameModal,
};
use crate::ui::easter_egg::{LogoClickOutcome, RocoEasterEgg};
use crate::ui::icons::{draw_file_icon, draw_folder_icon};
use crate::ui::quicklook::QuickLookModal;
use crate::ui::sidebar::{render_sidebar, FolderTreeState, TagEditorModal};
use crate::ui::system_icons::SystemIconTheme;
use crate::ui::tab_bar::{render_tab_bar, TabBarAction, TabState};
use crate::ui::topbar::render_topbar;
use crate::ui::views::{
    compute_grid_arrow_target, render_column_view, render_grid_view, render_list_view,
    DragPayloadPaths, GridNavDirection, SelectionMode,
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
    pub folder_tree: FolderTreeState,
    pub thumbnail_manager: ThumbnailManager,
    pub clipboard: Option<FileClipboard>,
    pub last_internal_clipboard_text: Option<String>,
    pub dir_watcher: DirWatcher,
    pub new_folder_modal: NewFolderModal,
    pub rename_modal: RenameModal,
    pub open_with_modal: OpenWithModal,
    pub properties_modal: PropertiesModal,
    pub appearance_modal: AppearanceModal,
    pub last_applied_appearance: Option<AppliedAppearanceState>,
    pub toast: Option<NotificationToast>,
    pub drive_manager: AsyncDriveManager,
    pub app_icon: Option<egui::TextureHandle>,
    pub os_dnd: OsDndManager,
    pub system_icons: SystemIconTheme,
    pub extract_receivers: Vec<Receiver<Result<String, String>>>,
    pub cloud_receivers: Vec<Receiver<Result<String, String>>>,
    pub dir_scan_rx: Option<Receiver<(PathBuf, Vec<FileItem>)>>,
    pub easter_egg: RocoEasterEgg,
    pub last_grid_columns: usize,
    pub scroll_to_selection: bool,
}

impl RocofileApp {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        let config = AppConfig::load();
        let tag_manager = TagManager::new();
        let mut dir_watcher = DirWatcher::new();
        dir_watcher.watch(&config.current_path);

        let drive_manager = AsyncDriveManager::new();
        let os_dnd = OsDndManager::new(cc);
        let mut system_icons =
            SystemIconTheme::new_with_preference(config.icon_theme.as_deref());
        system_icons.sync_custom_folder_icons(&config.custom_folder_icons);

        let app_icon = image::load_from_memory(crate::APP_ICON_PNG).ok().map(|img| {
            let rgba = img.into_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            cc.egui_ctx.load_texture("rocofile_app_icon", color_image, egui::TextureOptions::LINEAR)
        });

        let initial_tab = TabState::new(1, config.current_path.clone(), config.view_mode);

        let mut app = Self {
            tabs: vec![initial_tab],
            active_tab_index: 0,
            next_tab_id: 2,
            quicklook: QuickLookModal::new(),
            context_menu: ContextMenuState::default(),
            tag_editor: TagEditorModal::default(),
            folder_tree: FolderTreeState::new(),
            thumbnail_manager: ThumbnailManager::new(),
            clipboard: None,
            last_internal_clipboard_text: None,
            dir_watcher,
            new_folder_modal: NewFolderModal::default(),
            rename_modal: RenameModal::default(),
            open_with_modal: OpenWithModal::default(),
            properties_modal: PropertiesModal::default(),
            appearance_modal: AppearanceModal::default(),
            last_applied_appearance: None,
            toast: None,
            drive_manager,
            app_icon,
            os_dnd,
            system_icons,
            extract_receivers: Vec::new(),
            cloud_receivers: Vec::new(),
            dir_scan_rx: None,
            easter_egg: RocoEasterEgg::new(),
            last_grid_columns: 1,
            scroll_to_selection: false,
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
        let is_gvfs = new_path.to_string_lossy().contains("/gvfs/");
        if !is_gvfs && !new_path.exists() {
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
        tab.clear_selection();
        self.refresh_directory();
    }

    pub fn go_back(&mut self) {
        let next_valid = {
            let tab = self.active_tab_mut();
            let mut found = None;
            while let Some(prev) = tab.history_back.pop() {
                if prev.exists() {
                    let curr = tab.path.clone();
                    tab.history_forward.push(curr);
                    tab.path = prev.clone();
                    tab.clear_selection();
                    found = Some(prev);
                    break;
                }
            }
            found
        };

        if let Some(prev) = next_valid {
            self.config.current_path = prev.clone();
            self.config.save();
            self.dir_watcher.watch(&prev);
            self.refresh_directory();
        }
    }

    pub fn go_forward(&mut self) {
        let next_valid = {
            let tab = self.active_tab_mut();
            let mut found = None;
            while let Some(next) = tab.history_forward.pop() {
                if next.exists() {
                    let curr = tab.path.clone();
                    tab.history_back.push(curr);
                    tab.path = next.clone();
                    tab.clear_selection();
                    found = Some(next);
                    break;
                }
            }
            found
        };

        if let Some(next) = next_valid {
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
            let mut items: Vec<FileItem> = paths.into_iter().filter_map(|p| FileItem::from_path(&p)).collect();
            sort_items(&mut items, sort_by, sort_ascending);
            let tab = self.active_tab_mut();
            tab.current_items = items;
        } else if current_path.to_string_lossy().contains("/gvfs/") {
            // Load remote GVfs directories (Google Drive, OneDrive, etc.) asynchronously
            // so slow network responses never freeze the UI thread.
            let (tx, rx) = mpsc::channel();
            self.dir_scan_rx = Some(rx);
            let scan_path = current_path.clone();
            std::thread::spawn(move || {
                let mut items = read_directory(&scan_path, show_hidden);
                sort_items(&mut items, sort_by, sort_ascending);
                let _ = tx.send((scan_path, items));
            });
            return;
        } else {
            self.dir_scan_rx = None;
            let mut items = read_directory(&current_path, show_hidden);
            sort_items(&mut items, sort_by, sort_ascending);
            let tab = self.active_tab_mut();
            tab.current_items = items;
        }

        let path = current_path.clone();
        let default_col_width = self.config.column_view_width;
        let tab = self.active_tab_mut();
        let preloaded = tab.current_items.clone();
        tab.column_state
            .sync_with_path(&path, show_hidden, sort_by, sort_ascending, default_col_width, Some(&preloaded));

        let mut valid_paths: HashSet<PathBuf> = tab
            .current_items
            .iter()
            .map(|i| i.path.clone())
            .collect();
        for col in &tab.column_state.columns {
            for it in &col.items {
                valid_paths.insert(it.path.clone());
            }
        }
        tab.prune_selection(&valid_paths);
        self.folder_tree.invalidate_cache();
    }

    pub fn apply_sort(&mut self) {
        let sort_by = self.config.sort_by;
        let sort_ascending = self.config.sort_ascending;
        for tab in &mut self.tabs {
            sort_items(&mut tab.current_items, sort_by, sort_ascending);
            tab.column_state.re_sort(sort_by, sort_ascending);
        }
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

    fn active_view_items(&self) -> Vec<FileItem> {
        let tab = self.active_tab();
        if tab.view_mode == ViewMode::Columns {
            if let Some(col) = tab.column_state.active_column() {
                return col.items.clone();
            }
        }
        self.filtered_items()
    }

    fn active_paste_directory(&self) -> PathBuf {
        let tab = self.active_tab();
        if tab.view_mode == ViewMode::Columns {
            if let Some(col) = tab.column_state.active_column() {
                return col.dir_path.clone();
            }
        }
        tab.path.clone()
    }

    fn selected_paths_for_action(&self) -> Vec<PathBuf> {
        let visible = self.active_view_items();
        self.active_tab().selected_paths_in_order(&visible)
    }

    fn apply_selection(&mut self, item: FileItem, mode: SelectionMode, items: &[FileItem]) {
        let tab = self.active_tab_mut();
        match mode {
            SelectionMode::Replace => {
                tab.select_single(item.clone());
                self.quicklook.set_file(item);
            }
            SelectionMode::Toggle => {
                tab.toggle_select(item, items);
                if let Some(primary) = self.active_tab().selected_item.clone() {
                    self.quicklook.set_file(primary);
                }
            }
            SelectionMode::Range => {
                tab.select_range(items, &item, false);
                self.quicklook.set_file(item);
            }
        }
    }

    fn select_all_active_view(&mut self, explicit_column: Option<usize>) {
        let view_mode = self.active_tab().view_mode;
        let items = if view_mode == ViewMode::Columns {
            let tab = self.active_tab_mut();
            if tab.column_state.columns.is_empty() {
                Vec::new()
            } else {
                let idx = explicit_column
                    .unwrap_or(tab.column_state.active_column_idx)
                    .min(tab.column_state.columns.len() - 1);
                tab.column_state.active_column_idx = idx;
                tab.column_state.columns[idx].items.clone()
            }
        } else {
            self.filtered_items()
        };

        let count = self.active_tab_mut().select_all(&items);
        if count == 0 {
            self.show_toast("No hay elementos para seleccionar", false);
        } else {
            self.show_toast(
                if count == 1 {
                    "1 elemento seleccionado".to_string()
                } else {
                    format!("{} elementos seleccionados", count)
                },
                false,
            );
        }
    }

    fn find_file_item(&self, path: &Path) -> Option<FileItem> {
        let tab = self.active_tab();
        if let Some(item) = tab.current_items.iter().find(|i| i.path == path) {
            return Some(item.clone());
        }
        for col in &tab.column_state.columns {
            if let Some(item) = col.items.iter().find(|i| i.path == path) {
                return Some(item.clone());
            }
        }
        FileItem::from_path(path)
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
        new_tab.current_items = items.clone();
        new_tab.column_state.sync_with_path(
            &path,
            self.config.show_hidden,
            self.config.sort_by,
            self.config.sort_ascending,
            self.config.column_view_width,
            Some(&items),
        );

        self.tabs.push(new_tab);
        self.active_tab_index = self.tabs.len() - 1;
        self.config.current_path = path.clone();
        self.config.save();
        self.dir_watcher.watch(&path);
    }

    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.len() <= 1 {
            let home = dirs::home_dir().unwrap_or_else(crate::fs::platform::default_root_path);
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

    fn set_file_clipboard(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>, mode: ClipboardMode) {
        if paths.is_empty() {
            return;
        }
        let count = paths.len();
        let is_cut = mode == ClipboardMode::Cut;
        let uri_list = format_uri_list(&paths);
        // Publish multi-MIME file clipboard (`text/uri-list`, `x-special/gnome-copied-files`, etc.)
        // on Wayland; only fall back to egui's plain-text clipboard if native selection isn't used
        // so egui-winit does not overwrite the multi-MIME selection at the end of the frame.
        if !self.os_dnd.set_clipboard_files(&paths, is_cut) {
            ctx.copy_text(uri_list.clone());
        }
        self.last_internal_clipboard_text = Some(uri_list.replace("\r\n", "\n"));
        self.clipboard = Some(FileClipboard::new(paths, mode));
        let msg = match (mode, count) {
            (ClipboardMode::Copy, 1) => "1 elemento copiado al portapapeles".to_string(),
            (ClipboardMode::Copy, n) => format!("{} elementos copiados al portapapeles", n),
            (ClipboardMode::Cut, 1) => "1 elemento cortado al portapapeles".to_string(),
            (ClipboardMode::Cut, n) => format!("{} elementos cortados al portapapeles", n),
        };
        self.show_toast(msg, false);
    }

    pub fn perform_copy(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        self.set_file_clipboard(ctx, paths, ClipboardMode::Copy);
    }

    pub fn perform_cut(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        self.set_file_clipboard(ctx, paths, ClipboardMode::Cut);
    }

    pub fn perform_paste(&mut self, dest_dir: &Path, external_paste_text: Option<&str>) {
        let mut from_external = false;
        let clipboard = match self.clipboard.take() {
            Some(c) => c,
            None => {
                let parsed = external_paste_text.and_then(|text| {
                    let normalized = text.replace("\r\n", "\n");
                    if self.last_internal_clipboard_text.as_deref() == Some(normalized.as_str()) {
                        return None;
                    }
                    let (mode, paths) = parse_clipboard_file_uris(text)?;
                    let existing: Vec<PathBuf> = paths.into_iter().filter(|p| p.exists()).collect();
                    if existing.is_empty() {
                        None
                    } else {
                        Some(FileClipboard::new(existing, mode))
                    }
                });
                match parsed {
                    Some(c) => {
                        from_external = true;
                        c
                    }
                    None => return,
                }
            }
        };

        let mut success_count = 0usize;
        let mut err_msg = None;
        let mut pasted_paths = Vec::new();

        for src in &clipboard.paths {
            if !src.exists() {
                continue;
            }
            if src.is_dir() && is_same_or_descendant(src, dest_dir) {
                err_msg = Some("No se puede pegar una carpeta dentro de sí misma".to_string());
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
                        pasted_paths.push(unique_target);
                    }
                }
                ClipboardMode::Cut => {
                    if src.parent() == Some(dest_dir) {
                        continue;
                    }
                    let unique_target = if target.exists() && &target != src {
                        get_unique_path(&target)
                    } else {
                        target
                    };
                    if let Err(e) = move_path(src, &unique_target) {
                        err_msg = Some(format!("Error al mover: {}", e));
                    } else {
                        success_count += 1;
                        pasted_paths.push(unique_target);
                    }
                }
            }
        }

        let mode = clipboard.mode;

        // Retain clipboard if in copy mode for multiple pastes
        if !from_external && mode == ClipboardMode::Copy {
            self.clipboard = Some(clipboard);
        }

        if let Some(err) = err_msg {
            self.show_toast(err, true);
        } else if success_count > 0 {
            let msg = match (mode, success_count) {
                (ClipboardMode::Cut, 1) => "1 elemento movido correctamente".to_string(),
                (ClipboardMode::Cut, n) => format!("{} elementos movidos correctamente", n),
                (ClipboardMode::Copy, 1) => "1 elemento pegado correctamente".to_string(),
                (ClipboardMode::Copy, n) => format!("{} elementos pegados correctamente", n),
            };
            self.show_toast(msg, false);
        }

        self.refresh_directory();

        // Highlight newly pasted items in the active view
        if !pasted_paths.is_empty() {
            let pasted_set: HashSet<PathBuf> = pasted_paths.into_iter().collect();
            let visible = self.active_view_items();
            let matching: Vec<FileItem> = visible
                .into_iter()
                .filter(|it| pasted_set.contains(&it.path))
                .collect();
            if !matching.is_empty() {
                let tab = self.active_tab_mut();
                tab.selected_paths = matching.iter().map(|i| i.path.clone()).collect();
                tab.selected_item = Some(matching[0].clone());
                tab.selection_anchor = Some(matching[0].path.clone());
            }
        }
    }

    pub fn perform_trash_many(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let mut success_count = 0usize;
        let mut last_err = None;

        for path in paths {
            match trash_path(path) {
                Ok(()) => {
                    success_count += 1;
                    self.active_tab_mut().selected_paths.remove(path);
                    if self
                        .active_tab()
                        .selected_item
                        .as_ref()
                        .map_or(false, |s| &s.path == path)
                    {
                        self.active_tab_mut().selected_item = None;
                    }
                }
                Err(e) => {
                    last_err = Some(e);
                }
            }
        }

        if let Some(err) = last_err {
            self.show_toast(err, true);
        } else if success_count > 0 {
            self.show_toast(
                if success_count == 1 {
                    "Elemento movido a la papelera".to_string()
                } else {
                    format!("{} elementos movidos a la papelera", success_count)
                },
                false,
            );
        }

        if success_count > 0 {
            self.refresh_directory();
        }
    }

    pub fn perform_extract(&mut self, ctx: &egui::Context, archive_path: PathBuf, into_subfolder: bool) {
        let name = archive_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".to_string());
        self.show_toast(format!("Extrayendo {}…", name), false);

        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let outcome = match extract_archive(&archive_path, into_subfolder) {
                Ok(dest_dir) => {
                    let msg = if into_subfolder {
                        let folder = dest_dir
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| "carpeta".to_string());
                        format!("Extraído en '{}'", folder)
                    } else {
                        format!("{} extraído correctamente", name)
                    };
                    Ok(msg)
                }
                Err(e) => Err(format!("Error al extraer: {}", e)),
            };
            let _ = tx.send(outcome);
            ctx_clone.request_repaint();
        });

        self.extract_receivers.push(rx);
    }

    pub fn perform_cloud_action(
        &mut self,
        ctx: &egui::Context,
        paths: Vec<PathBuf>,
        action: crate::fs::cloud::CloudActionKind,
    ) {
        if paths.is_empty() {
            return;
        }
        let start_msg = match action {
            crate::fs::cloud::CloudActionKind::FreeUpSpace => "Liberando espacio en la nube…",
            crate::fs::cloud::CloudActionKind::KeepAlwaysLocal => "Descargando y fijando en este dispositivo…",
            crate::fs::cloud::CloudActionKind::DownloadNow => "Descargando de la nube…",
        };
        self.show_toast(start_msg, false);

        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();

        std::thread::spawn(move || {
            let outcome = match crate::fs::cloud::execute_cloud_action(&paths, action) {
                Ok(count) => {
                    let msg = match action {
                        crate::fs::cloud::CloudActionKind::FreeUpSpace => {
                            format!("Espacio liberado ({} elemento(s) enviados a la nube)", count)
                        }
                        crate::fs::cloud::CloudActionKind::KeepAlwaysLocal => {
                            format!("Fijado localmente ({} elemento(s))", count)
                        }
                        crate::fs::cloud::CloudActionKind::DownloadNow => {
                            format!("Descargado ({} elemento(s))", count)
                        }
                    };
                    Ok(msg)
                }
                Err(err) => Err(err),
            };
            let _ = tx.send(outcome);
            ctx_clone.request_repaint();
        });

        self.cloud_receivers.push(rx);
    }

    pub fn perform_move_many(&mut self, sources: &[PathBuf], dest_folder: &Path) {
        if !dest_folder.exists() || !dest_folder.is_dir() {
            return;
        }

        let mut moved_count = 0usize;
        let mut last_err = None;

        for src in sources {
            if !src.exists() {
                continue;
            }
            if src == dest_folder || src.parent() == Some(dest_folder) {
                continue;
            }
            if src.is_dir() && is_same_or_descendant(src, dest_folder) {
                last_err = Some("No se puede mover una carpeta dentro de sí misma".to_string());
                continue;
            }

            let file_name = match src.file_name() {
                Some(n) => n,
                None => continue,
            };

            let target = dest_folder.join(file_name);
            let unique_target = if target.exists() && &target != src {
                get_unique_path(&target)
            } else {
                target
            };

            match move_path(src, &unique_target) {
                Ok(()) => {
                    moved_count += 1;
                }
                Err(e) => {
                    last_err = Some(format!("Error al mover: {}", e));
                }
            }
        }

        if let Some(err) = last_err {
            self.show_toast(err, true);
        } else if moved_count > 0 {
            let folder_name = crate::fs::platform::path_display_name(dest_folder);
            self.show_toast(
                if moved_count == 1 {
                    format!("Movido a {}", folder_name)
                } else {
                    format!("{} elementos movidos a {}", moved_count, folder_name)
                },
                false,
            );
        }

        if moved_count > 0 {
            self.refresh_directory();
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        // Only suppress file-manager shortcuts while editing text or inside a modal dialog.
        // Note: egui_wants_keyboard_input() is true whenever ANY widget (e.g. a button or
        // breadcrumb) holds focus, which would wrongly block Ctrl+A/C/X/V.
        if ctx.text_edit_focused()
            || self.new_folder_modal.is_open
            || self.rename_modal.is_open
            || self.open_with_modal.is_open
            || self.properties_modal.is_open
            || self.tag_editor.is_open
        {
            return;
        }

        let modifiers = ctx.input(|i| i.modifiers);

        // egui-winit intercepts Ctrl/Cmd+C, Ctrl/Cmd+X, and Ctrl/Cmd+V and emits
        // Event::Copy, Event::Cut, Event::Paste instead of Event::Key.
        let mut select_all_triggered = false;
        let mut copy_triggered = false;
        let mut cut_triggered = false;
        let mut paste_triggered = false;
        let mut paste_text: Option<String> = None;

        ctx.input(|i| {
            for event in &i.events {
                match event {
                    Event::Copy => copy_triggered = true,
                    Event::Cut => cut_triggered = true,
                    Event::Paste(text) => {
                        paste_triggered = true;
                        paste_text = Some(text.clone());
                    }
                    Event::PasteImage(_) => {
                        paste_triggered = true;
                    }
                    Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers: ev_mods,
                        ..
                    } if (ev_mods.command || ev_mods.ctrl) && !ev_mods.alt => {
                        if !ev_mods.shift && (*key == Key::A || *physical_key == Some(Key::A)) {
                            select_all_triggered = true;
                        } else if !ev_mods.shift && (*key == Key::C || *physical_key == Some(Key::C)) {
                            copy_triggered = true;
                        } else if !ev_mods.shift && (*key == Key::X || *physical_key == Some(Key::X)) {
                            cut_triggered = true;
                        } else if !ev_mods.shift && (*key == Key::V || *physical_key == Some(Key::V)) {
                            paste_triggered = true;
                        }
                    }
                    _ => {}
                }
            }
        });

        if select_all_triggered {
            self.select_all_active_view(None);
            return;
        }

        if copy_triggered {
            let paths = self.selected_paths_for_action();
            if !paths.is_empty() {
                self.perform_copy(ctx, paths);
            }
            return;
        }

        if cut_triggered {
            let paths = self.selected_paths_for_action();
            if !paths.is_empty() {
                self.perform_cut(ctx, paths);
            }
            return;
        }

        if paste_triggered {
            let dest = self.active_paste_directory();
            self.perform_paste(&dest, paste_text.as_deref());
            return;
        }

        // Other Ctrl / Cmd shortcuts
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
                let dest = self.active_paste_directory();
                self.new_folder_modal.open(dest);
                return;
            }
        }

        // History navigation: Alt+Left (Back), Alt+Right (Forward), Alt+Up (Parent),
        // plus standard mouse Back/Forward side buttons (Extra1 / Extra2)
        if !self.quicklook.is_open {
            let alt_back = ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::ArrowLeft));
            let mouse_back = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra1));
            if alt_back || mouse_back {
                self.go_back();
                return;
            }

            let alt_fwd = ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::ArrowRight));
            let mouse_fwd = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra2));
            if alt_fwd || mouse_fwd {
                self.go_forward();
                return;
            }

            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, Key::ArrowUp)) {
                if let Some(parent) = self.active_tab().path.parent() {
                    let p = parent.to_path_buf();
                    self.navigate_to(p);
                }
                return;
            }
        }

        // Escape: close context menu, easter egg, or clear selection
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.context_menu.is_open {
                self.context_menu.is_open = false;
                return;
            }
            if self.easter_egg.active
                && !self.quicklook.is_open
                && !self.new_folder_modal.is_open
                && !self.rename_modal.is_open
                && !self.open_with_modal.is_open
                && !self.properties_modal.is_open
                && !self.tag_editor.is_open
            {
                self.easter_egg.deactivate();
                self.show_toast("Rocoto volvió a su archivador", false);
                return;
            }
            if !self.quicklook.is_open
                && !self.new_folder_modal.is_open
                && !self.rename_modal.is_open
                && !self.open_with_modal.is_open
                && !self.properties_modal.is_open
                && !self.tag_editor.is_open
            {
                self.active_tab_mut().clear_selection();
                return;
            }
        }

        // Alt+Enter for Properties
        if modifiers.alt && ctx.input(|i| i.key_pressed(Key::Enter)) {
            let target_path = self
                .active_tab()
                .selected_item
                .as_ref()
                .map(|it| it.path.clone())
                .unwrap_or_else(|| self.active_tab().path.clone());
            self.properties_modal.open(&target_path, &self.config);
            return;
        }

        // F2 to Rename (only when a single item is selected)
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            if self.active_tab().selected_count() <= 1 {
                if let Some(item) = &self.active_tab().selected_item {
                    let item = item.clone();
                    self.rename_modal.open(item);
                    return;
                }
            }
        }

        // Delete to Trash (supports multi-selection)
        if ctx.input(|i| i.key_pressed(Key::Delete)) {
            let paths = self.selected_paths_for_action();
            if !paths.is_empty() {
                self.perform_trash_many(&paths);
                return;
            }
        }

        // Spacebar triggers Quick Look
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            if self.active_tab().selected_item.is_none() {
                let items = self.active_view_items();
                if let Some(first) = items.into_iter().find(|i| !i.is_dir) {
                    self.active_tab_mut().select_single(first);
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
            if let Some(parent) = self.active_tab().path.parent() {
                let p = parent.to_path_buf();
                self.navigate_to(p);
                return;
            }
        }

        // Arrow navigation (view-aware 2D grid, Miller columns, and list; Shift extends multi-selection)
        if !modifiers.alt && !modifiers.ctrl && !modifiers.command {
            let arrow_dir = if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
                Some(GridNavDirection::Down)
            } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
                Some(GridNavDirection::Up)
            } else if ctx.input(|i| i.key_pressed(Key::ArrowRight)) {
                Some(GridNavDirection::Right)
            } else if ctx.input(|i| i.key_pressed(Key::ArrowLeft)) {
                Some(GridNavDirection::Left)
            } else {
                None
            };

            if let Some(dir) = arrow_dir {
                let view_mode = self.active_tab().view_mode;
                match view_mode {
                    ViewMode::Grid => {
                        let items = self.filtered_items();
                        if !items.is_empty() {
                            let current_idx = self
                                .active_tab()
                                .selected_item
                                .as_ref()
                                .and_then(|sel| items.iter().position(|i| i.path == sel.path));
                            let section_sizes: Vec<usize> = if self.config.sort_by == SortBy::Date {
                                group_items_by_date(&items)
                                    .into_iter()
                                    .map(|(_, grp)| grp.len())
                                    .collect()
                            } else {
                                vec![items.len()]
                            };
                            if let Some(idx) = compute_grid_arrow_target(
                                current_idx,
                                &section_sizes,
                                self.last_grid_columns,
                                dir,
                            ) {
                                let item = items[idx].clone();
                                if modifiers.shift {
                                    self.active_tab_mut().select_range(&items, &item, false);
                                } else {
                                    self.active_tab_mut().select_single(item.clone());
                                }
                                self.quicklook.set_file(item);
                                self.scroll_to_selection = true;
                            }
                        }
                    }
                    ViewMode::List => {
                        let items = self.filtered_items();
                        if !items.is_empty() {
                            let current_idx = self
                                .active_tab()
                                .selected_item
                                .as_ref()
                                .and_then(|sel| items.iter().position(|i| i.path == sel.path));
                            let new_idx = match dir {
                                GridNavDirection::Down => match current_idx {
                                    Some(idx) => Some((idx + 1).min(items.len() - 1)),
                                    None => Some(0),
                                },
                                GridNavDirection::Up => match current_idx {
                                    Some(idx) => Some(idx.saturating_sub(1)),
                                    None => Some(items.len().saturating_sub(1)),
                                },
                                GridNavDirection::Left | GridNavDirection::Right => None,
                            };
                            if let Some(idx) = new_idx {
                                let item = items[idx].clone();
                                if modifiers.shift {
                                    self.active_tab_mut().select_range(&items, &item, false);
                                } else {
                                    self.active_tab_mut().select_single(item.clone());
                                }
                                self.quicklook.set_file(item);
                                self.scroll_to_selection = true;
                            }
                        }
                    }
                    ViewMode::Columns => {
                        let show_hidden = self.config.show_hidden;
                        let sort_by = self.config.sort_by;
                        let sort_ascending = self.config.sort_ascending;
                        let default_col_w = self.config.column_view_width;

                        match dir {
                            GridNavDirection::Up | GridNavDirection::Down => {
                                let items = self.active_view_items();
                                if !items.is_empty() {
                                    let current_idx = self
                                        .active_tab()
                                        .selected_item
                                        .as_ref()
                                        .and_then(|sel| items.iter().position(|i| i.path == sel.path));
                                    let new_idx = match dir {
                                        GridNavDirection::Down => match current_idx {
                                            Some(idx) => Some((idx + 1).min(items.len() - 1)),
                                            None => Some(0),
                                        },
                                        GridNavDirection::Up => match current_idx {
                                            Some(idx) => Some(idx.saturating_sub(1)),
                                            None => Some(items.len().saturating_sub(1)),
                                        },
                                        _ => None,
                                    };
                                    if let Some(idx) = new_idx {
                                        let item = items[idx].clone();
                                        let active_col = self.active_tab().column_state.active_column_idx;
                                        if modifiers.shift {
                                            self.active_tab_mut().select_range(&items, &item, false);
                                        } else {
                                            self.active_tab_mut().select_single(item.clone());
                                            self.active_tab_mut()
                                                .column_state
                                                .open_or_clear_for_item(
                                                    active_col,
                                                    &item,
                                                    show_hidden,
                                                    sort_by,
                                                    sort_ascending,
                                                    default_col_w,
                                                );
                                        }
                                        self.quicklook.set_file(item);
                                        self.scroll_to_selection = true;
                                    }
                                }
                            }
                            GridNavDirection::Right => {
                                let active_col = self.active_tab().column_state.active_column_idx;
                                let selected_dir = self
                                    .active_tab()
                                    .selected_item
                                    .clone()
                                    .filter(|i| i.is_dir);
                                if let Some(dir_item) = selected_dir {
                                    let tab = self.active_tab_mut();
                                    tab.column_state.open_or_clear_for_item(
                                        active_col,
                                        &dir_item,
                                        show_hidden,
                                        sort_by,
                                        sort_ascending,
                                        default_col_w,
                                    );
                                    let next_col = active_col + 1;
                                    if next_col < tab.column_state.columns.len() {
                                        tab.column_state.active_column_idx = next_col;
                                        if let Some(first_item) =
                                            tab.column_state.columns[next_col].items.first().cloned()
                                        {
                                            tab.select_single(first_item.clone());
                                            tab.column_state.open_or_clear_for_item(
                                                next_col,
                                                &first_item,
                                                show_hidden,
                                                sort_by,
                                                sort_ascending,
                                                default_col_w,
                                            );
                                            self.quicklook.set_file(first_item);
                                            self.scroll_to_selection = true;
                                        }
                                    }
                                }
                            }
                            GridNavDirection::Left => {
                                let active_col = self.active_tab().column_state.active_column_idx;
                                if active_col > 0 {
                                    let prev_col = active_col - 1;
                                    let tab = self.active_tab_mut();
                                    tab.column_state.active_column_idx = prev_col;
                                    let target_item = tab.column_state.columns.get(prev_col).and_then(|c| {
                                        c.selected_path
                                            .as_ref()
                                            .and_then(|sp| c.items.iter().find(|it| &it.path == sp))
                                            .or_else(|| c.items.first())
                                            .cloned()
                                    });
                                    if let Some(item) = target_item {
                                        tab.select_single(item.clone());
                                        self.quicklook.set_file(item);
                                        self.scroll_to_selection = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for RocofileApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_appearance_to_ctx(
            &ctx,
            &self.config.appearance,
            &mut self.last_applied_appearance,
        );
        self.os_dnd.poll();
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
                    let home = dirs::home_dir().unwrap_or_else(crate::fs::platform::default_root_path);
                    self.navigate_to(home);
                }
            }
        }
        if let Some(err) = drive_err {
            self.show_toast(err, true);
        }

        // Poll background archive extractions
        let mut finished_extracts = Vec::new();
        self.extract_receivers.retain(|rx| match rx.try_recv() {
            Ok(res) => {
                finished_extracts.push(res);
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => false,
        });
        if !finished_extracts.is_empty() {
            for res in finished_extracts {
                match res {
                    Ok(msg) => self.show_toast(msg, false),
                    Err(err) => self.show_toast(err, true),
                }
            }
            self.refresh_directory();
        }

        // Poll background cloud status operations
        let mut finished_cloud = Vec::new();
        self.cloud_receivers.retain(|rx| match rx.try_recv() {
            Ok(res) => {
                finished_cloud.push(res);
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            Err(mpsc::TryRecvError::Disconnected) => false,
        });
        if !finished_cloud.is_empty() {
            for res in finished_cloud {
                match res {
                    Ok(msg) => self.show_toast(msg, false),
                    Err(err) => self.show_toast(err, true),
                }
            }
            self.refresh_directory();
        }

        // File system watcher check
        if self.dir_watcher.poll_changes() {
            self.refresh_directory();
            self.drive_manager.trigger_detect();
            ctx.request_repaint();
        }

        // Poll async directory scan (used for remote GVfs mounts like Google Drive / OneDrive)
        if let Some(rx) = &self.dir_scan_rx {
            match rx.try_recv() {
                Ok((scanned_path, items)) => {
                    self.dir_scan_rx = None;
                    if self.active_tab().path == scanned_path {
                        let show_hidden = self.config.show_hidden;
                        let sort_by = self.config.sort_by;
                        let sort_ascending = self.config.sort_ascending;
                        let default_col_width = self.config.column_view_width;
                        let tab = self.active_tab_mut();
                        tab.current_items = items.clone();
                        tab.column_state.sync_with_path(
                            &scanned_path,
                            show_hidden,
                            sort_by,
                            sort_ascending,
                            default_col_width,
                            Some(&items),
                        );
                    }
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.dir_scan_rx = None;
                }
            }
        }

        // External Drag & Drop from OS
        let dropped_files = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped_files.is_empty() {
            let mut imported = 0;
            for file in dropped_files {
                let src = file.path();
                if src.exists() {
                    if src.parent() == Some(self.config.current_path.as_path())
                        || src == self.config.current_path.as_path()
                    {
                        continue;
                    }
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
                &self.drive_manager.cloud_drives,
            );
            ui.add_space(6.0);

            if let Some(path) = action.navigate_to {
                self.navigate_to(path);
            }
            if let Some(path) = action.open_in_new_tab {
                self.open_tab(path);
            }
            if let Some(path) = action.copy_path {
                ctx.copy_text(path.to_string_lossy().to_string());
                self.show_toast("Ruta copiada al portapapeles", false);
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
            if action.toggle_favorite {
                let current = self.config.current_path.clone();
                if self.config.favorites.contains(&current) {
                    self.config.remove_favorite(&current);
                    self.show_toast("Eliminado de Favoritos", false);
                } else {
                    self.config.add_favorite(current);
                    self.show_toast("Añadido a Favoritos", false);
                }
            }
            if action.new_folder {
                self.new_folder_modal.open(self.config.current_path.clone());
            }
            if action.sort_changed {
                self.apply_sort();
            }
            if let Some((sources, dest)) = action.move_items {
                self.perform_move_many(&sources, &dest);
            }
            if action.open_appearance {
                self.appearance_modal.open();
            }
            if action.cloud_free_current_folder {
                let current = self.config.current_path.clone();
                self.perform_cloud_action(
                    &ctx,
                    vec![current],
                    crate::fs::cloud::CloudActionKind::FreeUpSpace,
                );
            }
            if action.cloud_keep_current_folder {
                let current = self.config.current_path.clone();
                self.perform_cloud_action(
                    &ctx,
                    vec![current],
                    crate::fs::cloud::CloudActionKind::KeepAlwaysLocal,
                );
            }
        });

        self.active_tab_mut().search_query = search_buf;
        self.active_tab_mut().view_mode = self.config.view_mode;

        // Tab Bar Panel
        Panel::top("tab_bar_panel").show(ui, |ui| {
            if let Some(tab_action) = render_tab_bar(
                ui,
                &self.tabs,
                self.active_tab_index,
                &self.config.appearance,
            ) {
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

        // Bottom Status Bar (full-width: folder summary, selection count/size, clipboard indicator)
        let active_items_for_status = self.active_view_items();
        let total_items_count = active_items_for_status.len();
        let total_folders = active_items_for_status.iter().filter(|i| i.is_dir).count();
        let total_files = total_items_count - total_folders;
        let total_file_bytes: u64 = active_items_for_status
            .iter()
            .filter(|i| !i.is_dir)
            .map(|i| i.size)
            .sum();

        let selected_count = self.active_tab().selected_count();
        let selected_file_bytes: u64 = if selected_count > 0 {
            let sel_set = &self.active_tab().selected_paths;
            active_items_for_status
                .iter()
                .filter(|i| !i.is_dir && sel_set.contains(&i.path))
                .map(|i| i.size)
                .sum()
        } else {
            0
        };
        let clipboard_summary = self
            .clipboard
            .as_ref()
            .map(|cb| (cb.paths.len(), cb.mode));

        let folder_summary = if total_items_count == 0 {
            "Carpeta vacía".to_string()
        } else {
            let total_label = if total_items_count == 1 {
                "1 elemento".to_string()
            } else {
                format!("{} elementos", total_items_count)
            };
            let mut details = Vec::new();
            if total_folders > 0 {
                details.push(if total_folders == 1 {
                    "1 carpeta".to_string()
                } else {
                    format!("{} carpetas", total_folders)
                });
            }
            if total_files > 0 {
                let files_part = if total_files == 1 {
                    "1 archivo".to_string()
                } else {
                    format!("{} archivos", total_files)
                };
                details.push(format!("{} · {}", files_part, format_status_bytes(total_file_bytes)));
            }
            if details.is_empty() {
                total_label
            } else {
                format!("{} ({})", total_label, details.join(", "))
            }
        };

        let mut status_select_all = false;
        let mut status_clear_selection = false;
        let mut status_paste = false;
        let mut status_clear_clipboard = false;

        Panel::bottom("status_bar_panel")
            .exact_size(26.0)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(17, 18, 22))
                    .inner_margin(egui::Margin::symmetric(12, 4))
                    .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(20))),
            )
            .show(ui, |ui| {
                let compact_status = ui.available_width() < 760.0;
                ui.horizontal_centered(|ui| {
                    let display_folder_summary = if compact_status && total_items_count > 0 {
                        if total_items_count == 1 {
                            "1 elemento".to_string()
                        } else {
                            format!("{} elementos", total_items_count)
                        }
                    } else {
                        folder_summary.clone()
                    };

                    ui.label(
                        RichText::new(&display_folder_summary)
                            .size(11.5)
                            .color(Color32::from_gray(170)),
                    )
                    .on_hover_text(&folder_summary);

                    if selected_count > 0 {
                        ui.label(RichText::new("•").size(11.5).color(Color32::from_gray(100)));
                        let sel_label = if selected_file_bytes > 0 {
                            let size_str = format_status_bytes(selected_file_bytes);
                            if selected_count == 1 {
                                format!("1 seleccionado ({})", size_str)
                            } else {
                                format!("{} seleccionados ({})", selected_count, size_str)
                            }
                        } else if selected_count == 1 {
                            "1 seleccionado".to_string()
                        } else {
                            format!("{} seleccionados", selected_count)
                        };
                        ui.label(
                            RichText::new(sel_label)
                                .size(11.5)
                                .strong()
                                .color(Color32::from_rgb(120, 190, 255)),
                        );

                        if !compact_status {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Deseleccionar")
                                            .size(10.5)
                                            .color(Color32::from_gray(175)),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Limpiar selección (Esc)")
                                .clicked()
                            {
                                status_clear_selection = true;
                            }
                        }
                    }

                    if total_items_count > 0 && selected_count < total_items_count && !compact_status {
                        ui.label(RichText::new("•").size(11.5).color(Color32::from_gray(90)));
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Seleccionar todo (Ctrl+A)")
                                        .size(11.0)
                                        .color(Color32::from_gray(150)),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            status_select_all = true;
                        }
                    }

                    if let Some((cb_count, cb_mode)) = clipboard_summary {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×")
                                            .size(12.0)
                                            .color(Color32::from_gray(160)),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Vaciar portapapeles")
                                .clicked()
                            {
                                status_clear_clipboard = true;
                            }

                            let (pill_color, verb) = match cb_mode {
                                ClipboardMode::Copy => (Color32::from_rgb(120, 190, 255), "copiar"),
                                ClipboardMode::Cut => (Color32::from_rgb(255, 185, 85), "mover"),
                            };
                            let text = if compact_status {
                                format!("Pegar {} (Ctrl+V)", cb_count)
                            } else if cb_count == 1 {
                                format!("Portapapeles: 1 para {} (Ctrl+V)", verb)
                            } else {
                                format!("Portapapeles: {} para {} (Ctrl+V)", cb_count, verb)
                            };
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(text).size(11.0).color(pill_color))
                                        .frame(false),
                                )
                                .on_hover_text("Clic para pegar aquí (Ctrl+V)")
                                .clicked()
                            {
                                status_paste = true;
                            }
                        });
                    }
                });
            });

        if status_select_all {
            self.select_all_active_view(None);
        }
        if status_clear_selection {
            self.active_tab_mut().clear_selection();
        }
        if status_clear_clipboard {
            self.clipboard = None;
        }
        if status_paste {
            let dest = self.active_paste_directory();
            self.perform_paste(&dest, None);
        }

        // Sidebar
        let current_path = self.config.current_path.clone();
        let current_tag_filter = self.active_tab().active_tag_filter.clone();

        Panel::left("sidebar_panel")
            .resizable(true)
            .default_size(self.config.sidebar_width)
            .size_range(140.0..=320.0)
            .show(ui, |ui| {
                let action = render_sidebar(
                    ui,
                    &mut self.config,
                    &mut self.tag_manager,
                    &mut self.folder_tree,
                    &self.drive_manager.cloud_drives,
                    &self.drive_manager.disk_drives,
                    &current_path,
                    current_tag_filter.as_deref(),
                    &mut self.tag_editor,
                    self.app_icon.as_ref(),
                    &mut self.system_icons,
                    self.easter_egg.active,
                    self.easter_egg.logo_bounce_offset(),
                );

                if let Some(origin) = action.logo_clicked {
                    match self.easter_egg.register_logo_click(origin) {
                        LogoClickOutcome::Hint(msg) => {
                            self.show_toast(msg, false);
                        }
                        LogoClickOutcome::Activated => {
                            self.show_toast("¡Modo Rocoto activado! Persigue el láser", false);
                        }
                        LogoClickOutcome::Deactivated => {
                            self.show_toast("Rocoto volvió a su archivador", false);
                        }
                        LogoClickOutcome::None => {}
                    }
                }

                if let Some(path) = action.navigate_to {
                    self.navigate_to(path);
                }

                if let Some(path) = action.open_in_new_tab {
                    self.open_tab(path);
                }

                if let Some(path) = action.add_favorite {
                    self.config.add_favorite(path);
                    self.config.save();
                    self.show_toast("Añadido a Favoritos", false);
                }

                if let Some(path) = action.open_properties {
                    self.properties_modal.open(&path, &self.config);
                }

                if let Some(tag_id) = action.filter_by_tag {
                    if tag_id.is_empty() {
                        self.active_tab_mut().active_tag_filter = None;
                    } else {
                        self.active_tab_mut().active_tag_filter = Some(tag_id);
                    }
                    self.active_tab_mut().clear_selection();
                    self.refresh_directory();
                }

                if let Some((sources, dest)) = action.move_items {
                    self.perform_move_many(&sources, &dest);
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
            let selected_paths_snapshot = self.active_tab().selected_paths.clone();
            let scroll_to_path = if self.scroll_to_selection {
                self.active_tab().selected_item.as_ref().map(|i| i.path.clone())
            } else {
                None
            };
            self.scroll_to_selection = false;
            let view_mode = self.active_tab().view_mode;

            match view_mode {
                ViewMode::List => {
                    let action = render_list_view(
                        ui,
                        &items,
                        &selected_paths_snapshot,
                        scroll_to_path.as_deref(),
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        &mut self.system_icons,
                        self.config.sort_by,
                        self.config.sort_ascending,
                        &mut self.config.list_column_widths,
                        &self.drive_manager.cloud_drives,
                    );
                    if action.columns_changed {
                        self.config.save();
                    }
                    if let Some(sort_col) = action.sort_by_clicked {
                        self.config.set_sort(sort_col);
                        self.apply_sort();
                    }
                    if let Some((item, mode)) = action.selected {
                        self.apply_selection(item, mode, &items);
                    }
                    if action.empty_space_clicked {
                        self.active_tab_mut().clear_selection();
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
                        if !self.active_tab().is_selected(&item.path) {
                            self.active_tab_mut().select_single(item.clone());
                            self.quicklook.set_file(item.clone());
                        }
                        self.context_menu.item = Some(item);
                        self.context_menu.selected_paths = self.selected_paths_for_action();
                        self.context_menu.target_folder = self.active_tab().path.clone();
                        self.context_menu.target_column_idx = None;
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.selected_paths.clear();
                        self.context_menu.target_folder = self.active_tab().path.clone();
                        self.context_menu.target_column_idx = None;
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((sources, dest)) = action.move_items {
                        self.perform_move_many(&sources, &dest);
                    }
                }
                ViewMode::Grid => {
                    let action = render_grid_view(
                        ui,
                        &items,
                        &selected_paths_snapshot,
                        scroll_to_path.as_deref(),
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        &mut self.system_icons,
                        self.config.grid_icon_size,
                        self.config.sort_by,
                        &self.drive_manager.cloud_drives,
                    );
                    self.last_grid_columns = action.columns.max(1);
                    if let Some((item, mode)) = action.selected {
                        self.apply_selection(item, mode, &items);
                    }
                    if action.empty_space_clicked {
                        self.active_tab_mut().clear_selection();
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
                        if !self.active_tab().is_selected(&item.path) {
                            self.active_tab_mut().select_single(item.clone());
                            self.quicklook.set_file(item.clone());
                        }
                        self.context_menu.item = Some(item);
                        self.context_menu.selected_paths = self.selected_paths_for_action();
                        self.context_menu.target_folder = self.active_tab().path.clone();
                        self.context_menu.target_column_idx = None;
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.selected_paths.clear();
                        self.context_menu.target_folder = self.active_tab().path.clone();
                        self.context_menu.target_column_idx = None;
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((sources, dest)) = action.move_items {
                        self.perform_move_many(&sources, &dest);
                    }
                }
                ViewMode::Columns => {
                    let action = render_column_view(
                        ui,
                        &mut self.tabs[self.active_tab_index].column_state,
                        &selected_paths_snapshot,
                        scroll_to_path.as_deref(),
                        &self.config,
                        &self.tag_manager,
                        &mut self.thumbnail_manager,
                        &mut self.system_icons,
                        self.config.show_hidden,
                        &self.drive_manager.cloud_drives,
                    );
                    if let Some((col_idx, item, mode)) = action.selected {
                        let col_items = self
                            .active_tab()
                            .column_state
                            .columns
                            .get(col_idx)
                            .map(|c| c.items.clone())
                            .unwrap_or_default();
                        self.apply_selection(item, mode, &col_items);
                    }
                    if action.empty_space_clicked.is_some() {
                        self.active_tab_mut().clear_selection();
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
                    if let Some((col_idx, item)) = action.right_clicked {
                        if !self.active_tab().is_selected(&item.path) {
                            self.active_tab_mut().select_single(item.clone());
                            self.quicklook.set_file(item.clone());
                        }
                        let col_dir = self
                            .active_tab()
                            .column_state
                            .columns
                            .get(col_idx)
                            .map(|c| c.dir_path.clone())
                            .unwrap_or_else(|| self.active_tab().path.clone());
                        self.context_menu.item = Some(item);
                        self.context_menu.selected_paths = self.selected_paths_for_action();
                        self.context_menu.target_folder = col_dir;
                        self.context_menu.target_column_idx = Some(col_idx);
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((col_idx, folder)) = action.empty_space_right_clicked {
                        self.context_menu.item = None;
                        self.context_menu.selected_paths.clear();
                        self.context_menu.target_folder = folder;
                        self.context_menu.target_column_idx = Some(col_idx);
                        self.context_menu.position = ui.input(|i| i.pointer.hover_pos().unwrap_or(egui::pos2(200.0, 200.0)));
                        self.context_menu.is_open = true;
                    }
                    if let Some((sources, dest)) = action.move_items {
                        self.perform_move_many(&sources, &dest);
                    }
                    if let Some(item) = action.request_preview {
                        self.quicklook.open(item);
                    }
                    if action.request_copy {
                        let paths = self.selected_paths_for_action();
                        self.perform_copy(&ctx, paths);
                    }
                    if action.request_cut {
                        let paths = self.selected_paths_for_action();
                        self.perform_cut(&ctx, paths);
                    }
                    if action.request_trash {
                        let paths = self.selected_paths_for_action();
                        self.perform_trash_many(&paths);
                    }
                    if let Some(new_col_w) = action.column_width_changed {
                        self.config.column_view_width = new_col_w;
                        self.config.save();
                    }
                }
            }
        });

        // Context Menu
        let clipboard_count = self.clipboard.as_ref().map_or(0, |c| c.paths.len());
        let can_select_all = if let Some(col_idx) = self.context_menu.target_column_idx {
            self.active_tab()
                .column_state
                .columns
                .get(col_idx)
                .map_or(false, |c| !c.items.is_empty())
        } else {
            !self.active_view_items().is_empty()
        };
        if let Some(menu_action) = render_context_menu(
            &ctx,
            &mut self.context_menu,
            &mut self.tag_manager,
            &mut self.system_icons,
            &self.config.favorites,
            clipboard_count,
            can_select_all,
            self.config.sort_by,
            self.config.sort_ascending,
            &self.drive_manager.cloud_drives,
        ) {
            match menu_action {
                ContextMenuAction::Open(item) => {
                    if item.is_dir {
                        self.navigate_to(item.path);
                    } else {
                        open_file_with_default_app(&item.path);
                    }
                }
                ContextMenuAction::OpenWithApp(path, app) => {
                    if let Err(err) = crate::fs::open_with::open_file_with_app(&path, &app) {
                        self.show_toast(err, true);
                    }
                }
                ContextMenuAction::OpenWithDialog(item) => {
                    let cached = if self.context_menu.open_with_cached_path.as_ref() == Some(&item.path) {
                        Some(self.context_menu.open_with_apps.clone())
                    } else {
                        None
                    };
                    self.open_with_modal.open(item, cached);
                }
                ContextMenuAction::OpenInNewTab(path) => {
                    self.open_tab(path);
                }
                ContextMenuAction::Preview(item) => {
                    self.quicklook.open(item);
                }
                ContextMenuAction::ExtractHere(path) => {
                    self.perform_extract(&ctx, path, false);
                }
                ContextMenuAction::ExtractToFolder(path) => {
                    self.perform_extract(&ctx, path, true);
                }
                ContextMenuAction::Copy(paths) => {
                    self.perform_copy(&ctx, paths);
                }
                ContextMenuAction::Cut(paths) => {
                    self.perform_cut(&ctx, paths);
                }
                ContextMenuAction::Paste(target_dir) => {
                    self.perform_paste(&target_dir, None);
                }
                ContextMenuAction::CopyPaths(paths) => {
                    let count = paths.len();
                    let text = paths
                        .iter()
                        .map(|p| p.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("\n");
                    ctx.copy_text(text);
                    self.show_toast(
                        if count == 1 {
                            "Ruta copiada al portapapeles".to_string()
                        } else {
                            format!("{} rutas copiadas al portapapeles", count)
                        },
                        false,
                    );
                }
                ContextMenuAction::SelectAll(col_idx) => {
                    self.select_all_active_view(col_idx);
                }
                ContextMenuAction::Rename(item) => {
                    self.rename_modal.open(item);
                }
                ContextMenuAction::Trash(paths) => {
                    self.perform_trash_many(&paths);
                }
                ContextMenuAction::AddFavorite(path) => {
                    self.config.add_favorite(path);
                    self.show_toast("Añadido a Favoritos", false);
                }
                ContextMenuAction::RemoveFavorite(path) => {
                    self.config.remove_favorite(&path);
                    self.show_toast("Eliminado de Favoritos", false);
                }
                ContextMenuAction::NewFolder(folder) => {
                    self.new_folder_modal.open(folder);
                }
                ContextMenuAction::SortBy(sort_by) => {
                    self.config.set_sort(sort_by);
                    self.apply_sort();
                }
                ContextMenuAction::ToggleSortDirection => {
                    self.config.toggle_sort_direction();
                    self.apply_sort();
                }
                ContextMenuAction::Refresh => {
                    self.refresh_directory();
                }
                ContextMenuAction::Properties(path) => {
                    self.properties_modal.open(&path, &self.config);
                }
                ContextMenuAction::CloudFreeUpSpace(paths) => {
                    self.perform_cloud_action(
                        &ctx,
                        paths,
                        crate::fs::cloud::CloudActionKind::FreeUpSpace,
                    );
                }
                ContextMenuAction::CloudKeepAlwaysLocal(paths) => {
                    self.perform_cloud_action(
                        &ctx,
                        paths,
                        crate::fs::cloud::CloudActionKind::KeepAlwaysLocal,
                    );
                }
                ContextMenuAction::CloudDownloadNow(paths) => {
                    self.perform_cloud_action(
                        &ctx,
                        paths,
                        crate::fs::cloud::CloudActionKind::DownloadNow,
                    );
                }
            }
        }

        // Drag & Drop floating thumbnail preview + Wayland external drag handoff
        if DragAndDrop::has_payload_of_type::<DragPayloadPaths>(&ctx) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            ctx.set_cursor_icon(egui::CursorIcon::Grabbing);

            if self.os_dnd.should_handoff_external_drag(ctx.viewport_rect().size()) {
                if let Some(payload) = DragAndDrop::take_payload::<DragPayloadPaths>(&ctx) {
                    let paths = payload.0.clone();
                    if let Some(first_path) = paths.first() {
                        let dragged_item = self.find_file_item(first_path);
                        let is_dir = dragged_item
                            .as_ref()
                            .map(|i| i.is_dir)
                            .unwrap_or_else(|| first_path.is_dir());
                        let thumb_img = self.thumbnail_manager.get_image(first_path).or_else(|| {
                            dragged_item
                                .as_ref()
                                .and_then(|it| self.system_icons.get_file_icon_image(&ctx, it))
                        });
                        self.os_dnd.start_external_drag(paths, thumb_img, is_dir);
                    }
                }
            } else if let Some(pos) = ctx
                .pointer_latest_pos()
                .or_else(|| ctx.pointer_interact_pos())
            {
                if let Some(payload) = DragAndDrop::payload::<DragPayloadPaths>(&ctx) {
                    let paths = &payload.0;
                    if let Some(path) = paths.first() {
                        let count = paths.len();
                        let dragged_item = self.find_file_item(path);
                        let display_name = if count > 1 {
                            format!("{} elementos", count)
                        } else {
                            let name = path
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            if name.chars().count() > 18 {
                                let truncated: String = name.chars().take(16).collect();
                                format!("{}…", truncated)
                            } else {
                                name
                            }
                        };

                        egui::Area::new(egui::Id::unique("drag_preview_card"))
                            .fixed_pos(pos + egui::vec2(14.0, 14.0))
                            .order(egui::Order::Tooltip)
                            .interactable(false)
                            .show(&ctx, |ui| {
                                egui::Frame::popup(ui.style())
                                    .fill(egui::Color32::from_rgba_unmultiplied(22, 25, 34, 232))
                                    .corner_radius(egui::CornerRadius::same(10))
                                    .inner_margin(egui::Margin::same(8))
                                    .stroke(egui::Stroke::new(
                                        1.2,
                                        egui::Color32::from_rgba_unmultiplied(100, 180, 255, 195),
                                    ))
                                    .shadow(egui::epaint::Shadow {
                                        offset: [0, 6],
                                        blur: 16,
                                        spread: 2,
                                        color: egui::Color32::from_black_alpha(150),
                                    })
                                    .show(ui, |ui| {
                                        ui.vertical_centered(|ui| {
                                            let box_size = 64.0;
                                            let (preview_rect, _) = ui.allocate_exact_size(
                                                egui::vec2(box_size, box_size),
                                                egui::Sense::hover(),
                                            );

                                            if let Some(item) = &dragged_item {
                                                if let Some(tex) = self.thumbnail_manager.get_or_request(item) {
                                                    let t_size = tex.size_vec2();
                                                    let aspect = t_size.x / t_size.y.max(1.0);
                                                    let (mut tw, mut th) = (box_size, box_size / aspect);
                                                    if th > box_size {
                                                        th = box_size;
                                                        tw = th * aspect;
                                                    }
                                                    let draw_rect = egui::Rect::from_center_size(
                                                        preview_rect.center(),
                                                        egui::vec2(tw, th),
                                                    );
                                                    ui.painter().image(
                                                        tex.id(),
                                                        draw_rect,
                                                        egui::Rect::from_min_max(
                                                            egui::pos2(0.0, 0.0),
                                                            egui::pos2(1.0, 1.0),
                                                        ),
                                                        egui::Color32::WHITE,
                                                    );
                                                    ui.painter().rect_stroke(
                                                        draw_rect,
                                                        4.0,
                                                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(40)),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                } else if let Some(sys_tex) = self.system_icons.get_file_icon(&ctx, item) {
                                                    SystemIconTheme::paint_icon(ui.painter(), preview_rect.shrink(2.0), sys_tex);
                                                } else if item.is_dir {
                                                    draw_folder_icon(ui.painter(), preview_rect.shrink(4.0));
                                                } else {
                                                    draw_file_icon(ui.painter(), preview_rect.shrink(4.0), item);
                                                }
                                            }

                                            // Multi-item count badge on top-right
                                            if count > 1 {
                                                let badge_center = preview_rect.right_top() + egui::vec2(-6.0, 8.0);
                                                ui.painter().circle_filled(
                                                    badge_center,
                                                    11.0,
                                                    Color32::from_rgb(35, 125, 240),
                                                );
                                                ui.painter().circle_stroke(
                                                    badge_center,
                                                    11.0,
                                                    egui::Stroke::new(1.2, Color32::WHITE),
                                                );
                                                ui.painter().text(
                                                    badge_center,
                                                    egui::Align2::CENTER_CENTER,
                                                    format!("{}", count),
                                                    egui::FontId::proportional(11.0),
                                                    Color32::WHITE,
                                                );
                                            }

                                            ui.add_space(4.0);
                                            ui.label(
                                                egui::RichText::new(display_name)
                                                    .size(11.5)
                                                    .color(egui::Color32::from_gray(235)),
                                            );
                                        });
                                    });
                            });
                    }
                }
            }
        } else if self.os_dnd.is_external_drag_active() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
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

        let rename_outcome = self.rename_modal.ui(&ctx);
        if rename_outcome.copied_name {
            self.show_toast("Nombre copiado al portapapeles", false);
        }
        if let Some(_renamed) = rename_outcome.confirmed_path {
            self.refresh_directory();
            self.show_toast("Elemento renombrado", false);
        }

        if let Some(Err(err)) = self.open_with_modal.ui(&ctx, &mut self.system_icons) {
            self.show_toast(err, true);
        }

        let props_outcome = self.properties_modal.ui(
            &ctx,
            &mut self.config,
            &mut self.tag_manager,
            &mut self.system_icons,
        );
        if let Some((_old_p, _new_p)) = props_outcome.renamed {
            self.refresh_directory();
            self.show_toast("Elemento renombrado", false);
        }
        if props_outcome.copied_path {
            self.show_toast("Ruta copiada al portapapeles", false);
        }

        let app_outcome = self
            .appearance_modal
            .ui(&ctx, &mut self.config, &mut self.system_icons);
        if app_outcome.icon_theme_changed {
            self.system_icons.set_theme(self.config.icon_theme.as_deref());
        }
        if props_outcome.icon_changed {
            self.config.save();
        }

        // Notification Toast
        if let Some(toast) = &self.toast {
            toast.ui(&ctx);
        }

        // Quick Look Overlay Modal (Spacebar)
        self.quicklook.ui(&ctx, &self.tag_manager);

        // Custom Tag Creator / Editor Modal
        self.tag_editor.ui(&ctx, &mut self.tag_manager);

        // Secret Easter Egg Overlay ("Modo Roco")
        self.easter_egg.ui(&ctx);
    }
}

fn format_status_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}
