use std::path::{Path, PathBuf};
use chrono::{DateTime, Local};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCategory {
    Folder,
    Image,
    Model3D,
    Video,
    Audio,
    Text,
    Pdf,
    Archive,
    Other,
}

impl FileCategory {
    #[allow(dead_code)]
    pub fn icon(&self) -> &'static str {
        match self {
            FileCategory::Folder => "📁",
            FileCategory::Image => "🖼️",
            FileCategory::Model3D => "🧊",
            FileCategory::Video => "🎬",
            FileCategory::Audio => "🎵",
            FileCategory::Text => "📄",
            FileCategory::Pdf => "📕",
            FileCategory::Archive => "📦",
            FileCategory::Other => "📎",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            FileCategory::Folder => "Carpeta",
            FileCategory::Image => "Imagen",
            FileCategory::Model3D => "Modelo 3D",
            FileCategory::Video => "Video",
            FileCategory::Audio => "Audio",
            FileCategory::Text => "Documento de texto",
            FileCategory::Pdf => "Documento PDF",
            FileCategory::Archive => "Archivo comprimido",
            FileCategory::Other => "Archivo",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileItem {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub _is_symlink: bool,
    pub size: u64,
    pub modified: Option<DateTime<Local>>,
    pub category: FileCategory,
    pub extension: String,
    pub is_hidden: bool,
    pub cloud_status: crate::fs::cloud::CloudStatus,
}

impl FileItem {
    pub fn from_path(path: &Path) -> Option<Self> {
        let metadata = std::fs::symlink_metadata(path).ok()?;
        let is_symlink = metadata.file_type().is_symlink();
        
        // If symlink, resolve target metadata if possible
        let real_meta = if is_symlink {
            std::fs::metadata(path).unwrap_or(metadata.clone())
        } else {
            metadata.clone()
        };

        let is_dir = real_meta.is_dir();
        let name = crate::fs::platform::path_display_name(path);
        let is_hidden = crate::fs::platform::is_hidden_entry(&name, Some(&metadata));

        let extension = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        };

        let category = if is_dir {
            FileCategory::Folder
        } else {
            match extension.as_str() {
                "stl" | "obj" | "3mf" | "ply" | "gltf" | "glb" | "step" | "stp" => FileCategory::Model3D,
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico" | "tiff" | "tif" => FileCategory::Image,
                "pdf" => FileCategory::Pdf,
                "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "wmv" | "m4v" => FileCategory::Video,
                "mp3" | "flac" | "wav" | "ogg" | "m4a" | "aac" | "opus" => FileCategory::Audio,
                "txt" | "md" | "rs" | "py" | "js" | "ts" | "html" | "css" | "json" | "toml" | "yaml" | "yml" | "c" | "cpp" | "h" | "sh" | "xml" | "csv" | "log" => FileCategory::Text,
                "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "tgz" | "tbz2" | "tbz" | "txz" | "zst" | "tzst" => FileCategory::Archive,
                _ => FileCategory::Other,
            }
        };

        let modified = real_meta.modified().ok().map(|t| {
            let dt: DateTime<Local> = t.into();
            dt
        });
        let cloud_status = crate::fs::cloud::detect_cloud_status(path, &metadata);

        Some(Self {
            path: path.to_path_buf(),
            name,
            is_dir,
            _is_symlink: is_symlink,
            size: if is_dir { 0 } else { real_meta.len() },
            modified,
            category,
            extension,
            is_hidden,
            cloud_status,
        })
    }

    pub fn formatted_size(&self) -> String {
        if self.is_dir {
            return "--".to_string();
        }
        format_size(self.size)
    }

    pub fn formatted_modified(&self) -> String {
        match self.modified {
            Some(dt) => dt.format("%d/%m/%Y %H:%M").to_string(),
            None => "--".to_string(),
        }
    }
}

pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.1} TB", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub fn open_file_with_default_app(path: &Path) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg(path)
            .spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", &path.to_string_lossy()]);
        crate::fs::platform::hide_console_window(&mut cmd);
        let _ = cmd.spawn();
    }
}
