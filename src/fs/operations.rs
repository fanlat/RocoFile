use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Returns true if `candidate` is the same path as `ancestor` or nested inside it.
pub fn is_same_or_descendant(ancestor: &Path, candidate: &Path) -> bool {
    candidate == ancestor || candidate.starts_with(ancestor)
}

/// Percent-decodes a `file://` URI into a filesystem `PathBuf`.
pub fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.trim().strip_prefix("file://")?;
    let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{}", after_localhost)
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };

    let bytes = path_part.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                decoded.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }

    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        Some(PathBuf::from(OsString::from_vec(decoded)))
    }
    #[cfg(not(unix))]
    {
        String::from_utf8(decoded).ok().map(|s| {
            PathBuf::from(crate::fs::platform::normalize_decoded_uri_path_for_os(
                s,
                cfg!(target_os = "windows"),
            ))
        })
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses clipboard text in `x-special/gnome-copied-files` or `text/uri-list` format
/// into a `(ClipboardMode, Vec<PathBuf>)`.
pub fn parse_clipboard_file_uris(text: &str) -> Option<(ClipboardMode, Vec<PathBuf>)> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next()?;

    let (mode, first_uri) = match first {
        "copy" => (ClipboardMode::Copy, None),
        "cut" => (ClipboardMode::Cut, None),
        _ => (ClipboardMode::Copy, Some(first)),
    };

    let mut paths = Vec::new();
    for line in first_uri.into_iter().chain(lines) {
        if line.starts_with('#') {
            continue;
        }
        if let Some(p) = file_uri_to_path(line) {
            paths.push(p);
        }
    }

    if paths.is_empty() {
        None
    } else {
        Some((mode, paths))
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

const COMPOUND_TAR_EXTS: &[&str] = &[
    ".tar.gz",
    ".tar.bz2",
    ".tar.xz",
    ".tar.zst",
    ".tar.lz",
    ".tar.lzma",
];

/// Returns true if `path` has a supported compressed archive extension.
pub fn is_extractable_archive(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    if COMPOUND_TAR_EXTS.iter().any(|ext| lower.ends_with(ext)) {
        return true;
    }
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .as_deref(),
        Some(
            "zip"
                | "tar"
                | "tgz"
                | "tbz2"
                | "tbz"
                | "txz"
                | "tzst"
                | "7z"
                | "rar"
                | "gz"
                | "bz2"
                | "xz"
                | "zst"
        )
    )
}

/// Strips compound archive extensions like `.tar.gz` or simple ones like `.zip` to produce a clean folder name.
pub fn archive_stem(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "extraido".to_string());
    let lower = name.to_lowercase();

    for suffix in COMPOUND_TAR_EXTS {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            return name[..name.len() - suffix.len()].to_string();
        }
    }

    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "extraido".to_string())
}

/// Extracts an archive either directly into its parent folder (`into_subfolder == false`)
/// or into a newly created subfolder named after the archive (`into_subfolder == true`).
/// Returns the destination directory path on success.
pub fn extract_archive(archive_path: &Path, into_subfolder: bool) -> Result<PathBuf, String> {
    if !archive_path.is_file() {
        return Err("El archivo comprimido no existe".to_string());
    }

    let parent = archive_path
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta destino".to_string())?;

    let dest_dir = if into_subfolder {
        let stem = archive_stem(archive_path);
        let candidate = parent.join(stem);
        let unique = get_unique_path(&candidate);
        fs::create_dir_all(&unique)
            .map_err(|e| format!("No se pudo crear la carpeta destino: {}", e))?;
        unique
    } else {
        parent.to_path_buf()
    };

    let lower_name = archive_path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let ext = archive_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let result = if ext == "zip" {
        extract_zip_native(archive_path, &dest_dir).or_else(|native_err| {
            // Fallback to unzip or 7z for non-deflate zip methods (e.g. LZMA / Deflate64)
            run_extract_cmd("unzip", &["-o", "-q", &archive_path.to_string_lossy(), "-d", &dest_dir.to_string_lossy()])
                .or_else(|_| run_7z_extract(archive_path, &dest_dir))
                .map_err(|_| native_err)
        })
    } else if COMPOUND_TAR_EXTS.iter().any(|s| lower_name.ends_with(s))
        || matches!(ext.as_str(), "tar" | "tgz" | "tbz2" | "tbz" | "txz" | "tzst")
    {
        run_extract_cmd(
            "tar",
            &[
                "-xf",
                &archive_path.to_string_lossy(),
                "-C",
                &dest_dir.to_string_lossy(),
            ],
        )
    } else if ext == "7z" {
        run_7z_extract(archive_path, &dest_dir)
    } else if ext == "rar" {
        let mut dest_with_slash = dest_dir.to_string_lossy().to_string();
        if !dest_with_slash.ends_with('/') && !dest_with_slash.ends_with('\\') {
            dest_with_slash.push(std::path::MAIN_SEPARATOR);
        }
        run_extract_cmd("unrar", &["x", "-o+", "-y", &archive_path.to_string_lossy(), &dest_with_slash])
            .or_else(|_| run_7z_extract(archive_path, &dest_dir))
    } else if matches!(ext.as_str(), "gz" | "bz2" | "xz" | "zst") {
        extract_single_compressed_file(archive_path, &dest_dir, &ext)
    } else {
        Err(format!("Formato no soportado: .{}", ext))
    };

    if let Err(err) = result {
        // Remove empty subfolder if we created one and extraction failed completely
        if into_subfolder {
            if let Ok(mut entries) = fs::read_dir(&dest_dir) {
                if entries.next().is_none() {
                    let _ = fs::remove_dir(&dest_dir);
                }
            }
        }
        return Err(err);
    }

    Ok(dest_dir)
}

fn extract_zip_native(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = fs::File::open(archive_path)
        .map_err(|e| format!("No se pudo abrir el archivo ZIP: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Archivo ZIP inválido: {}", e))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Error leyendo entrada del ZIP: {}", e))?;

        let Some(enclosed) = entry.enclosed_name() else {
            continue; // Skip unsafe paths (Zip-Slip protection)
        };
        let out_path = dest_dir.join(enclosed);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Error creando carpeta: {}", e))?;
        } else {
            if let Some(p) = out_path.parent() {
                fs::create_dir_all(p)
                    .map_err(|e| format!("Error creando carpeta padre: {}", e))?;
            }
            let mut outfile = fs::File::create(&out_path)
                .map_err(|e| format!("Error creando archivo extraído: {}", e))?;
            io::copy(&mut entry, &mut outfile)
                .map_err(|e| format!("Error escribiendo archivo extraído: {}", e))?;

            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(mode));
            }
        }
    }

    Ok(())
}

fn run_7z_extract(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let out_flag = format!("-o{}", dest_dir.to_string_lossy());
    let src = archive_path.to_string_lossy().to_string();
    run_extract_cmd("7z", &["x", "-y", &out_flag, &src])
        .or_else(|_| run_extract_cmd("7za", &["x", "-y", &out_flag, &src]))
}

fn run_extract_cmd(program: &str, args: &[&str]) -> Result<(), String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    crate::fs::platform::hide_console_window(&mut cmd);
    let output = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar '{}': {}", program, e))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() {
            format!("'{}' terminó con error", program)
        } else {
            stderr.lines().next().unwrap_or(&stderr).to_string()
        };
        Err(msg)
    }
}

fn extract_single_compressed_file(archive_path: &Path, dest_dir: &Path, ext: &str) -> Result<(), String> {
    let tool = match ext {
        "gz" => "gzip",
        "bz2" => "bzip2",
        "xz" => "xz",
        "zst" => "zstd",
        _ => return Err(format!("Formato no soportado: .{}", ext)),
    };

    let out_name = archive_stem(archive_path);
    let out_path = get_unique_path(&dest_dir.join(out_name));

    let mut cmd = Command::new(tool);
    cmd.args(["-dc", &archive_path.to_string_lossy()]);
    crate::fs::platform::hide_console_window(&mut cmd);
    let output = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar '{}': {}", tool, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Error al descomprimir con {}", tool)
        } else {
            stderr
        });
    }

    fs::write(&out_path, &output.stdout)
        .map_err(|e| format!("Error al escribir el archivo descomprimido: {}", e))?;
    Ok(())
}
