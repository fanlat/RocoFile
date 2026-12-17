use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

pub struct DirWatcher {
    _watcher: Option<RecommendedWatcher>,
    rx: Receiver<notify::Result<Event>>,
    current_watched: Option<PathBuf>,
    last_event: Option<Instant>,
}

impl DirWatcher {
    pub fn new() -> Self {
        let (_tx, rx) = channel();
        Self {
            _watcher: None,
            rx,
            current_watched: None,
            last_event: None,
        }
    }

    pub fn watch(&mut self, path: &Path) {
        if self.current_watched.as_deref() == Some(path) {
            return;
        }

        // GVfs FUSE mounts (Google Drive, OneDrive, SMB, etc.) do not support inotify
        // and watching them can block or stall the GVfs daemon.
        if path.to_string_lossy().contains("/gvfs/") {
            let (_tx, rx) = channel();
            self.rx = rx;
            self._watcher = None;
            self.current_watched = Some(path.to_path_buf());
            return;
        }

        let (tx, rx) = channel();
        self.rx = rx;
        self.current_watched = Some(path.to_path_buf());

        let event_handler = move |res: notify::Result<Event>| {
            let _ = tx.send(res);
        };

        if let Ok(mut watcher) = RecommendedWatcher::new(event_handler, Config::default()) {
            let _ = watcher.watch(path, RecursiveMode::NonRecursive);
            self._watcher = Some(watcher);
        } else {
            self._watcher = None;
        }
    }

    /// Checks if there were file system changes. Debounces slightly (e.g. 100ms)
    /// to avoid spamming UI redraws during bulk operations.
    pub fn poll_changes(&mut self) -> bool {
        let mut has_event = false;
        while let Ok(res) = self.rx.try_recv() {
            if let Ok(event) = res {
                // Ignore pure access events
                if !matches!(event.kind, notify::EventKind::Access(_)) {
                    has_event = true;
                }
            }
        }

        if has_event {
            let now = Instant::now();
            if let Some(last) = self.last_event {
                if now.duration_since(last) < Duration::from_millis(150) {
                    return false;
                }
            }
            self.last_event = Some(now);
            return true;
        }

        false
    }
}
