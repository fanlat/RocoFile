use std::path::{Path, PathBuf};

use crate::fs::drives::{DriveItem, DriveKind};

/// Cloud synchronization status of a file or folder (Windows OneDrive / Google Drive Files On-Demand).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloudStatus {
    /// Normal local file/folder outside cloud sync, or status unknown.
    #[default]
    None,
    /// Online-only placeholder in the cloud, NOT downloaded locally.
    CloudOnly,
    /// Downloaded / cached locally on this PC; can be freed up to cloud-only.
    LocalCached,
    /// Pinned locally ("Always keep on this device").
    AlwaysLocal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudActionKind {
    /// Free up local space, leaving only a cloud placeholder ("Liberar espacio").
    FreeUpSpace,
    /// Always keep downloaded on this device ("Mantener siempre en este dispositivo").
    KeepAlwaysLocal,
    /// Download cloud-only file(s) now without pinning ("Descargar de la nube").
    DownloadNow,
}

// Windows file attribute flags for Cloud Files (OneDrive / Google Drive / CfApi)
pub const FILE_ATTRIBUTE_OFFLINE: u32 = 0x0000_1000;
pub const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
pub const FILE_ATTRIBUTE_PINNED: u32 = 0x0008_0000;
pub const FILE_ATTRIBUTE_UNPINNED: u32 = 0x0010_0000;
pub const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;

/// Maps raw Windows `dwFileAttributes` bitmask to `CloudStatus`.
pub fn cloud_status_from_windows_attributes(attrs: u32) -> CloudStatus {
    if (attrs & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_OFFLINE)) != 0 {
        CloudStatus::CloudOnly
    } else if (attrs & FILE_ATTRIBUTE_PINNED) != 0 {
        CloudStatus::AlwaysLocal
    } else if (attrs & FILE_ATTRIBUTE_UNPINNED) != 0 {
        CloudStatus::LocalCached
    } else {
        CloudStatus::None
    }
}

/// Returns true if `path` is inside a Linux GVfs cloud mount (`google-drive*` or `onedrive*`).
pub fn is_gvfs_cloud_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s.contains("/gvfs/google-drive") || s.contains("/gvfs/onedrive")
}

/// Detects cloud status from path and filesystem metadata.
/// - On Windows: reads `FILE_ATTRIBUTE_RECALL_ON_*`, `OFFLINE`, `PINNED`, `UNPINNED`.
/// - On Linux: treats files inside GVfs cloud mounts (`google-drive:`, `onedrive:`) as `CloudOnly`
///   so thumbnails don't trigger eager network downloads.
pub fn detect_cloud_status(path: &Path, metadata: &std::fs::Metadata) -> CloudStatus {
    #[cfg(target_os = "windows")]
    {
        let _ = path;
        use std::os::windows::fs::MetadataExt;
        cloud_status_from_windows_attributes(metadata.file_attributes())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = metadata;
        if is_gvfs_cloud_path(path) {
            CloudStatus::CloudOnly
        } else {
            CloudStatus::None
        }
    }
}

/// Returns the effective `CloudStatus` for an item, upgrading `CloudStatus::None` to
/// `CloudStatus::LocalCached` when the item resides inside a detected cloud drive folder.
pub fn effective_cloud_status(
    raw_status: CloudStatus,
    path: &Path,
    cloud_drives: &[DriveItem],
) -> CloudStatus {
    if raw_status != CloudStatus::None {
        return raw_status;
    }
    if is_path_in_cloud_drive(path, cloud_drives) {
        CloudStatus::LocalCached
    } else {
        CloudStatus::None
    }
}

fn path_starts_with_ci(path: &Path, prefix: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        let p_str = path.to_string_lossy().to_lowercase();
        let pref_str = prefix.to_string_lossy().to_lowercase();
        let pref_trimmed = pref_str.trim_end_matches(['\\', '/']);
        if p_str == pref_trimmed {
            return true;
        }
        p_str.starts_with(&format!("{}\\", pref_trimmed))
            || p_str.starts_with(&format!("{}/", pref_trimmed))
    }
    #[cfg(not(target_os = "windows"))]
    {
        path.starts_with(prefix)
    }
}

/// Checks if `path` is inside a known cloud drive (OneDrive, Google Drive, etc.).
pub fn is_path_in_cloud_drive(path: &Path, cloud_drives: &[DriveItem]) -> bool {
    if cloud_provider_label(path, cloud_drives).is_some() {
        return true;
    }
    false
}

/// Returns a display label for the cloud provider if `path` is inside a cloud folder.
pub fn cloud_provider_label(path: &Path, cloud_drives: &[DriveItem]) -> Option<&'static str> {
    for drive in cloud_drives {
        if let Some(drive_path) = &drive.path {
            if path_starts_with_ci(path, drive_path) {
                return Some(match drive.kind {
                    DriveKind::OneDrive => "OneDrive",
                    DriveKind::GoogleDrive => "Google Drive",
                    _ => "Nube",
                });
            }
        }
    }

    // Fallback heuristic for Windows / mounted Google Drive ("Mi unidad" / "My Drive") or OneDrive
    for comp in path.components() {
        if let std::path::Component::Normal(os_str) = comp {
            let s = os_str.to_string_lossy();
            let lower = s.to_lowercase();
            if lower == "onedrive" || lower.starts_with("onedrive - ") || lower.starts_with("onedrive_") {
                return Some("OneDrive");
            }
            if lower == "google drive" || lower == "googledrive" || lower == "mi unidad" || lower == "my drive" {
                return Some("Google Drive");
            }
        }
    }

    None
}

/// Executes a cloud Files On-Demand action (free up space, pin locally, or download)
/// on the given files/folders. Directories are processed recursively.
pub fn execute_cloud_action(paths: &[PathBuf], action: CloudActionKind) -> Result<usize, String> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::execute_cloud_action_windows(paths, action)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (paths, action);
        Err("Las opciones de nube (OneDrive / Google Drive a petición) solo están disponibles en Windows.".to_string())
    }
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    type HANDLE = *mut c_void;
    type HMODULE = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;
    type HRESULT = i32;

    const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;
    const INVALID_FILE_ATTRIBUTES: DWORD = 0xFFFF_FFFF;
    const OPEN_EXISTING: DWORD = 3;
    const FILE_SHARE_ALL: DWORD = 0x01 | 0x02 | 0x04;
    const FILE_READ_DATA: DWORD = 0x0001;
    const FILE_WRITE_DATA: DWORD = 0x0002;
    const FILE_READ_ATTRIBUTES: DWORD = 0x0080;
    const FILE_WRITE_ATTRIBUTES: DWORD = 0x0100;
    const FILE_FLAG_OPEN_NO_RECALL: DWORD = 0x0010_0000;

    type CfDehydrateFn = unsafe extern "system" fn(HANDLE, i64, i64, u32, *const c_void) -> HRESULT;
    type CfHydrateFn = unsafe extern "system" fn(HANDLE, i64, i64, u32, *mut c_void) -> HRESULT;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileAttributesW(lpFileName: *const u16) -> DWORD;
        fn SetFileAttributesW(lpFileName: *const u16, dwFileAttributes: DWORD) -> BOOL;
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: DWORD,
            dwShareMode: DWORD,
            lpSecurityAttributes: *const c_void,
            dwCreationDisposition: DWORD,
            dwFlagsAndAttributes: DWORD,
            hTemplateFile: HANDLE,
        ) -> HANDLE;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
        fn LoadLibraryW(lpLibFileName: *const u16) -> HMODULE;
        fn GetProcAddress(hModule: HMODULE, lpProcName: *const u8) -> *const c_void;
        fn FreeLibrary(hLibModule: HMODULE) -> BOOL;
    }

    struct CldApi {
        module: HMODULE,
        dehydrate: Option<CfDehydrateFn>,
        hydrate: Option<CfHydrateFn>,
    }

    impl CldApi {
        fn load() -> Self {
            let wide: Vec<u16> = "cldapi.dll\0".encode_utf16().collect();
            let module = unsafe { LoadLibraryW(wide.as_ptr()) };
            if module.is_null() {
                return Self {
                    module: std::ptr::null_mut(),
                    dehydrate: None,
                    hydrate: None,
                };
            }
            let dehydrate_ptr = unsafe { GetProcAddress(module, b"CfDehydratePlaceholder\0".as_ptr()) };
            let hydrate_ptr = unsafe { GetProcAddress(module, b"CfHydratePlaceholder\0".as_ptr()) };
            let dehydrate = if dehydrate_ptr.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute::<*const c_void, CfDehydrateFn>(dehydrate_ptr) })
            };
            let hydrate = if hydrate_ptr.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute::<*const c_void, CfHydrateFn>(hydrate_ptr) })
            };
            Self {
                module,
                dehydrate,
                hydrate,
            }
        }
    }

    impl Drop for CldApi {
        fn drop(&mut self) {
            if !self.module.is_null() {
                unsafe {
                    FreeLibrary(self.module);
                }
            }
        }
    }

    fn to_wide_null(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn set_pin_attributes(wide: &[u16], pin: bool) -> bool {
        let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES {
            return false;
        }
        let new_attrs = if pin {
            (attrs | FILE_ATTRIBUTE_PINNED) & !FILE_ATTRIBUTE_UNPINNED
        } else {
            (attrs | FILE_ATTRIBUTE_UNPINNED) & !FILE_ATTRIBUTE_PINNED
        };
        unsafe { SetFileAttributesW(wide.as_ptr(), new_attrs) != 0 }
    }

    fn dehydrate_file(path: &Path, cld: &CldApi) -> bool {
        let wide = to_wide_null(path);
        let mut ok = set_pin_attributes(&wide, false);
        if let Some(dehydrate_fn) = cld.dehydrate {
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    FILE_READ_ATTRIBUTES | FILE_WRITE_ATTRIBUTES | FILE_WRITE_DATA,
                    FILE_SHARE_ALL,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_FLAG_OPEN_NO_RECALL,
                    std::ptr::null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                let hr = unsafe { dehydrate_fn(handle, 0, -1, 0, std::ptr::null()) };
                unsafe { CloseHandle(handle) };
                if hr >= 0 {
                    ok = true;
                }
            }
        }
        ok
    }

    fn hydrate_file(path: &Path, cld: &CldApi) -> bool {
        let wide = to_wide_null(path);
        if let Some(hydrate_fn) = cld.hydrate {
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    FILE_READ_ATTRIBUTES | FILE_READ_DATA,
                    FILE_SHARE_ALL,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                let hr = unsafe { hydrate_fn(handle, 0, -1, 0, std::ptr::null_mut()) };
                unsafe { CloseHandle(handle) };
                if hr >= 0 {
                    return true;
                }
            }
        }
        // Fallback: opening and reading 1 byte triggers OS cloud provider download
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open(path) {
            let mut buf = [0u8; 1];
            let _ = f.read(&mut buf);
            return true;
        }
        false
    }

    fn process_entry_recursive(
        path: &Path,
        action: CloudActionKind,
        cld: &CldApi,
        count: &mut usize,
    ) {
        let is_dir = std::fs::symlink_metadata(path)
            .map(|m| m.is_dir())
            .unwrap_or(false);

        if is_dir {
            let wide = to_wide_null(path);
            match action {
                CloudActionKind::FreeUpSpace => {
                    if set_pin_attributes(&wide, false) {
                        *count += 1;
                    }
                }
                CloudActionKind::KeepAlwaysLocal => {
                    if set_pin_attributes(&wide, true) {
                        *count += 1;
                    }
                }
                CloudActionKind::DownloadNow => {}
            }
            if let Ok(entries) = std::fs::read_dir(path) {
                for entry in entries.flatten() {
                    process_entry_recursive(&entry.path(), action, cld, count);
                }
            }
        } else {
            let ok = match action {
                CloudActionKind::FreeUpSpace => dehydrate_file(path, cld),
                CloudActionKind::KeepAlwaysLocal => {
                    let wide = to_wide_null(path);
                    let pinned = set_pin_attributes(&wide, true);
                    let hydrated = hydrate_file(path, cld);
                    pinned || hydrated
                }
                CloudActionKind::DownloadNow => hydrate_file(path, cld),
            };
            if ok {
                *count += 1;
            }
        }
    }

    pub fn execute_cloud_action_windows(
        paths: &[PathBuf],
        action: CloudActionKind,
    ) -> Result<usize, String> {
        let cld = CldApi::load();
        let mut count = 0usize;
        for p in paths {
            process_entry_recursive(p, action, &cld, &mut count);
        }
        if count == 0 {
            Err("No se pudo modificar el estado en la nube de los elementos seleccionados.".to_string())
        } else {
            Ok(count)
        }
    }
}
