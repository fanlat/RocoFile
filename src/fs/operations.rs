use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMode {
    Copy,
    Cut,
}

#[derive(Debug, Clone)]
pub struct FileClipboard {
    pub paths: Vec<PathBuf>,
    pub mode: ClipboardMode,
}

impl FileClipboard {
    pub fn new(paths: Vec<PathBuf>, mode: ClipboardMode) -> Self {
        Self { paths, mode }
    }
}

/// Disambiguates a destination path if it already exists, e.g.:
/// "doc.txt" -> "doc (copia).txt" -> "doc (copia 2).txt"
pub fn get_unique_path(dest: &Path) -> PathBuf {
    if !dest.exists() {
        return dest.to_path_buf();
    }

    let parent = dest.parent().unwrap_or_else(|| Path::new(""));
    let stem = dest
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = dest
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    let mut counter = 1;
    loop {
        let new_name = if counter == 1 {
            format!("{} (copia){}", stem, ext)
        } else {
            format!("{} (copia {}){}", stem, counter, ext)
        };
        let candidate = parent.join(new_name);
        if !candidate.exists() {
            return candidate;
        }
        counter += 1;
    }
}

/// Recursively copies a file or directory
pub fn copy_recursively(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let entry_type = entry.file_type()?;
            let dest_child = dst.join(entry.file_name());
            if entry_type.is_dir() {
                copy_recursively(&entry.path(), &dest_child)?;
            } else {
                fs::copy(entry.path(), dest_child)?;
            }
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

/// Moves a file or directory to a destination directory or file
pub fn move_path(src: &Path, dst: &Path) -> std::io::Result<()> {
    // Try simple rename first (fast, atomic on same filesystem)
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    // Fallback if moving across filesystem boundaries
    copy_recursively(src, dst)?;
    if src.is_dir() {
        fs::remove_dir_all(src)?;
    } else {
        fs::remove_file(src)?;
    }
    Ok(())
}

/// Moves a file or folder to trash using OS trash functionality, with fallback
pub fn trash_path(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Error al mover a papelera: {}", e))
}

/// Creates a new directory with disambiguation if already exists
pub fn create_folder(parent: &Path, base_name: &str) -> std::io::Result<PathBuf> {
    let candidate = parent.join(base_name);
    let target = get_unique_path(&candidate);
    fs::create_dir_all(&target)?;
    Ok(target)
}

/// Renames a file or folder
pub fn rename_path(old_path: &Path, new_name: &str) -> std::io::Result<PathBuf> {
    let parent = old_path.parent().unwrap_or_else(|| Path::new(""));
    let new_path = parent.join(new_name);
    if new_path.exists() && new_path != old_path {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "Ya existe un archivo o carpeta con ese nombre",
        ));
    }
    fs::rename(old_path, &new_path)?;
    Ok(new_path)
}
