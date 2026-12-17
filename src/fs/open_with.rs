use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub is_default: bool,
    pub is_exact_match: bool,
    pub terminal: bool,
}

#[derive(Debug, Clone, Default)]
pub struct OpenWithDiscovery {
    pub mime_type: Option<String>,
    pub recommended_apps: Vec<AppEntry>,
    pub other_apps: Vec<AppEntry>,
}

/// Discovers applications suitable for opening `path`, splitting them into
/// `recommended_apps` (exact MIME match, wildcard match, and similar/compatible apps)
/// and `other_apps` (all remaining installed GUI applications).
pub fn find_apps_for_path(path: &Path) -> OpenWithDiscovery {
    #[cfg(target_os = "linux")]
    {
        find_apps_for_path_linux(path)
    }
    #[cfg(target_os = "macos")]
    {
        find_apps_for_path_macos(path)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = path;
        OpenWithDiscovery::default()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        OpenWithDiscovery::default()
    }
}

/// Launches `path` using the given `AppEntry`.
pub fn open_file_with_app(path: &Path, app: &AppEntry) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        if app.exec.starts_with("open -a ") {
            let app_path = &app.exec["open -a ".len()..];
            Command::new("open")
                .arg("-a")
                .arg(app_path)
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("No se pudo abrir con {}: {}", app.name, e))?;
            return Ok(());
        }
    }

    let args = build_exec_args(&app.exec, path);
    if args.is_empty() {
        return Err(format!("Comando inválido para {}", app.name));
    }

    if app.terminal {
        #[cfg(target_os = "linux")]
        {
            if spawn_in_terminal(&args).is_ok() {
                return Ok(());
            }
        }
    }

    let mut cmd = Command::new(&args[0]);
    cmd.args(&args[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::fs::platform::hide_console_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("No se pudo iniciar {}: {}", app.name, e))?;
    Ok(())
}

/// Launches `path` using a user-entered custom command string.
pub fn open_file_with_command(path: &Path, command_str: &str) -> Result<(), String> {
    let trimmed = command_str.trim();
    if trimmed.is_empty() {
        return Err("Introduce un comando válido".to_string());
    }
    let mut parts = split_exec_tokens(trimmed);
    if parts.is_empty() {
        return Err("Introduce un comando válido".to_string());
    }

    let path_str = path.to_string_lossy().to_string();
    let mut replaced = false;
    for part in &mut parts[1..] {
        if part.contains("{}") {
            *part = part.replace("{}", &path_str);
            replaced = true;
        }
    }
    if !replaced {
        parts.push(path_str);
    }

    let mut cmd = Command::new(&parts[0]);
    cmd.args(&parts[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::fs::platform::hide_console_window(&mut cmd);
    cmd.spawn()
        .map_err(|e| format!("No se pudo ejecutar '{}': {}", parts[0], e))?;
    Ok(())
}

/// Opens the native Windows "Open with" dialog when available.
#[allow(dead_code)]
pub fn open_native_windows_open_with(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("rundll32.exe");
        cmd.arg("shell32.dll,OpenAs_RunDLL").arg(path);
        crate::fs::platform::hide_console_window(&mut cmd);
        cmd.spawn()
            .map_err(|e| format!("No se pudo abrir el diálogo del sistema: {}", e))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Err("Diálogo nativo no disponible en esta plataforma".to_string())
    }
}

/// Splits a `.desktop` `Exec=` line or shell-like command into argument tokens,
/// honoring single/double quotes and backslash escapes.
pub fn split_exec_tokens(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    let mut has_token = false;

    for ch in exec.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            has_token = true;
            continue;
        }
        if in_single {
            if ch == '\'' {
                in_single = false;
            } else {
                current.push(ch);
            }
            has_token = true;
            continue;
        }
        if in_double {
            if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            } else {
                current.push(ch);
            }
            has_token = true;
            continue;
        }

        match ch {
            '\\' => {
                escaped = true;
                has_token = true;
            }
            '\'' => {
                in_single = true;
                has_token = true;
            }
            '"' => {
                in_double = true;
                has_token = true;
            }
            c if c.is_whitespace() => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            c => {
                current.push(c);
                has_token = true;
            }
        }
    }

    if has_token {
        tokens.push(current);
    }

    tokens
}

/// Expands XDG `Exec=` field codes (`%f`, `%F`, `%u`, `%U`, etc.) for `path`.
pub fn build_exec_args(exec: &str, path: &Path) -> Vec<String> {
    let raw_tokens = split_exec_tokens(exec);
    if raw_tokens.is_empty() {
        return Vec::new();
    }

    let path_str = path.to_string_lossy().to_string();
    let uri_str = crate::os_dnd::path_to_file_uri(path);
    let mut out = Vec::with_capacity(raw_tokens.len() + 1);
    let mut inserted_target = false;

    for (idx, token) in raw_tokens.into_iter().enumerate() {
        if idx == 0 {
            out.push(token);
            continue;
        }

        match token.as_str() {
            "%f" | "%F" => {
                out.push(path_str.clone());
                inserted_target = true;
            }
            "%u" | "%U" => {
                out.push(uri_str.clone());
                inserted_target = true;
            }
            "%i" | "%c" | "%k" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {
                // Deprecated or metadata field codes are omitted
            }
            _ => {
                let mut expanded = token;
                if expanded.contains("%f") || expanded.contains("%F") {
                    expanded = expanded.replace("%f", &path_str).replace("%F", &path_str);
                    inserted_target = true;
                }
                if expanded.contains("%u") || expanded.contains("%U") {
                    expanded = expanded.replace("%u", &uri_str).replace("%U", &uri_str);
                    inserted_target = true;
                }
                if !expanded.is_empty() {
                    out.push(expanded);
                }
            }
        }
    }

    if !inserted_target {
        out.push(path_str);
    }

    out
}

/// Guess MIME type from file extension as a fast fallback when `xdg-mime` is unavailable.
pub fn guess_mime_from_extension(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        "tiff" | "tif" => Some("image/tiff"),
        "avif" => Some("image/avif"),
        "pdf" => Some("application/pdf"),
        "txt" | "log" | "cfg" | "conf" | "ini" => Some("text/plain"),
        "md" | "markdown" => Some("text/markdown"),
        "rs" => Some("text/x-rust"),
        "py" => Some("text/x-python"),
        "js" | "mjs" => Some("application/javascript"),
        "ts" | "tsx" => Some("text/typescript"),
        "json" => Some("application/json"),
        "toml" => Some("application/toml"),
        "yaml" | "yml" => Some("application/x-yaml"),
        "xml" => Some("application/xml"),
        "html" | "htm" => Some("text/html"),
        "css" => Some("text/css"),
        "sh" | "bash" | "zsh" => Some("application/x-shellscript"),
        "c" | "h" => Some("text/x-csrc"),
        "cpp" | "cc" | "hpp" => Some("text/x-c++src"),
        "csv" => Some("text/csv"),
        "mp4" | "m4v" => Some("video/mp4"),
        "mkv" => Some("video/x-matroska"),
        "webm" => Some("video/webm"),
        "avi" => Some("video/x-msvideo"),
        "mov" => Some("video/quicktime"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "flac" => Some("audio/flac"),
        "ogg" | "oga" => Some("audio/ogg"),
        "m4a" => Some("audio/mp4"),
        "zip" => Some("application/zip"),
        "tar" => Some("application/x-tar"),
        "gz" | "tgz" => Some("application/gzip"),
        "7z" => Some("application/x-7z-compressed"),
        "rar" => Some("application/vnd.rar"),
        "doc" => Some("application/msword"),
        "docx" => Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        "xls" => Some("application/vnd.ms-excel"),
        "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        "ppt" => Some("application/vnd.ms-powerpoint"),
        "pptx" => Some("application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        "odt" => Some("application/vnd.oasis.opendocument.text"),
        "ods" => Some("application/vnd.oasis.opendocument.spreadsheet"),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct ParsedDesktopEntry {
    pub id: String,
    pub name: String,
    pub generic_name: Option<String>,
    pub exec: String,
    pub icon: Option<String>,
    pub mime_types: Vec<String>,
    pub terminal: bool,
}

/// Parses a `.desktop` file's `[Desktop Entry]` section.
pub fn parse_desktop_entry(id: &str, content: &str, preferred_lang: Option<&str>) -> Option<ParsedDesktopEntry> {
    let mut in_desktop_entry = false;
    let mut entry_type: Option<String> = None;
    let mut name: Option<String> = None;
    let mut localized_name: Option<String> = None;
    let mut generic_name: Option<String> = None;
    let mut localized_generic: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut mime_types = Vec::new();
    let mut hidden = false;
    let mut no_display = false;
    let mut terminal = false;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if line == "[Desktop Entry]" {
                in_desktop_entry = true;
            } else if in_desktop_entry {
                break;
            }
            continue;
        }
        if !in_desktop_entry {
            continue;
        }

        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();

        match key {
            "Type" => entry_type = Some(val.to_string()),
            "Name" => name = Some(val.to_string()),
            "GenericName" => generic_name = Some(val.to_string()),
            "Exec" => exec = Some(val.to_string()),
            "Icon" => {
                if !val.is_empty() {
                    icon = Some(val.to_string());
                }
            }
            "MimeType" => {
                for m in val.split(';') {
                    let m = m.trim().to_lowercase();
                    if !m.is_empty() {
                        mime_types.push(m);
                    }
                }
            }
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
            "Terminal" => terminal = val.eq_ignore_ascii_case("true"),
            _ => {
                if let Some(lang) = preferred_lang {
                    if key == format!("Name[{}]", lang) && !val.is_empty() {
                        localized_name = Some(val.to_string());
                    } else if key == format!("GenericName[{}]", lang) && !val.is_empty() {
                        localized_generic = Some(val.to_string());
                    }
                }
            }
        }
    }

    if hidden || no_display {
        return None;
    }
    if entry_type.as_deref() != Some("Application") {
        return None;
    }
    let final_name = localized_name.or(name)?;
    let final_exec = exec?;
    if final_name.trim().is_empty() || final_exec.trim().is_empty() {
        return None;
    }

    Some(ParsedDesktopEntry {
        id: id.to_string(),
        name: final_name,
        generic_name: localized_generic.or(generic_name),
        exec: final_exec,
        icon,
        mime_types,
        terminal,
    })
}

/// Scores how well a `.desktop` entry matches a target MIME type.
/// Returns `(score, is_exact_match)`. `score == 0` means unrelated.
pub fn score_mime_match(app_mimes: &[String], target_mime: Option<&str>, is_default: bool) -> (i32, bool) {
    let mut score = 0;
    let mut is_exact = false;

    if let Some(target) = target_mime {
        let target_lower = target.to_lowercase();
        let family = target_lower.split('/').next().unwrap_or("");
        let wildcard = format!("{}/*", family);

        if app_mimes.iter().any(|m| m == &target_lower) {
            score = 100;
            is_exact = true;
        } else if !family.is_empty() && app_mimes.iter().any(|m| m == &wildcard) {
            score = 80;
            is_exact = true;
        } else if is_text_like_mime(&target_lower) && app_mimes.iter().any(|m| m == "text/plain") {
            score = 60;
        } else if matches!(family, "image" | "video" | "audio" | "text")
            && app_mimes
                .iter()
                .any(|m| m.starts_with(&format!("{}/", family)))
        {
            score = 30;
        }
    }

    if is_default {
        score += 50;
        is_exact = true;
    }

    (score, is_exact)
}

fn is_text_like_mime(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/json"
                | "application/xml"
                | "application/javascript"
                | "application/x-javascript"
                | "application/x-shellscript"
                | "application/x-yaml"
                | "application/toml"
                | "application/sql"
                | "application/x-httpd-php"
        )
}

#[cfg(target_os = "linux")]
fn detect_mime_type_linux(path: &Path) -> Option<String> {
    if let Ok(output) = Command::new("xdg-mime")
        .arg("query")
        .arg("filetype")
        .arg(path)
        .output()
    {
        if output.status.success() {
            let s = String::from_utf8_lossy(&output.stdout).trim().to_lowercase();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    guess_mime_from_extension(path).map(|s| s.to_string())
}

#[cfg(target_os = "linux")]
fn detect_default_app_id_linux(mime: &str) -> Option<String> {
    let output = Command::new("xdg-mime")
        .arg("query")
        .arg("default")
        .arg(mime)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(target_os = "linux")]
fn xdg_application_dirs() -> Vec<PathBuf> {
    let mut dirs_list = Vec::new();

    if let Ok(data_home) = std::env::var("XDG_DATA_HOME") {
        if !data_home.trim().is_empty() {
            dirs_list.push(PathBuf::from(data_home).join("applications"));
        }
    } else if let Some(home) = dirs::home_dir() {
        dirs_list.push(home.join(".local/share/applications"));
        dirs_list.push(home.join(".local/share/flatpak/exports/share/applications"));
    }

    dirs_list.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));

    if let Ok(data_dirs) = std::env::var("XDG_DATA_DIRS") {
        for d in data_dirs.split(':').filter(|s| !s.trim().is_empty()) {
            dirs_list.push(PathBuf::from(d).join("applications"));
        }
    } else {
        dirs_list.push(PathBuf::from("/usr/local/share/applications"));
        dirs_list.push(PathBuf::from("/usr/share/applications"));
    }

    let mut seen = HashSet::new();
    dirs_list
        .into_iter()
        .filter(|d| seen.insert(d.clone()))
        .collect()
}

#[cfg(target_os = "linux")]
fn preferred_lang_code() -> Option<String> {
    let lang = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .ok()?;
    let short = lang.split('.').next()?.split('_').next()?.trim();
    if short.is_empty() || short == "C" || short == "POSIX" {
        None
    } else {
        Some(short.to_string())
    }
}

#[cfg(target_os = "linux")]
fn find_apps_for_path_linux(path: &Path) -> OpenWithDiscovery {
    let mime_type = detect_mime_type_linux(path);
    let default_id = mime_type
        .as_deref()
        .and_then(detect_default_app_id_linux);
    let preferred_lang = preferred_lang_code();

    let mut entries_by_id: HashMap<String, ParsedDesktopEntry> = HashMap::new();
    for app_dir in xdg_application_dirs() {
        let Ok(read_dir) = std::fs::read_dir(&app_dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(file_name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if entries_by_id.contains_key(file_name) {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&p) else {
                continue;
            };
            if let Some(parsed) = parse_desktop_entry(file_name, &content, preferred_lang.as_deref()) {
                entries_by_id.insert(file_name.to_string(), parsed);
            }
        }
    }

    let mut recommended_scored: Vec<(i32, AppEntry)> = Vec::new();
    let mut other_apps: Vec<AppEntry> = Vec::new();
    let mut seen_names_exec: HashSet<(String, String)> = HashSet::new();

    for parsed in entries_by_id.into_values() {
        let dedup_key = (parsed.name.to_lowercase(), parsed.exec.clone());
        if !seen_names_exec.insert(dedup_key) {
            continue;
        }

        let is_default = default_id.as_deref() == Some(parsed.id.as_str());
        let (score, is_exact_match) = score_mime_match(
            &parsed.mime_types,
            mime_type.as_deref(),
            is_default,
        );

        let app = AppEntry {
            id: parsed.id,
            name: parsed.name,
            generic_name: parsed.generic_name,
            exec: parsed.exec,
            icon: parsed.icon,
            is_default,
            is_exact_match,
            terminal: parsed.terminal,
        };

        if score > 0 {
            recommended_scored.push((score, app));
        } else {
            other_apps.push(app);
        }
    }

    recommended_scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
    });
    other_apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    OpenWithDiscovery {
        mime_type,
        recommended_apps: recommended_scored.into_iter().map(|(_, app)| app).collect(),
        other_apps,
    }
}

#[cfg(target_os = "linux")]
fn spawn_in_terminal(args: &[String]) -> Result<(), ()> {
    let terminals = [
        ("x-terminal-emulator", "-e"),
        ("gnome-terminal", "--"),
        ("konsole", "-e"),
        ("xfce4-terminal", "-e"),
        ("alacritty", "-e"),
        ("kitty", "--"),
    ];
    for (term, flag) in terminals {
        if let Ok(_) = Command::new(term)
            .arg(flag)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            return Ok(());
        }
    }
    Err(())
}

#[cfg(target_os = "macos")]
fn find_apps_for_path_macos(path: &Path) -> OpenWithDiscovery {
    let mime_type = guess_mime_from_extension(path).map(|s| s.to_string());
    let mut other_apps = Vec::new();
    for apps_dir in [PathBuf::from("/Applications"), PathBuf::from("/System/Applications")] {
        if let Ok(rd) = std::fs::read_dir(apps_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("app") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        other_apps.push(AppEntry {
                            id: p.to_string_lossy().to_string(),
                            name: stem.to_string(),
                            generic_name: None,
                            exec: format!("open -a {}", p.to_string_lossy()),
                            icon: None,
                            is_default: false,
                            is_exact_match: false,
                            terminal: false,
                        });
                    }
                }
            }
        }
    }
    other_apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    OpenWithDiscovery {
        mime_type,
        recommended_apps: Vec::new(),
        other_apps,
    }
}
