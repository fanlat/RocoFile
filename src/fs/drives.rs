use std::path::PathBuf;
#[cfg(target_os = "linux")]
use std::path::Path;
#[cfg(target_os = "linux")]
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
#[cfg(target_os = "linux")]
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum DriveKind {
    GoogleDrive,
    OneDrive,
    LocalDisk,
    MountedPartition,
    UnmountedPartition,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DriveItem {
    pub id: String,
    pub name: String,
    pub kind: DriveKind,
    pub path: Option<PathBuf>,
    pub device_path: Option<String>,
    pub activation_uri: Option<String>,
    pub size_desc: String,
    pub fs_type: String,
    pub is_mounted: bool,
    pub can_mount: bool,
    pub can_unmount: bool,
}

#[cfg(target_os = "linux")]
#[derive(Deserialize, Default, Clone)]
struct LsblkOutput {
    blockdevices: Vec<LsblkDevice>,
}

#[cfg(target_os = "linux")]
#[derive(Deserialize, Default, Clone)]
struct LsblkDevice {
    name: String,
    label: Option<String>,
    fstype: Option<String>,
    size: Option<String>,
    mountpoints: Option<Vec<Option<String>>>,
    model: Option<String>,
    path: Option<String>,
    children: Option<Vec<LsblkDevice>>,
}

pub struct DriveManager;

impl DriveManager {
    /// Detects all cloud drives and storage disks/partitions
    pub fn detect() -> (Vec<DriveItem>, Vec<DriveItem>) {
        let cloud = Self::detect_cloud();
        let disks = Self::detect_disks();
        (cloud, disks)
    }

    #[cfg(target_os = "linux")]
    fn find_gvfs_onedrive_path() -> Option<PathBuf> {
        let run_user = Path::new("/run/user");
        if let Ok(entries) = std::fs::read_dir(run_user) {
            for entry in entries.flatten() {
                let gvfs = entry.path().join("gvfs");
                if gvfs.exists() {
                    if let Ok(g_entries) = std::fs::read_dir(&gvfs) {
                        for g in g_entries.flatten() {
                            let name = g.file_name().to_string_lossy().to_string();
                            if name.starts_with("onedrive") {
                                return Some(g.path());
                            }
                        }
                    }
                }
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    fn find_gvfs_gdrive_path() -> Option<PathBuf> {
        let run_user = Path::new("/run/user");
        if let Ok(entries) = std::fs::read_dir(run_user) {
            for entry in entries.flatten() {
                let gvfs = entry.path().join("gvfs");
                if gvfs.exists() {
                    if let Ok(g_entries) = std::fs::read_dir(&gvfs) {
                        for g in g_entries.flatten() {
                            let name = g.file_name().to_string_lossy().to_string();
                            if name.starts_with("google-drive") {
                                return Some(g.path());
                            }
                        }
                    }
                }
            }
        }
        None
    }

    #[cfg(target_os = "linux")]
    fn detect_cloud() -> Vec<DriveItem> {
        let mut items = Vec::new();

        // 1. Google Drive
        let mut gdrive_found = false;
        if let Some(gvfs_path) = Self::find_gvfs_gdrive_path() {
            items.push(DriveItem {
                id: "gdrive_gvfs".to_string(),
                name: "Google Drive".to_string(),
                kind: DriveKind::GoogleDrive,
                path: Some(gvfs_path),
                device_path: None,
                activation_uri: None,
                size_desc: "Nube".to_string(),
                fs_type: "gvfs".to_string(),
                is_mounted: true,
                can_mount: false,
                can_unmount: true,
            });
            gdrive_found = true;
        }

        if !gdrive_found {
            if let Some(home) = dirs::home_dir() {
                let local_gdrive = home.join("GoogleDrive");
                if local_gdrive.exists() {
                    items.push(DriveItem {
                        id: "gdrive_local".to_string(),
                        name: "Google Drive".to_string(),
                        kind: DriveKind::GoogleDrive,
                        path: Some(local_gdrive),
                        device_path: None,
                        activation_uri: None,
                        size_desc: "Sincronizado".to_string(),
                        fs_type: "drive".to_string(),
                        is_mounted: true,
                        can_mount: false,
                        can_unmount: false,
                    });
                }
            }
        }

        // 2. OneDrive
        let mut onedrive_uri = None;
        let mut onedrive_label = "OneDrive".to_string();

        if let Ok(output) = Command::new("gio").args(["mount", "-l", "-i"]).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("activation_root=onedrive://") || trimmed.starts_with("uuid=onedrive://") {
                    if let Some(uri) = trimmed.split('=').nth(1) {
                        let uri_str = uri.trim().to_string();
                        if !uri_str.is_empty() {
                            onedrive_uri = Some(uri_str.clone());
                            if let Some(rest) = uri_str.strip_prefix("onedrive://") {
                                if let Some((user, host)) = rest.split_once('@') {
                                    let host_clean = host.trim_end_matches('/');
                                    onedrive_label = format!("OneDrive ({}@{})", user, host_clean);
                                }
                            }
                        }
                    }
                }
            }
        }

        let gvfs_onedrive = Self::find_gvfs_onedrive_path();

        if let Some(path) = gvfs_onedrive {
            items.push(DriveItem {
                id: "onedrive_mounted".to_string(),
                name: onedrive_label,
                kind: DriveKind::OneDrive,
                path: Some(path),
                device_path: None,
                activation_uri: onedrive_uri,
                size_desc: "Conectado".to_string(),
                fs_type: "onedrive".to_string(),
                is_mounted: true,
                can_mount: false,
                can_unmount: true,
            });
        } else if let Some(uri) = onedrive_uri {
            items.push(DriveItem {
                id: "onedrive_unmounted".to_string(),
                name: onedrive_label,
                kind: DriveKind::OneDrive,
                path: None,
                device_path: None,
                activation_uri: Some(uri),
                size_desc: "Por montar".to_string(),
                fs_type: "onedrive".to_string(),
                is_mounted: false,
                can_mount: true,
                can_unmount: false,
            });
        } else if let Some(home) = dirs::home_dir() {
            let local_onedrive = home.join("OneDrive");
            if local_onedrive.exists() {
                items.push(DriveItem {
                    id: "onedrive_local".to_string(),
                    name: "OneDrive".to_string(),
                    kind: DriveKind::OneDrive,
                    path: Some(local_onedrive),
                    device_path: None,
                    activation_uri: None,
                    size_desc: "Carpeta local".to_string(),
                    fs_type: "onedrive".to_string(),
                    is_mounted: true,
                    can_mount: false,
                    can_unmount: false,
                });
            }
        }

        items
    }

    #[cfg(target_os = "linux")]
    fn detect_disks() -> Vec<DriveItem> {
        let mut items = Vec::new();

        let output = match Command::new("lsblk")
            .args(["-J", "-o", "NAME,LABEL,FSTYPE,SIZE,MOUNTPOINTS,UUID,MODEL,PATH"])
            .output()
        {
            Ok(o) => o,
            Err(_) => return items,
        };

        let lsblk: LsblkOutput = match serde_json::from_slice(&output.stdout) {
            Ok(j) => j,
            Err(_) => return items,
        };

        for dev in lsblk.blockdevices {
            if dev.name.starts_with("loop") || dev.name.starts_with("zram") {
                continue;
            }

            let model = dev.model.clone().unwrap_or_default();
            let children = dev.children.clone().unwrap_or_else(|| vec![dev]);

            for child in children {
                let fstype = child.fstype.unwrap_or_default();
                if fstype.is_empty() || fstype == "swap" {
                    continue;
                }

                let mountpoints: Vec<String> = child
                    .mountpoints
                    .unwrap_or_default()
                    .into_iter()
                    .flatten()
                    .filter(|m| !m.is_empty())
                    .collect();

                // Skip /boot and /boot/efi system partitions for a clean UX
                if mountpoints.iter().any(|m| m == "/boot" || m == "/boot/efi") {
                    continue;
                }

                let is_root_or_home = mountpoints.iter().any(|m| m == "/" || m == "/home");
                let size = child.size.unwrap_or_default();
                let label = child.label.unwrap_or_default();
                let dev_path = child.path.unwrap_or_else(|| format!("/dev/{}", child.name));

                let is_mounted = !mountpoints.is_empty();

                let (display_name, can_unmount, target_path) = if is_mounted {
                    let first_mp = mountpoints[0].clone();
                    let name = if !label.is_empty() {
                        label
                    } else if is_root_or_home {
                        if !model.is_empty() {
                            format!("Disco Sistema ({})", model)
                        } else {
                            "Disco Sistema".to_string()
                        }
                    } else if !model.is_empty() {
                        format!("{} ({})", model, size)
                    } else {
                        format!("Volumen {} ({})", child.name, size)
                    };

                    (name, !is_root_or_home, Some(PathBuf::from(first_mp)))
                } else {
                    let name = if !label.is_empty() {
                        format!("{} ({})", label, size)
                    } else if !model.is_empty() {
                        format!("{} ({})", model, size)
                    } else {
                        format!("Disco {} ({})", child.name, size)
                    };

                    (name, false, None)
                };

                let kind = if is_mounted {
                    DriveKind::MountedPartition
                } else {
                    DriveKind::UnmountedPartition
                };

                items.push(DriveItem {
                    id: dev_path.clone(),
                    name: display_name,
                    kind,
                    path: target_path,
                    device_path: Some(dev_path),
                    activation_uri: None,
                    size_desc: size,
                    fs_type: fstype,
                    is_mounted,
                    can_mount: !is_mounted,
                    can_unmount,
                });
            }
        }

        items
    }

    /// Mounts a partition or cloud drive, returning the mounted PathBuf on success
    #[cfg(target_os = "linux")]
    pub fn mount(item: &DriveItem) -> Result<PathBuf, String> {
        if let Some(uri) = &item.activation_uri {
            let output = Command::new("gio")
                .args(["mount", uri])
                .output()
                .map_err(|e| format!("Error al ejecutar gio mount: {}", e))?;

            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                if !err.is_empty() {
                    return Err(format!("Fallo al montar {}: {}", item.name, err.trim()));
                }
            }

            std::thread::sleep(Duration::from_millis(300));
            if let Some(p) = Self::find_gvfs_onedrive_path() {
                return Ok(p);
            }
            if let Some(p) = Self::find_gvfs_gdrive_path() {
                return Ok(p);
            }
            return Err("Montado, pero no se encontró la ruta en GVFS".to_string());
        }

        if let Some(dev) = &item.device_path {
            let output = Command::new("udisksctl")
                .args(["mount", "-b", dev])
                .output()
                .map_err(|e| format!("Error al ejecutar udisksctl: {}", e))?;

            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);

            if !output.status.success() {
                return Err(format!("Error al montar {}: {}", item.name, stderr.trim()));
            }

            if let Some(idx) = stdout.find(" at ") {
                let mp = stdout[idx + 4..].trim().trim_end_matches('.');
                return Ok(PathBuf::from(mp));
            }

            return Err("Montado correctamente, ruta desconocida".to_string());
        }

        Err("No hay dispositivo ni URI para montar".to_string())
    }

    /// Unmounts a partition or cloud drive
    #[cfg(target_os = "linux")]
    pub fn unmount(item: &DriveItem) -> Result<(), String> {
        if let Some(uri) = &item.activation_uri {
            let _ = Command::new("gio").args(["mount", "-u", uri]).output();
            return Ok(());
        }

        if let Some(dev) = &item.device_path {
            let output = Command::new("udisksctl")
                .args(["unmount", "-b", dev])
                .output()
                .map_err(|e| format!("Error al desmontar: {}", e))?;

            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!("Error: {}", err.trim()));
            }
            return Ok(());
        }

        if let Some(path) = &item.path {
            let output = Command::new("gio")
                .args(["mount", "-u", &path.to_string_lossy()])
                .output()
                .map_err(|e| format!("Error al desmontar: {}", e))?;

            if !output.status.success() {
                let err = String::from_utf8_lossy(&output.stderr);
                return Err(format!("Error: {}", err.trim()));
            }
            return Ok(());
        }

        Err("No se puede desmontar".to_string())
    }

    #[cfg(target_os = "windows")]
    fn detect_cloud() -> Vec<DriveItem> {
        let mut items = Vec::new();
        let mut seen = std::collections::HashSet::new();

        // Check OneDrive environment variables first (standard on Windows 10/11)
        for (env_var, label) in [
            ("OneDrive", "OneDrive"),
            ("OneDriveCommercial", "OneDrive (Trabajo)"),
            ("OneDriveConsumer", "OneDrive (Personal)"),
        ] {
            if let Ok(val) = std::env::var(env_var) {
                let p = PathBuf::from(val);
                if p.is_dir() && seen.insert(p.clone()) {
                    items.push(DriveItem {
                        id: format!("onedrive_{}", env_var),
                        name: label.to_string(),
                        kind: DriveKind::OneDrive,
                        path: Some(p),
                        device_path: None,
                        activation_uri: None,
                        size_desc: "Sincronizado".to_string(),
                        fs_type: "onedrive".to_string(),
                        is_mounted: true,
                        can_mount: false,
                        can_unmount: false,
                    });
                }
            }
        }

        if let Some(home) = dirs::home_dir() {
            for (folder_name, label, kind) in [
                ("OneDrive", "OneDrive", DriveKind::OneDrive),
                ("Google Drive", "Google Drive", DriveKind::GoogleDrive),
                ("GoogleDrive", "Google Drive", DriveKind::GoogleDrive),
            ] {
                let p = home.join(folder_name);
                if p.is_dir() && seen.insert(p.clone()) {
                    items.push(DriveItem {
                        id: format!("cloud_{}", folder_name.to_lowercase().replace(' ', "_")),
                        name: label.to_string(),
                        kind,
                        path: Some(p),
                        device_path: None,
                        activation_uri: None,
                        size_desc: "Carpeta local".to_string(),
                        fs_type: "cloud".to_string(),
                        is_mounted: true,
                        can_mount: false,
                        can_unmount: false,
                    });
                }
            }
        }

        items
    }

    #[cfg(target_os = "windows")]
    fn detect_disks() -> Vec<DriveItem> {
        let mut items = Vec::new();
        let sys_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string())
            .trim()
            .to_uppercase();

        // Scan C..=Z first, then A..=B so primary drives appear at the top
        let letters = ('C'..='Z').chain('A'..='B');
        for letter in letters {
            let root = PathBuf::from(format!("{}:\\", letter));
            if root.exists() {
                let drive_code = format!("{}:", letter);
                let is_system = drive_code == sys_drive;
                let name = if is_system {
                    format!("Disco Sistema ({})", drive_code)
                } else {
                    format!("Disco local ({})", drive_code)
                };

                items.push(DriveItem {
                    id: format!("win_drive_{}", letter),
                    name,
                    kind: DriveKind::LocalDisk,
                    path: Some(root),
                    device_path: Some(drive_code),
                    activation_uri: None,
                    size_desc: String::new(),
                    fs_type: "NTFS".to_string(),
                    is_mounted: true,
                    can_mount: false,
                    can_unmount: false,
                });
            }
        }

        items
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    fn detect_cloud() -> Vec<DriveItem> {
        let mut items = Vec::new();
        if let Some(home) = dirs::home_dir() {
            for (folder_name, label, kind) in [
                ("OneDrive", "OneDrive", DriveKind::OneDrive),
                ("Google Drive", "Google Drive", DriveKind::GoogleDrive),
                ("GoogleDrive", "Google Drive", DriveKind::GoogleDrive),
            ] {
                let p = home.join(folder_name);
                if p.is_dir() {
                    items.push(DriveItem {
                        id: format!("cloud_{}", folder_name.to_lowercase().replace(' ', "_")),
                        name: label.to_string(),
                        kind,
                        path: Some(p),
                        device_path: None,
                        activation_uri: None,
                        size_desc: "Carpeta local".to_string(),
                        fs_type: "cloud".to_string(),
                        is_mounted: true,
                        can_mount: false,
                        can_unmount: false,
                    });
                }
            }
        }
        items
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    fn detect_disks() -> Vec<DriveItem> {
        let mut items = vec![DriveItem {
            id: "root_disk".to_string(),
            name: "Disco Sistema".to_string(),
            kind: DriveKind::LocalDisk,
            path: Some(PathBuf::from("/")),
            device_path: None,
            activation_uri: None,
            size_desc: String::new(),
            fs_type: String::new(),
            is_mounted: true,
            can_mount: false,
            can_unmount: false,
        }];

        if let Ok(entries) = std::fs::read_dir("/Volumes") {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    items.push(DriveItem {
                        id: format!("vol_{}", name),
                        name,
                        kind: DriveKind::MountedPartition,
                        path: Some(p),
                        device_path: None,
                        activation_uri: None,
                        size_desc: String::new(),
                        fs_type: String::new(),
                        is_mounted: true,
                        can_mount: false,
                        can_unmount: false,
                    });
                }
            }
        }
        items
    }

    #[cfg(not(target_os = "linux"))]
    pub fn mount(item: &DriveItem) -> Result<PathBuf, String> {
        item.path
            .clone()
            .ok_or_else(|| "El montaje manual solo está disponible en Linux".to_string())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn unmount(_item: &DriveItem) -> Result<(), String> {
        Err("El desmontaje manual solo está disponible en Linux".to_string())
    }
}

/// Asynchronous wrapper for non-blocking background detection & mounting
pub struct AsyncDriveManager {
    detect_rx: Receiver<(Vec<DriveItem>, Vec<DriveItem>)>,
    detect_tx: Sender<()>,
    mount_rx: Receiver<Result<(DriveItem, PathBuf), (DriveItem, String)>>,
    mount_tx: Sender<DriveItem>,
    unmount_rx: Receiver<Result<DriveItem, (DriveItem, String)>>,
    unmount_tx: Sender<DriveItem>,
    pub cloud_drives: Vec<DriveItem>,
    pub disk_drives: Vec<DriveItem>,
    last_detect: Instant,
}

impl AsyncDriveManager {
    pub fn new() -> Self {
        let (detect_res_tx, detect_rx) = channel();
        let (detect_tx, detect_req_rx) = channel::<()>();

        let (mount_res_tx, mount_rx) = channel();
        let (mount_tx, mount_req_rx) = channel::<DriveItem>();

        let (unmount_res_tx, unmount_rx) = channel();
        let (unmount_tx, unmount_req_rx) = channel::<DriveItem>();

        // Background worker thread for detection
        let d_res_tx = detect_res_tx.clone();
        thread::spawn(move || {
            loop {
                let res = DriveManager::detect();
                let _ = d_res_tx.send(res);

                // Wait for explicit request or timeout (5 seconds)
                match detect_req_rx.recv_timeout(Duration::from_secs(5)) {
                    Ok(_) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        // Background worker thread for mount/unmount
        let m_res_tx = mount_res_tx.clone();
        let u_res_tx = unmount_res_tx.clone();
        let d_trigger = detect_tx.clone();

        thread::spawn(move || {
            loop {
                // Check mount requests
                if let Ok(item) = mount_req_rx.try_recv() {
                    let item_clone = item.clone();
                    let res = DriveManager::mount(&item);
                    match res {
                        Ok(p) => {
                            let _ = m_res_tx.send(Ok((item_clone, p)));
                            let _ = d_trigger.send(());
                        }
                        Err(e) => {
                            let _ = m_res_tx.send(Err((item_clone, e)));
                        }
                    }
                }

                // Check unmount requests
                if let Ok(item) = unmount_req_rx.try_recv() {
                    let item_clone = item.clone();
                    let res = DriveManager::unmount(&item);
                    match res {
                        Ok(()) => {
                            let _ = u_res_tx.send(Ok(item_clone));
                            let _ = d_trigger.send(());
                        }
                        Err(e) => {
                            let _ = u_res_tx.send(Err((item_clone, e)));
                        }
                    }
                }

                thread::sleep(Duration::from_millis(50));
            }
        });

        Self {
            detect_rx,
            detect_tx,
            mount_rx,
            mount_tx,
            unmount_rx,
            unmount_tx,
            cloud_drives: Vec::new(),
            disk_drives: Vec::new(),
            last_detect: Instant::now(),
        }
    }

    pub fn trigger_detect(&self) {
        let _ = self.detect_tx.send(());
    }

    pub fn request_mount(&self, item: DriveItem) {
        let _ = self.mount_tx.send(item);
    }

    pub fn request_unmount(&self, item: DriveItem) {
        let _ = self.unmount_tx.send(item);
    }

    pub fn update(
        &mut self,
        ctx: &egui::Context,
    ) -> (Option<(DriveItem, PathBuf)>, Option<DriveItem>, Option<String>) {
        let mut mounted = None;
        let mut unmounted = None;
        let mut error = None;

        while let Ok((cloud, disks)) = self.detect_rx.try_recv() {
            self.cloud_drives = cloud;
            self.disk_drives = disks;
            self.last_detect = Instant::now();
            ctx.request_repaint();
        }

        while let Ok(res) = self.mount_rx.try_recv() {
            match res {
                Ok((item, path)) => {
                    mounted = Some((item, path));
                }
                Err((_item, err)) => {
                    error = Some(err);
                }
            }
            ctx.request_repaint();
        }

        while let Ok(res) = self.unmount_rx.try_recv() {
            match res {
                Ok(item) => {
                    unmounted = Some(item);
                }
                Err((_item, err)) => {
                    error = Some(err);
                }
            }
            ctx.request_repaint();
        }

        (mounted, unmounted, error)
    }
}
