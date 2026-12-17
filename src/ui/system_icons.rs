use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use egui::{ColorImage, Context, Rect, TextureHandle, TextureOptions};

use crate::fs::entry::{FileCategory, FileItem};

#[derive(Debug, Clone)]
struct ThemeDir {
    path: PathBuf,
    #[allow(dead_code)]
    context: String,
    is_symbolic: bool,
    score: i32,
}

#[derive(Debug, Clone)]
struct LoadedTheme {
    #[allow(dead_code)]
    name: String,
    dirs: Vec<ThemeDir>,
}

pub struct SystemIconTheme {
    pub theme_name: String,
    themes: Vec<LoadedTheme>,
    textures: HashMap<String, Option<TextureHandle>>,
    images: HashMap<String, Arc<ColorImage>>,
    custom_folder_icons: HashMap<PathBuf, String>,
    gio_custom_icons: HashMap<PathBuf, Option<String>>,
    gio_pending: HashSet<PathBuf>,
    gio_tx: Option<Sender<PathBuf>>,
    gio_rx: Option<Receiver<(PathBuf, Option<String>)>>,
    // Cached canonical XDG user directories for special folder icon detection
    home_dir: Option<PathBuf>,
    download_dir: Option<PathBuf>,
    document_dir: Option<PathBuf>,
    picture_dir: Option<PathBuf>,
    video_dir: Option<PathBuf>,
    audio_dir: Option<PathBuf>,
    desktop_dir: Option<PathBuf>,
    public_dir: Option<PathBuf>,
    template_dir: Option<PathBuf>,
}

impl SystemIconTheme {
    pub fn new() -> Self {
        Self::new_with_preference(None)
    }

    pub fn new_with_preference(preferred: Option<&str>) -> Self {
        #[cfg(target_os = "linux")]
        {
            let theme_name = preferred
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(detect_system_icon_theme);
            Self::from_theme_name(theme_name)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = preferred;
            // On Windows/macOS, fall back directly to Rocofile's built-in crisp vector icons
            // without probing Linux XDG directories or spawning gsettings.
            Self {
                theme_name: String::new(),
                themes: Vec::new(),
                textures: HashMap::new(),
                images: HashMap::new(),
                custom_folder_icons: HashMap::new(),
                gio_custom_icons: HashMap::new(),
                gio_pending: HashSet::new(),
                gio_tx: None,
                gio_rx: None,
                home_dir: dirs::home_dir(),
                download_dir: dirs::download_dir(),
                document_dir: dirs::document_dir(),
                picture_dir: dirs::picture_dir(),
                video_dir: dirs::video_dir(),
                audio_dir: dirs::audio_dir(),
                desktop_dir: dirs::desktop_dir(),
                public_dir: dirs::public_dir(),
                template_dir: dirs::template_dir(),
            }
        }
    }

    pub fn set_theme(&mut self, preferred: Option<&str>) {
        #[cfg(target_os = "linux")]
        {
            let target = preferred
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(detect_system_icon_theme);
            if self.theme_name != target {
                let base_dirs = icon_base_dirs();
                self.themes = build_theme_chain(&target, &base_dirs);
                self.theme_name = target;
                self.textures.clear();
                self.images.clear();
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = preferred;
        }
    }

    #[allow(dead_code)]
    pub fn from_theme_name(theme_name: String) -> Self {
        let base_dirs = icon_base_dirs();
        let themes = build_theme_chain(&theme_name, &base_dirs);

        #[cfg(target_os = "linux")]
        let (gio_tx, gio_rx) = {
            let (tx_req, rx_req) = mpsc::channel::<PathBuf>();
            let (tx_res, rx_res) = mpsc::channel::<(PathBuf, Option<String>)>();
            std::thread::spawn(move || {
                while let Ok(path) = rx_req.recv() {
                    let found = probe_gio_or_dot_directory_icon(&path);
                    if tx_res.send((path, found)).is_err() {
                        break;
                    }
                }
            });
            (Some(tx_req), Some(rx_res))
        };
        #[cfg(not(target_os = "linux"))]
        let (gio_tx, gio_rx) = (None, None);

        Self {
            theme_name,
            themes,
            textures: HashMap::new(),
            images: HashMap::new(),
            custom_folder_icons: HashMap::new(),
            gio_custom_icons: HashMap::new(),
            gio_pending: HashSet::new(),
            gio_tx,
            gio_rx,
            home_dir: dirs::home_dir(),
            download_dir: dirs::download_dir(),
            document_dir: dirs::document_dir(),
            picture_dir: dirs::picture_dir(),
            video_dir: dirs::video_dir(),
            audio_dir: dirs::audio_dir(),
            desktop_dir: dirs::desktop_dir(),
            public_dir: dirs::public_dir(),
            template_dir: dirs::template_dir(),
        }
    }

    pub fn sync_custom_folder_icons(&mut self, icons: &HashMap<PathBuf, String>) {
        if &self.custom_folder_icons != icons {
            self.custom_folder_icons = icons.clone();
        }
    }

    fn drain_gio_results(&mut self, ctx: &Context) {
        let Some(rx) = &self.gio_rx else { return };
        let mut any_found = false;
        while let Ok((path, icon)) = rx.try_recv() {
            self.gio_pending.remove(&path);
            if icon.is_some() {
                any_found = true;
            }
            self.gio_custom_icons.insert(path, icon);
        }
        if any_found {
            ctx.request_repaint();
        }
    }

    fn resolve_custom_folder_icon(&mut self, ctx: &Context, path: &Path) -> Option<String> {
        if let Some(custom) = self.custom_folder_icons.get(path) {
            return Some(custom.clone());
        }
        self.drain_gio_results(ctx);
        if let Some(cached) = self.gio_custom_icons.get(path) {
            return cached.clone();
        }
        if !self.gio_pending.contains(path) {
            if let Some(tx) = &self.gio_tx {
                self.gio_pending.insert(path.to_path_buf());
                let _ = tx.send(path.to_path_buf());
            }
        }
        None
    }

    pub fn get_sidebar_icon_for_path(
        &mut self,
        ctx: &Context,
        path: &Path,
        icon_type: &str,
    ) -> Option<&TextureHandle> {
        if let Some(custom) = self.resolve_custom_folder_icon(ctx, path) {
            let key = format!("app:{}", custom.trim());
            let _ = self.get_app_icon(ctx, &custom);
            if self.textures.get(&key).and_then(|o| o.as_ref()).is_some() {
                return self.textures.get(&key).and_then(|o| o.as_ref());
            }
        }
        self.get_sidebar_icon(ctx, icon_type)
    }

    /// Returns a GPU texture for the given `FileItem` using the user's system icon theme.
    pub fn get_file_icon(&mut self, ctx: &Context, item: &FileItem) -> Option<&TextureHandle> {
        if item.is_dir {
            if let Some(custom) = self.resolve_custom_folder_icon(ctx, &item.path) {
                let key = format!("app:{}", custom.trim());
                let _ = self.get_app_icon(ctx, &custom);
                if self.textures.get(&key).and_then(|o| o.as_ref()).is_some() {
                    return self.textures.get(&key).and_then(|o| o.as_ref());
                }
            }
        }
        let (cache_key, candidates) = self.icon_candidates_for_item(item);
        self.get_or_load_texture(ctx, &cache_key, &candidates)
    }

    /// Returns a CPU `ColorImage` for the given `FileItem` (e.g. for Wayland DnD icon surfaces).
    pub fn get_file_icon_image(&mut self, ctx: &Context, item: &FileItem) -> Option<Arc<ColorImage>> {
        if item.is_dir {
            if let Some(custom) = self.resolve_custom_folder_icon(ctx, &item.path) {
                let _ = self.get_app_icon(ctx, &custom);
                let key = format!("app:{}", custom.trim());
                if let Some(img) = self.images.get(&key) {
                    return Some(img.clone());
                }
            }
        }
        let (cache_key, candidates) = self.icon_candidates_for_item(item);
        let _ = self.get_or_load_texture(ctx, &cache_key, &candidates);
        self.images.get(&cache_key).cloned()
    }

    /// Returns a GPU texture for a generic folder icon from the system icon theme.
    pub fn get_folder_icon(&mut self, ctx: &Context) -> Option<&TextureHandle> {
        self.get_or_load_texture(ctx, "folder:generic", &["folder", "inode-directory"])
    }

    /// Returns a GPU texture for a sidebar icon type (`home`, `download`, `disk`, etc.).
    pub fn get_sidebar_icon(&mut self, ctx: &Context, icon_type: &str) -> Option<&TextureHandle> {
        let candidates: &[&str] = match icon_type {
            "home" => &["user-home", "folder-home", "go-home"],
            "download" => &["folder-download", "folder-downloads", "folder"],
            "document" => &["folder-documents", "folder-text", "folder"],
            "picture" => &["folder-pictures", "folder-images", "folder-image", "folder"],
            "video" => &["folder-videos", "folder-video", "folder"],
            "music" => &["folder-music", "folder-sound", "folder"],
            "root" => &["drive-harddisk", "computer", "drive-harddisk-system"],
            "disk" => &["drive-harddisk", "drive-removable-media", "media-removable"],
            "disk_unmounted" => &["drive-removable-media", "drive-harddisk", "media-eject"],
            "cloud" | "cloud_google" | "cloud_onedrive" => {
                &["folder-cloud", "folder-remote", "network-server", "cloud"]
            }
            _ => &["folder", "inode-directory"],
        };
        let key = format!("sidebar:{}", icon_type);
        self.get_or_load_texture(ctx, &key, candidates)
    }

    /// Returns a GPU texture for an application icon (theme name or absolute path).
    pub fn get_app_icon(&mut self, ctx: &Context, icon_name: &str) -> Option<&TextureHandle> {
        let trimmed = icon_name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let cache_key = format!("app:{}", trimmed);
        if !self.textures.contains_key(&cache_key) {
            let direct_path = decode_file_uri_or_path(trimmed);
            let resolved = if direct_path.is_file() {
                Some(direct_path)
            } else {
                self.resolve_icon_path(&[trimmed]).or_else(|| {
                    for dir in [
                        "/usr/share/pixmaps",
                        "/usr/share/icons/hicolor/scalable/apps",
                        "/usr/share/icons/hicolor/256x256/apps",
                        "/usr/share/icons/hicolor/128x128/apps",
                        "/usr/share/icons/hicolor/64x64/apps",
                        "/usr/share/icons/hicolor/48x48/apps",
                        "/usr/share/icons/hicolor/32x32/apps",
                    ] {
                        if let Some(found) = probe_icon_in_dir(Path::new(dir), trimmed) {
                            return Some(found);
                        }
                    }
                    if let Some(home) = &self.home_dir {
                        for sub in [
                            ".local/share/icons/hicolor/scalable/apps",
                            ".local/share/icons/hicolor/128x128/apps",
                            ".local/share/icons/hicolor/64x64/apps",
                            ".local/share/icons/hicolor/48x48/apps",
                        ] {
                            if let Some(found) = probe_icon_in_dir(&home.join(sub), trimmed) {
                                return Some(found);
                            }
                        }
                    }
                    None
                })
            };

            let tex_opt = resolved
                .and_then(|path| rasterize_icon(&path))
                .map(|color_img| {
                    let img_arc = Arc::new(color_img);
                    let tex = ctx.load_texture(
                        format!("sysicon_{}_{}", self.theme_name, cache_key),
                        (*img_arc).clone(),
                        TextureOptions::LINEAR,
                    );
                    self.images.insert(cache_key.clone(), img_arc);
                    tex
                });
            self.textures.insert(cache_key.clone(), tex_opt);
        }

        self.textures.get(&cache_key).and_then(|o| o.as_ref())
    }

    /// Paints a texture inside `rect` preserving aspect ratio.
    pub fn paint_icon(painter: &egui::Painter, rect: Rect, tex: &TextureHandle) {
        let t_size = tex.size_vec2();
        let aspect = t_size.x / t_size.y.max(1.0);
        let mut w = rect.width();
        let mut h = w / aspect;
        if h > rect.height() {
            h = rect.height();
            w = h * aspect;
        }
        let draw_rect = Rect::from_center_size(rect.center(), egui::vec2(w, h));
        painter.image(
            tex.id(),
            draw_rect,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    }

    fn icon_candidates_for_item(&self, item: &FileItem) -> (String, Vec<&'static str>) {
        if item.is_dir {
            if self.home_dir.as_deref() == Some(item.path.as_path()) {
                return ("dir:home".into(), vec!["user-home", "folder-home", "folder"]);
            }
            if self.download_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:downloads".into(),
                    vec!["folder-download", "folder-downloads", "folder"],
                );
            }
            if self.document_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:documents".into(),
                    vec!["folder-documents", "folder-text", "folder"],
                );
            }
            if self.picture_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:pictures".into(),
                    vec!["folder-pictures", "folder-images", "folder-image", "folder"],
                );
            }
            if self.video_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:videos".into(),
                    vec!["folder-videos", "folder-video", "folder"],
                );
            }
            if self.audio_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:music".into(),
                    vec!["folder-music", "folder-sound", "folder"],
                );
            }
            if self.desktop_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:desktop".into(),
                    vec!["user-desktop", "folder-desktop", "folder"],
                );
            }
            if self.public_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:public".into(),
                    vec!["folder-publicshare", "folder-public", "folder"],
                );
            }
            if self.template_dir.as_deref() == Some(item.path.as_path()) {
                return (
                    "dir:templates".into(),
                    vec!["folder-templates", "folder"],
                );
            }

            // Well-known folder names (projects, git, games, scripts, etc.)
            let lower = item.name.to_lowercase();
            match lower.as_str() {
                ".git" | "git" => {
                    return ("dir:git".into(), vec!["folder-git", "folder-development", "folder"]);
                }
                "proyectos" | "projects" | "code" | "src" | "dev" => {
                    return (
                        "dir:projects".into(),
                        vec!["folder-github", "folder-development", "folder-code", "folder"],
                    );
                }
                "games" | "juegos" => {
                    return (
                        "dir:games".into(),
                        vec!["folder-games", "applications-games", "folder"],
                    );
                }
                "scripts" => {
                    return (
                        "dir:scripts".into(),
                        vec!["folder-script", "folder-scripts", "folder-development", "folder"],
                    );
                }
                "snap" => {
                    return ("dir:snap".into(), vec!["folder-snap", "folder"]);
                }
                "appimages" | "applications" | "apps" => {
                    return (
                        "dir:apps".into(),
                        vec!["folder-appimage", "folder-applications", "folder"],
                    );
                }
                _ => {}
            }

            return ("folder:generic".into(), vec!["folder", "inode-directory"]);
        }

        let ext = item.extension.as_str();
        let candidates: Vec<&'static str> = match ext {
            // Images
            "png" => vec!["image-png", "image-x-generic"],
            "jpg" | "jpeg" => vec!["image-jpeg", "image-x-generic"],
            "svg" => vec!["image-svg+xml", "image-x-generic"],
            "gif" => vec!["image-gif", "image-x-generic"],
            "webp" => vec!["image-webp", "image-x-generic"],
            "bmp" | "ico" | "tiff" | "tif" => vec!["image-bmp", "image-x-generic"],
            // PDF & Office
            "pdf" => vec!["application-pdf", "x-office-document"],
            "doc" | "docx" | "odt" | "rtf" => vec![
                "x-office-document",
                "application-msword",
                "application-vnd.oasis.opendocument.text",
                "text-x-generic",
            ],
            "xls" | "xlsx" | "ods" => vec![
                "x-office-spreadsheet",
                "application-vnd.ms-excel",
                "text-x-generic",
            ],
            "ppt" | "pptx" | "odp" => vec![
                "x-office-presentation",
                "application-vnd.ms-powerpoint",
                "text-x-generic",
            ],
            // 3D Models
            "stl" | "obj" | "3mf" | "ply" | "gltf" | "glb" | "step" | "stp" => vec![
                "model-stl",
                "application-x-blender",
                "application-x-3ds",
                "application-octet-stream",
            ],
            // Video
            "mp4" | "m4v" => vec!["video-mp4", "video-x-generic"],
            "mkv" => vec!["video-x-matroska", "video-x-generic"],
            "webm" => vec!["video-webm", "video-x-generic"],
            "avi" | "mov" | "flv" | "wmv" => vec!["video-x-generic"],
            // Audio
            "mp3" => vec!["audio-mpeg", "audio-x-mpeg", "audio-x-generic"],
            "flac" => vec!["audio-flac", "audio-x-flac", "audio-x-generic"],
            "wav" => vec!["audio-x-wav", "audio-x-generic"],
            "ogg" | "opus" | "m4a" | "aac" => vec!["audio-x-generic"],
            // Code & Text
            "rs" => vec!["text-rust", "text-x-rust", "text-x-script", "text-x-generic"],
            "py" => vec!["text-x-python", "text-x-script", "text-x-generic"],
            "js" | "mjs" | "cjs" => vec!["application-javascript", "text-x-javascript", "text-x-script", "text-x-generic"],
            "ts" | "tsx" => vec!["text-x-typescript", "application-x-typescript", "application-javascript", "text-x-generic"],
            "html" | "htm" => vec!["text-html", "text-x-generic"],
            "css" | "scss" => vec!["text-css", "text-x-generic"],
            "json" => vec!["application-json", "text-x-javascript", "text-x-generic"],
            "xml" => vec!["application-xml", "text-xml", "text-x-generic"],
            "md" | "markdown" => vec!["text-markdown", "text-x-markdown", "text-x-generic"],
            "sh" | "bash" | "zsh" | "fish" => vec!["application-x-shellscript", "text-x-script", "text-x-generic"],
            "c" | "h" => vec!["text-x-csrc", "text-x-c", "text-x-generic"],
            "cpp" | "cc" | "cxx" | "hpp" => vec!["text-x-c++src", "text-x-c++", "text-x-generic"],
            "csv" => vec!["text-csv", "x-office-spreadsheet", "text-x-generic"],
            "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" => vec!["text-x-generic", "text-plain"],
            "txt" | "log" => vec!["text-x-generic", "text-plain"],
            // Archives & packages
            "zip" => vec!["application-zip", "package-x-generic", "application-x-archive"],
            "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" => vec![
                "application-x-compressed-tar",
                "application-x-archive",
                "package-x-generic",
            ],
            "deb" => vec!["application-x-deb", "package-x-generic"],
            "rpm" => vec!["application-x-rpm", "package-x-generic"],
            "iso" => vec!["application-x-cd-image", "media-optical"],
            "desktop" => vec!["application-x-desktop", "application-x-executable"],
            "appimage" | "bin" | "exe" | "so" => vec!["application-x-executable", "application-octet-stream"],
            _ => match item.category {
                FileCategory::Image => vec!["image-x-generic"],
                FileCategory::Video => vec!["video-x-generic"],
                FileCategory::Audio => vec!["audio-x-generic"],
                FileCategory::Pdf => vec!["application-pdf"],
                FileCategory::Archive => vec!["package-x-generic", "application-x-archive"],
                FileCategory::Text => vec!["text-x-generic"],
                FileCategory::Model3D => vec!["model-stl", "application-octet-stream"],
                FileCategory::Folder => vec!["folder", "inode-directory"],
                FileCategory::Other => vec!["application-octet-stream", "text-x-generic", "unknown"],
            },
        };

        let key = if ext.is_empty() {
            format!("cat:{:?}", item.category)
        } else {
            format!("ext:{}", ext)
        };
        (key, candidates)
    }

    fn get_or_load_texture(
        &mut self,
        ctx: &Context,
        cache_key: &str,
        candidates: &[&str],
    ) -> Option<&TextureHandle> {
        if !self.textures.contains_key(cache_key) {
            let loaded = self
                .resolve_icon_path(candidates)
                .and_then(|path| rasterize_icon(&path));

            let tex_opt = loaded.map(|color_img| {
                let img_arc = Arc::new(color_img);
                let tex = ctx.load_texture(
                    format!("sysicon_{}_{}", self.theme_name, cache_key),
                    (*img_arc).clone(),
                    TextureOptions::LINEAR,
                );
                self.images.insert(cache_key.to_string(), img_arc);
                tex
            });
            self.textures.insert(cache_key.to_string(), tex_opt);
        }

        self.textures.get(cache_key).and_then(|o| o.as_ref())
    }

    /// Lists all non-symbolic icon names from the active primary icon theme,
    /// ordered with `folder*` icons first and then alphabetically.
    pub fn list_theme_icons(&self) -> Vec<String> {
        let Some(primary) = self.themes.first() else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut folders = Vec::new();
        let mut others = Vec::new();

        for dir in &primary.dirs {
            if dir.is_symbolic {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir.path) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                let Some(ext) = p.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                if !matches!(ext.to_lowercase().as_str(), "svg" | "png") {
                    continue;
                }
                let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem.is_empty() || !seen.insert(stem.to_string()) {
                    continue;
                }
                if stem.starts_with("folder") {
                    folders.push(stem.to_string());
                } else {
                    others.push(stem.to_string());
                }
            }
        }

        folders.sort_by_key(|a| a.to_lowercase());
        others.sort_by_key(|a| a.to_lowercase());
        folders.extend(others);
        folders
    }

    /// Public helper used in tests and icon loading: resolves the best matching file path in the theme chain.
    pub fn resolve_icon_path(&self, candidates: &[&str]) -> Option<PathBuf> {
        // Pass 1: Prefer full-color icons across the theme chain
        for theme in &self.themes {
            for &name in candidates {
                for dir in &theme.dirs {
                    if dir.is_symbolic {
                        continue;
                    }
                    if let Some(found) = probe_icon_in_dir(&dir.path, name) {
                        return Some(found);
                    }
                }
            }
        }

        // Pass 2: Fall back to symbolic icons if no color icon was found
        for theme in &self.themes {
            for &name in candidates {
                let sym_name = format!("{}-symbolic", name);
                for dir in &theme.dirs {
                    if !dir.is_symbolic {
                        continue;
                    }
                    if let Some(found) = probe_icon_in_dir(&dir.path, &sym_name)
                        .or_else(|| probe_icon_in_dir(&dir.path, name))
                    {
                        return Some(found);
                    }
                }
            }
        }

        None
    }
}

fn probe_icon_in_dir(dir: &Path, icon_name: &str) -> Option<PathBuf> {
    for ext in ["svg", "png"] {
        let candidate = dir.join(format!("{}.{}", icon_name, ext));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Rasterizes an `.svg` or `.png` icon into a crisp 128×128 `egui::ColorImage`.
pub fn rasterize_icon(path: &Path) -> Option<ColorImage> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    if ext == "svg" {
        let mut bytes = std::fs::read(path).ok()?;
        // Replace `currentColor` with a light foreground so symbolic/monochrome SVGs remain crisp on dark UI.
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if text.contains("currentColor") {
                bytes = text.replace("currentColor", "#dce3f0").into_bytes();
            }
        }
        egui_extras::image::load_svg_bytes_with_size(
            &bytes,
            egui::SizeHint::Size {
                width: 128,
                height: 128,
                maintain_aspect_ratio: true,
            },
            &Default::default(),
        )
        .ok()
    } else {
        let img = image::open(path).ok()?;
        let rgba = if img.width() > 128 || img.height() > 128 {
            img.thumbnail(128, 128).to_rgba8()
        } else {
            img.to_rgba8()
        };
        let (w, h) = rgba.dimensions();
        Some(ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            rgba.as_raw(),
        ))
    }
}

/// Detects the user's configured Linux desktop icon theme across GTK4, GTK3, dconf/gsettings, KDE, and Qt.
#[cfg(target_os = "linux")]
pub fn detect_system_icon_theme() -> String {
    if let Ok(val) = std::env::var("ROCOFILE_ICON_THEME") {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    // 1. Explicit dconf override (empty if user never customized GNOME/GTK icon-theme in dconf)
    if let Some(theme) = run_cmd_trimmed("dconf", &["read", "/org/gnome/desktop/interface/icon-theme"]) {
        if !theme.is_empty() {
            return theme;
        }
    }

    let config_dir = dirs::config_dir();

    // 2. GTK 4 settings.ini
    if let Some(cfg) = &config_dir {
        if let Some(theme) = parse_ini_key(&cfg.join("gtk-4.0/settings.ini"), None, "gtk-icon-theme-name") {
            return theme;
        }
        // 3. GTK 3 settings.ini (written by nwg-look, lxappearance, etc.)
        if let Some(theme) = parse_ini_key(&cfg.join("gtk-3.0/settings.ini"), None, "gtk-icon-theme-name") {
            return theme;
        }
        // 4. KDE Plasma kdeglobals
        if let Some(theme) = parse_ini_key(&cfg.join("kdeglobals"), Some("Icons"), "Theme") {
            return theme;
        }
        // 5. Qt6ct / Qt5ct
        if let Some(theme) = parse_ini_key(&cfg.join("qt6ct/qt6ct.conf"), Some("Appearance"), "icon_theme") {
            return theme;
        }
        if let Some(theme) = parse_ini_key(&cfg.join("qt5ct/qt5ct.conf"), Some("Appearance"), "icon_theme") {
            return theme;
        }
    }

    // 6. GTK 2 ~/.gtkrc-2.0
    if let Some(home) = dirs::home_dir() {
        if let Some(theme) = parse_ini_key(&home.join(".gtkrc-2.0"), None, "gtk-icon-theme-name") {
            return theme;
        }
    }

    // 7. gsettings fallback (includes schema default)
    if let Some(theme) = run_cmd_trimmed("gsettings", &["get", "org.gnome.desktop.interface", "icon-theme"]) {
        if !theme.is_empty() {
            return theme;
        }
    }

    "Adwaita".to_string()
}

#[cfg(target_os = "linux")]
fn run_cmd_trimmed(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout)
        .trim()
        .trim_matches('\'')
        .trim_matches('"')
        .trim()
        .to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(target_os = "linux")]
fn parse_ini_key(path: &Path, target_section: Option<&str>, key: &str) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut current_section: Option<String> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current_section = Some(line[1..line.len() - 1].trim().to_string());
            continue;
        }
        if let Some(req_sec) = target_section {
            if current_section.as_deref() != Some(req_sec) {
                continue;
            }
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let val = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

/// Lists installed Linux icon themes that define `Directories=` in `index.theme`
/// (excluding cursor-only or fallback themes like `default`/`hicolor`/`locolor`).
pub fn list_available_icon_themes() -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let mut names = Vec::new();
        let mut seen = HashSet::new();
        for base in icon_base_dirs() {
            let Ok(entries) = std::fs::read_dir(base) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if matches!(name, "default" | "hicolor" | "locolor" | "HighContrast" | "icons") {
                    continue;
                }
                let index_path = path.join("index.theme");
                if let Ok(content) = std::fs::read_to_string(&index_path) {
                    let has_dirs = content.lines().any(|l| {
                        let t = l.trim();
                        t.starts_with("Directories=") && t.len() > "Directories=".len()
                    });
                    if has_dirs && seen.insert(name.to_string()) {
                        names.push(name.to_string());
                    }
                }
            }
        }
        names.sort_by_key(|a| a.to_lowercase());
        names
    }
    #[cfg(not(target_os = "linux"))]
    {
        Vec::new()
    }
}

fn icon_base_dirs() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_list.push(home.join(".icons"));
    }
    if let Some(data_home) = dirs::data_local_dir() {
        dirs_list.push(data_home.join("icons"));
    } else if let Some(home) = dirs::home_dir() {
        dirs_list.push(home.join(".local/share/icons"));
    }

    let xdg_data_dirs = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    for entry in xdg_data_dirs.split(':') {
        if !entry.is_empty() {
            let p = PathBuf::from(entry).join("icons");
            if !dirs_list.contains(&p) {
                dirs_list.push(p);
            }
        }
    }
    for standard in ["/usr/local/share/icons", "/usr/share/icons"] {
        let p = PathBuf::from(standard);
        if !dirs_list.contains(&p) {
            dirs_list.push(p);
        }
    }

    dirs_list.into_iter().filter(|d| d.is_dir()).collect()
}

fn build_theme_chain(primary: &str, base_dirs: &[PathBuf]) -> Vec<LoadedTheme> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    queue.push_back(primary.to_string());

    let mut result = Vec::new();

    while let Some(theme_name) = queue.pop_front() {
        let key = theme_name.trim().to_string();
        if key.is_empty() || !visited.insert(key.clone()) {
            continue;
        }

        let mut theme_dirs = Vec::new();
        let mut inherits = Vec::new();

        for base in base_dirs {
            let root = base.join(&key);
            let index_file = root.join("index.theme");
            if index_file.is_file() {
                let (parsed_dirs, parsed_inherits) = parse_index_theme(&root, &index_file);
                theme_dirs.extend(parsed_dirs);
                for parent in parsed_inherits {
                    if !visited.contains(&parent) {
                        inherits.push(parent);
                    }
                }
            }
        }

        if !theme_dirs.is_empty() {
            theme_dirs.sort_by_key(|d| d.score);
            result.push(LoadedTheme {
                name: key,
                dirs: theme_dirs,
            });
        }

        for parent in inherits {
            queue.push_back(parent);
        }
    }

    // Ensure hicolor & Adwaita are always present at the end of the fallback chain
    for fallback in ["hicolor", "Adwaita"] {
        if visited.insert(fallback.to_string()) {
            let mut theme_dirs = Vec::new();
            for base in base_dirs {
                let root = base.join(fallback);
                let index_file = root.join("index.theme");
                if index_file.is_file() {
                    let (parsed_dirs, _) = parse_index_theme(&root, &index_file);
                    theme_dirs.extend(parsed_dirs);
                }
            }
            if !theme_dirs.is_empty() {
                theme_dirs.sort_by_key(|d| d.score);
                result.push(LoadedTheme {
                    name: fallback.to_string(),
                    dirs: theme_dirs,
                });
            }
        }
    }

    result
}

fn parse_index_theme(theme_root: &Path, index_path: &Path) -> (Vec<ThemeDir>, Vec<String>) {
    let Ok(content) = std::fs::read_to_string(index_path) else {
        return (Vec::new(), Vec::new());
    };

    let mut inherits = Vec::new();
    let mut dir_list = Vec::new();
    let mut sections: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut current_section = String::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current_section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if current_section == "Icon Theme" {
                if k == "Inherits" {
                    for p in v.split(',') {
                        let p = p.trim();
                        if !p.is_empty() {
                            inherits.push(p.to_string());
                        }
                    }
                } else if k == "Directories" {
                    for d in v.split(',') {
                        let d = d.trim();
                        if !d.is_empty() {
                            dir_list.push(d.to_string());
                        }
                    }
                }
            } else if !current_section.is_empty() {
                sections
                    .entry(current_section.clone())
                    .or_default()
                    .insert(k.to_string(), v.to_string());
            }
        }
    }

    let mut parsed_dirs = Vec::new();
    let mut seen_paths = HashSet::new();

    for rel in dir_list {
        // Skip HiDPI @2x duplicates and irrelevant contexts
        if rel.contains("@2x") || rel.contains("animations") || rel.contains("cursors") {
            continue;
        }

        let props = sections.get(&rel);
        let context = props
            .and_then(|m| m.get("Context"))
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        // Keep only file/folder/device/app/category/action/status icon directories
        let relevant_ctx = context.is_empty()
            || matches!(
                context.as_str(),
                "places" | "mimetypes" | "devices" | "applications" | "categories" | "actions" | "status" | "filesystem"
            );
        if !relevant_ctx {
            continue;
        }

        let full_path = theme_root.join(&rel);
        if !full_path.is_dir() || !seen_paths.insert(full_path.clone()) {
            continue;
        }

        let size: i32 = props
            .and_then(|m| m.get("Size"))
            .and_then(|s| s.parse().ok())
            .unwrap_or(48);
        let dir_type = props
            .and_then(|m| m.get("Type"))
            .map(|s| s.to_lowercase())
            .unwrap_or_default();

        let rel_lower = rel.to_lowercase();
        let is_symbolic = rel_lower.contains("symbolic");
        let is_scalable = dir_type == "scalable" || rel_lower.contains("scalable");

        // Lower score = higher priority.
        // Never let tiny 16px/24px scalable dirs beat 48px/64px/96px dirs.
        let size_penalty = if size < 32 {
            200 + (32 - size)
        } else if is_scalable {
            (size - 64).abs() / 4
        } else {
            (size - 64).abs()
        };

        let ctx_penalty = match context.as_str() {
            "places" | "mimetypes" => 0,
            "devices" => 5,
            "applications" | "categories" => 15,
            "actions" | "status" => 25,
            _ => 30,
        };

        let symbolic_penalty = if is_symbolic { 1000 } else { 0 };
        let score = symbolic_penalty + size_penalty + ctx_penalty;

        parsed_dirs.push(ThemeDir {
            path: full_path,
            context,
            is_symbolic,
            score,
        });
    }

    (parsed_dirs, inherits)
}

fn decode_file_uri_or_path(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("file://") {
        let mut bytes = Vec::with_capacity(rest.len());
        let raw_bytes = rest.as_bytes();
        let mut i = 0;
        while i < raw_bytes.len() {
            if raw_bytes[i] == b'%' && i + 2 < raw_bytes.len() {
                if let (Some(h1), Some(h2)) = (
                    (raw_bytes[i + 1] as char).to_digit(16),
                    (raw_bytes[i + 2] as char).to_digit(16),
                ) {
                    bytes.push(((h1 << 4) | h2) as u8);
                    i += 3;
                    continue;
                }
            }
            bytes.push(raw_bytes[i]);
            i += 1;
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            PathBuf::from(std::ffi::OsString::from_vec(bytes))
        }
        #[cfg(not(unix))]
        {
            PathBuf::from(String::from_utf8_lossy(&bytes).into_owned())
        }
    } else {
        PathBuf::from(raw)
    }
}

#[cfg(target_os = "linux")]
fn probe_gio_or_dot_directory_icon(path: &Path) -> Option<String> {
    if !path.is_dir() {
        return None;
    }

    let dot_dir = path.join(".directory");
    if let Some(icon) = parse_ini_key(&dot_dir, Some("Desktop Entry"), "Icon") {
        let trimmed = icon.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }

    let out = Command::new("gio")
        .args([
            "info",
            "-a",
            "metadata::custom-icon,metadata::custom-icon-name",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut custom_uri: Option<String> = None;
    let mut custom_name: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("metadata::custom-icon:") {
            let v = val.trim();
            if !v.is_empty() {
                custom_uri = Some(v.to_string());
            }
        } else if let Some(val) = trimmed.strip_prefix("metadata::custom-icon-name:") {
            let v = val.trim();
            if !v.is_empty() {
                custom_name = Some(v.to_string());
            }
        }
    }
    custom_uri.or(custom_name)
}
