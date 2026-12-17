use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns the default filesystem root path for the current operating system
/// (`/` on Unix, `%SystemDrive%\` or `C:\` on Windows).
pub fn default_root_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(drive) = std::env::var("SystemDrive") {
            let trimmed = drive.trim().trim_end_matches('\\').trim_end_matches('/');
            if !trimmed.is_empty() {
                return PathBuf::from(format!("{}\\", trimmed));
            }
        }
        PathBuf::from("C:\\")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("/")
    }
}

/// Returns true when `path` is a filesystem root (e.g. `/` on Unix or `C:\` on Windows).
pub fn is_root_path(path: &Path) -> bool {
    path.parent().is_none()
}

/// Returns a clean human-readable display name for any path, handling both normal
/// folder/file names and root paths (`/` on Unix, `C:\` on Windows).
pub fn path_display_name(path: &Path) -> String {
    if let Some(name) = path.file_name() {
        let s = name.to_string_lossy().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    let full = path.to_string_lossy().to_string();
    if !full.is_empty() {
        full
    } else {
        default_root_path().to_string_lossy().to_string()
    }
}

/// Cross-platform hidden file/folder detection:
/// - Unix: leading `.` in filename
/// - Windows: leading `.` OR `FILE_ATTRIBUTE_HIDDEN` (`0x2`)
pub fn is_hidden_entry(name: &str, metadata: Option<&std::fs::Metadata>) -> bool {
    if name.starts_with('.') {
        return true;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
        if let Some(meta) = metadata {
            return (meta.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0;
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = metadata;

    false
}

/// Prevents background helper processes (`ffmpeg`, `pdftoppm`, `tar`, `7z`, `cmd`, etc.)
/// from briefly flashing a black console window on Windows. No-op on Unix.
pub fn hide_console_window(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Converts a Windows drive path like `C:\Users\foo` or `C:/Users/foo` into an RFC 8089
/// URI path segment `/C:/Users/foo`, leaving Unix paths untouched.
#[allow(dead_code)]
pub fn normalize_path_str_for_file_uri(path_str: &str) -> String {
    let bytes = path_str.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let normalized = path_str.replace('\\', "/");
        format!("/{}", normalized)
    } else {
        path_str.to_string()
    }
}

/// Normalizes a decoded `file://` URI path on Windows (e.g. `/C:/Users/foo` -> `C:\Users\foo`).
/// Leaves Unix paths untouched.
#[allow(dead_code)]
pub fn normalize_decoded_uri_path_for_os(decoded: String, is_windows: bool) -> String {
    if is_windows {
        let bytes = decoded.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            return decoded[1..].replace('/', "\\");
        }
    }
    decoded
}
