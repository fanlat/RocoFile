use std::path::{Path, PathBuf};

/// Percent-encodes a filesystem path as a `file://` URI (RFC 2483 / RFC 8089).
pub fn path_to_file_uri(path: &Path) -> String {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };

    #[cfg(unix)]
    let raw_bytes: Vec<u8> = {
        use std::os::unix::ffi::OsStrExt;
        abs.as_os_str().as_bytes().to_vec()
    };
    #[cfg(not(unix))]
    let raw_bytes: Vec<u8> = {
        let normalized = crate::fs::platform::normalize_path_str_for_file_uri(&abs.to_string_lossy());
        normalized.into_bytes()
    };

    let mut out = String::with_capacity(raw_bytes.len() + 16);
    out.push_str("file://");
    for (idx, byte) in raw_bytes.iter().copied().enumerate() {
        let is_win_drive_colon = byte == b':'
            && idx == 2
            && raw_bytes.first() == Some(&b'/')
            && raw_bytes.get(1).map_or(false, u8::is_ascii_alphabetic);
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~')
            || is_win_drive_colon;
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

/// Formats a list of paths for the `text/uri-list` MIME type (CRLF separated).
pub fn format_uri_list(paths: &[PathBuf]) -> String {
    let mut out = String::new();
    for p in paths {
        out.push_str(&path_to_file_uri(p));
        out.push_str("\r\n");
    }
    out
}

/// Formats a list of paths for the `x-special/gnome-copied-files` MIME type
/// with either `"copy"` or `"cut"` as the operation header.
pub fn format_gnome_clipboard_files(paths: &[PathBuf], is_cut: bool) -> String {
    let mut out = String::from(if is_cut { "cut" } else { "copy" });
    for p in paths {
        out.push('\n');
        out.push_str(&path_to_file_uri(p));
    }
    out
}

/// Formats a list of paths for the `x-special/gnome-copied-files` MIME type (`copy` mode).
pub fn format_gnome_copied_files(paths: &[PathBuf]) -> String {
    format_gnome_clipboard_files(paths, false)
}

/// Returns the image MIME type if the path is a single common image file.
pub fn image_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

/// Renders an 88×88 premultiplied ARGB8888 (little-endian BGRA) drag preview icon
/// for Wayland `wl_data_device.start_drag` so the dragged thumbnail/folder/file
/// glides visibly alongside the cursor across all desktop windows.
pub fn build_drag_icon_argb8888(
    thumb: Option<&egui::ColorImage>,
    path: &Path,
    is_dir: bool,
) -> (u32, u32, Vec<u8>) {
    const SIZE: usize = 88;
    const RADIUS: f32 = 12.0;

    // RGBA straight-alpha working canvas
    let mut canvas = vec![[0u8; 4]; SIZE * SIZE];

    let blend_pixel = |canvas: &mut [[u8; 4]], x: usize, y: usize, src: [u8; 4]| {
        if x >= SIZE || y >= SIZE || src[3] == 0 {
            return;
        }
        let dst = canvas[y * SIZE + x];
        let sa = src[3] as f32 / 255.0;
        let da = dst[3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a <= 0.0001 {
            canvas[y * SIZE + x] = [0, 0, 0, 0];
            return;
        }
        let r = (src[0] as f32 * sa + dst[0] as f32 * da * (1.0 - sa)) / out_a;
        let g = (src[1] as f32 * sa + dst[1] as f32 * da * (1.0 - sa)) / out_a;
        let b = (src[2] as f32 * sa + dst[2] as f32 * da * (1.0 - sa)) / out_a;
        canvas[y * SIZE + x] = [
            r.clamp(0.0, 255.0) as u8,
            g.clamp(0.0, 255.0) as u8,
            b.clamp(0.0, 255.0) as u8,
            (out_a * 255.0).clamp(0.0, 255.0) as u8,
        ];
    };

    // Signed distance to a rounded rectangle centered in [pad..SIZE-pad]
    let rounded_rect_sdf = |px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> f32 {
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hx = (x1 - x0) * 0.5 - r;
        let hy = (y1 - y0) * 0.5 - r;
        let dx = (px - cx).abs() - hx;
        let dy = (py - cy).abs() - hy;
        let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
        let inside = dx.max(dy).min(0.0);
        outside + inside - r
    };

    // 1. Draw rounded dark translucent card + crisp sky-blue border
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = rounded_rect_sdf(
                x as f32 + 0.5,
                y as f32 + 0.5,
                2.0,
                2.0,
                SIZE as f32 - 2.0,
                SIZE as f32 - 2.0,
                RADIUS,
            );
            if d <= 0.5 {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                // Card background
                blend_pixel(&mut canvas, x, y, [22, 25, 34, (228.0 * cov) as u8]);
                // 1.8px accent border near the outer edge
                if d >= -1.8 {
                    let border_cov = cov * (1.0 - ((-1.8 - d).clamp(0.0, 1.0)));
                    blend_pixel(&mut canvas, x, y, [100, 180, 255, (215.0 * border_cov) as u8]);
                }
            }
        }
    }

    // 2. If we have a thumbnail (or can quickly decode an image), draw it centered inside the card
    let decoded_fallback: Option<egui::ColorImage> = if thumb.is_none() && !is_dir && image_mime_for_path(path).is_some() {
        image::open(path).ok().map(|img| {
            let small = img.thumbnail(96, 96).to_rgba8();
            let (w, h) = small.dimensions();
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], small.as_raw())
        })
    } else {
        None
    };

    let effective_thumb = thumb.or(decoded_fallback.as_ref());

    if let Some(img) = effective_thumb {
        let src_w = img.width().max(1);
        let src_h = img.height().max(1);
        let max_inner = 72.0f32;
        let aspect = src_w as f32 / src_h as f32;
        let (dst_w, dst_h) = if aspect >= 1.0 {
            (max_inner, (max_inner / aspect).max(1.0))
        } else {
            ((max_inner * aspect).max(1.0), max_inner)
        };
        let x0 = (SIZE as f32 - dst_w) * 0.5;
        let y0 = (SIZE as f32 - dst_h) * 0.5;
        let x1 = x0 + dst_w;
        let y1 = y0 + dst_h;
        let img_radius = 6.0f32.min(dst_w * 0.25).min(dst_h * 0.25);

        for y in (y0.floor() as usize)..((y1.ceil() as usize).min(SIZE)) {
            for x in (x0.floor() as usize)..((x1.ceil() as usize).min(SIZE)) {
                let d = rounded_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, x0, y0, x1, y1, img_radius);
                if d <= 0.5 {
                    let cov = (0.5 - d).clamp(0.0, 1.0);
                    let u = ((x as f32 + 0.5 - x0) / dst_w).clamp(0.0, 0.9999) * (src_w - 1) as f32;
                    let v = ((y as f32 + 0.5 - y0) / dst_h).clamp(0.0, 0.9999) * (src_h - 1) as f32;
                    let sx0 = u.floor() as usize;
                    let sy0 = v.floor() as usize;
                    let sx1 = (sx0 + 1).min(src_w - 1);
                    let sy1 = (sy0 + 1).min(src_h - 1);
                    let fx = u - sx0 as f32;
                    let fy = v - sy0 as f32;

                    let p00 = img.pixels[sy0 * src_w + sx0];
                    let p10 = img.pixels[sy0 * src_w + sx1];
                    let p01 = img.pixels[sy1 * src_w + sx0];
                    let p11 = img.pixels[sy1 * src_w + sx1];

                    let sample = |c00: u8, c10: u8, c01: u8, c11: u8| -> u8 {
                        let top = c00 as f32 * (1.0 - fx) + c10 as f32 * fx;
                        let bot = c01 as f32 * (1.0 - fx) + c11 as f32 * fx;
                        (top * (1.0 - fy) + bot * fy).clamp(0.0, 255.0) as u8
                    };

                    let r = sample(p00.r(), p10.r(), p01.r(), p11.r());
                    let g = sample(p00.g(), p10.g(), p01.g(), p11.g());
                    let b = sample(p00.b(), p10.b(), p01.b(), p11.b());
                    let a = sample(p00.a(), p10.a(), p01.a(), p11.a());
                    let final_a = ((a as f32 * cov * 0.96).clamp(0.0, 255.0)) as u8;
                    blend_pixel(&mut canvas, x, y, [r, g, b, final_a]);
                }
            }
        }
    } else if is_dir {
        // Draw crisp blue folder icon centered in the card
        for y in 0..SIZE {
            for x in 0..SIZE {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                // Folder tab
                let d_tab = rounded_rect_sdf(px, py, 16.0, 20.0, 44.0, 34.0, 4.0);
                if d_tab <= 0.5 {
                    blend_pixel(&mut canvas, x, y, [42, 112, 198, (245.0 * (0.5 - d_tab).clamp(0.0, 1.0)) as u8]);
                }
                // Folder back body
                let d_back = rounded_rect_sdf(px, py, 16.0, 26.0, 72.0, 68.0, 6.0);
                if d_back <= 0.5 {
                    blend_pixel(&mut canvas, x, y, [48, 124, 210, (245.0 * (0.5 - d_back).clamp(0.0, 1.0)) as u8]);
                }
                // Folder front flap
                let d_front = rounded_rect_sdf(px, py, 16.0, 32.0, 72.0, 68.0, 6.0);
                if d_front <= 0.5 {
                    blend_pixel(&mut canvas, x, y, [66, 156, 245, (250.0 * (0.5 - d_front).clamp(0.0, 1.0)) as u8]);
                }
                // Subtle top highlight
                if py >= 33.5 && py <= 35.5 && px >= 20.0 && px <= 68.0 {
                    blend_pixel(&mut canvas, x, y, [255, 255, 255, 75]);
                }
            }
        }
    } else {
        // Draw stylized document icon with category accent badge
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let accent: [u8; 3] = match ext.as_str() {
            "stl" | "obj" | "3mf" | "ply" | "gltf" | "glb" | "step" | "stp" => [0, 180, 216],
            "pdf" => [239, 68, 68],
            "mp4" | "mkv" | "webm" | "avi" | "mov" => [171, 71, 188],
            "mp3" | "flac" | "wav" | "ogg" | "m4a" => [102, 187, 106],
            "zip" | "tar" | "gz" | "7z" | "rar" => [255, 167, 38],
            _ => [110, 165, 235],
        };

        for y in 0..SIZE {
            for x in 0..SIZE {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let d_doc = rounded_rect_sdf(px, py, 22.0, 14.0, 66.0, 74.0, 5.0);
                if d_doc <= 0.5 {
                    let cov = (0.5 - d_doc).clamp(0.0, 1.0);
                    blend_pixel(&mut canvas, x, y, [42, 47, 58, (245.0 * cov) as u8]);
                    // Bottom accent strip
                    if py >= 56.0 {
                        blend_pixel(&mut canvas, x, y, [accent[0], accent[1], accent[2], (240.0 * cov) as u8]);
                    }
                    // Document lines
                    if (py >= 26.0 && py <= 29.0 && px >= 30.0 && px <= 58.0)
                        || (py >= 36.0 && py <= 39.0 && px >= 30.0 && px <= 54.0)
                        || (py >= 46.0 && py <= 49.0 && px >= 30.0 && px <= 48.0)
                    {
                        blend_pixel(&mut canvas, x, y, [220, 230, 245, 175]);
                    }
                }
            }
        }
    }

    // Convert straight RGBA canvas -> Wayland premultiplied ARGB8888 (little-endian bytes: B, G, R, A)
    let mut argb = Vec::with_capacity(SIZE * SIZE * 4);
    for [r, g, b, a] in canvas {
        let af = a as f32 / 255.0;
        let pr = (r as f32 * af).round() as u8;
        let pg = (g as f32 * af).round() as u8;
        let pb = (b as f32 * af).round() as u8;
        let word: u32 = ((a as u32) << 24) | ((pr as u32) << 16) | ((pg as u32) << 8) | (pb as u32);
        argb.extend_from_slice(&word.to_ne_bytes());
    }

    (SIZE as u32, SIZE as u32, argb)
}

#[cfg(target_os = "linux")]
mod linux_wayland {
    use std::io::Write;
    use std::os::fd::AsFd;
    use std::path::{Path, PathBuf};
    use std::sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    };
    use std::time::{Duration, Instant};

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
    use wayland_client::{
        backend::{Backend, ObjectId},
        event_created_child,
        protocol::{
            wl_buffer::{self, WlBuffer},
            wl_compositor::{self, WlCompositor},
            wl_data_device::{self, WlDataDevice},
            wl_data_device_manager::{self, DndAction, WlDataDeviceManager},
            wl_data_offer::WlDataOffer,
            wl_data_source::{self, WlDataSource},
            wl_keyboard::{self, WlKeyboard},
            wl_pointer::{self, ButtonState, WlPointer},
            wl_registry::{self, WlRegistry},
            wl_seat::{self, Capability, WlSeat},
            wl_shm::{self, WlShm},
            wl_shm_pool::{self, WlShmPool},
            wl_surface::{self, WlSurface},
        },
        Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    };

    use super::{
        build_drag_icon_argb8888, format_gnome_clipboard_files, format_uri_list,
        image_mime_for_path,
    };

    const BTN_LEFT: u32 = 0x110;
    static SHM_COUNTER: AtomicU64 = AtomicU64::new(1);

    #[derive(Clone)]
    struct DataSourcePayload {
        paths: Vec<PathBuf>,
        extra_image_mime: Option<&'static str>,
        is_clipboard: bool,
        is_cut: bool,
    }

    struct PendingDragIcon {
        surface: WlSurface,
        buffer: WlBuffer,
        pool: WlShmPool,
        width: i32,
        height: i32,
    }

    struct ActiveDragIcon {
        surface: WlSurface,
        buffer: WlBuffer,
        pool: WlShmPool,
    }

    impl ActiveDragIcon {
        fn destroy(self) {
            self.surface.destroy();
            self.buffer.destroy();
            self.pool.destroy();
        }
    }

    struct WaylandDndState {
        registry: Option<WlRegistry>,
        compositor: Option<WlCompositor>,
        shm: Option<WlShm>,
        seat: Option<WlSeat>,
        pointer: Option<WlPointer>,
        keyboard: Option<WlKeyboard>,
        data_device_manager: Option<WlDataDeviceManager>,
        data_device: Option<WlDataDevice>,
        latest_button_serial: Option<u32>,
        latest_input_serial: Option<u32>,
        left_button_down: bool,
        pointer_inside: bool,
        pointer_pos: Option<(f64, f64)>,
        active_source: Option<WlDataSource>,
        active_icon: Option<ActiveDragIcon>,
        drag_active_flag: Arc<AtomicBool>,
        active_clipboard_source: Option<WlDataSource>,
        clipboard_active_flag: Arc<AtomicBool>,
    }

    impl WaylandDndState {
        fn maybe_create_data_device(&mut self, qh: &QueueHandle<Self>) {
            if self.data_device.is_none() {
                if let (Some(manager), Some(seat)) = (&self.data_device_manager, &self.seat) {
                    self.data_device = Some(manager.get_data_device(seat, qh, ()));
                }
            }
        }

        fn prepare_drag_icon(
            &self,
            qh: &QueueHandle<Self>,
            thumb: Option<&egui::ColorImage>,
            path: &Path,
            is_dir: bool,
        ) -> Option<PendingDragIcon> {
            let compositor = self.compositor.as_ref()?;
            let shm = self.shm.as_ref()?;

            let (w, h, bytes) = build_drag_icon_argb8888(thumb, path, is_dir);
            let byte_len = bytes.len();

            // Create an unlinked temporary SHM backing file in /dev/shm or /tmp
            let id = SHM_COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let base_dir = if Path::new("/dev/shm").is_dir() {
                PathBuf::from("/dev/shm")
            } else {
                std::env::temp_dir()
            };
            let shm_path = base_dir.join(format!("rocofile-dnd-icon-{}-{}.shm", pid, id));
            let mut file = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&shm_path)
                .ok()?;
            let _ = std::fs::remove_file(&shm_path);
            file.write_all(&bytes).ok()?;
            file.flush().ok()?;

            let pool = shm.create_pool(file.as_fd(), byte_len as i32, qh, ());
            let buffer = pool.create_buffer(
                0,
                w as i32,
                h as i32,
                (w * 4) as i32,
                wl_shm::Format::Argb8888,
                qh,
                (),
            );
            let surface = compositor.create_surface(qh, ());
            Some(PendingDragIcon {
                surface,
                buffer,
                pool,
                width: w as i32,
                height: h as i32,
            })
        }
    }

    impl Dispatch<WlRegistry, ()> for WaylandDndState {
        fn event(
            state: &mut Self,
            registry: &WlRegistry,
            event: wl_registry::Event,
            _: &(),
            conn: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                match interface.as_str() {
                    "wl_compositor" if state.compositor.is_none() => {
                        state.compositor = Some(registry.bind::<WlCompositor, _, _>(
                            name,
                            version.min(6),
                            qh,
                            (),
                        ));
                        let _ = conn.flush();
                    }
                    "wl_shm" if state.shm.is_none() => {
                        state.shm = Some(registry.bind::<WlShm, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ));
                        let _ = conn.flush();
                    }
                    "wl_seat" if state.seat.is_none() => {
                        let seat = registry.bind::<WlSeat, _, _>(name, version.min(7), qh, ());
                        state.seat = Some(seat);
                        state.maybe_create_data_device(qh);
                        let _ = conn.flush();
                    }
                    "wl_data_device_manager" if state.data_device_manager.is_none() => {
                        let mgr = registry.bind::<WlDataDeviceManager, _, _>(
                            name,
                            version.min(3),
                            qh,
                            (),
                        );
                        state.data_device_manager = Some(mgr);
                        state.maybe_create_data_device(qh);
                        let _ = conn.flush();
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<WlCompositor, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlCompositor,
            _: wl_compositor::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlSurface, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlSurface,
            _: wl_surface::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlShm, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlShm,
            _: wl_shm::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlShmPool, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlShmPool,
            _: wl_shm_pool::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlBuffer, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlBuffer,
            _: wl_buffer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlSeat, ()> for WaylandDndState {
        fn event(
            state: &mut Self,
            seat: &WlSeat,
            event: wl_seat::Event,
            _: &(),
            conn: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(caps),
            } = event
            {
                if caps.contains(Capability::Pointer) && state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                    let _ = conn.flush();
                }
                if caps.contains(Capability::Keyboard) && state.keyboard.is_none() {
                    state.keyboard = Some(seat.get_keyboard(qh, ()));
                    let _ = conn.flush();
                }
            }
        }
    }

    impl Dispatch<WlPointer, ()> for WaylandDndState {
        fn event(
            state: &mut Self,
            _: &WlPointer,
            event: wl_pointer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_pointer::Event::Enter {
                    surface_x,
                    surface_y,
                    ..
                } => {
                    state.pointer_inside = true;
                    state.pointer_pos = Some((surface_x, surface_y));
                }
                wl_pointer::Event::Leave { .. } => {
                    state.pointer_inside = false;
                }
                wl_pointer::Event::Motion {
                    surface_x,
                    surface_y,
                    ..
                } => {
                    state.pointer_pos = Some((surface_x, surface_y));
                }
                wl_pointer::Event::Button {
                    serial,
                    button,
                    state: WEnum::Value(btn_state),
                    ..
                } => {
                    state.latest_input_serial = Some(serial);
                    if button == BTN_LEFT {
                        match btn_state {
                            ButtonState::Pressed => {
                                state.latest_button_serial = Some(serial);
                                state.left_button_down = true;
                                state.pointer_inside = true;
                            }
                            ButtonState::Released => {
                                state.left_button_down = false;
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    impl Dispatch<WlKeyboard, ()> for WaylandDndState {
        fn event(
            state: &mut Self,
            _: &WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_keyboard::Event::Enter { serial, .. }
                | wl_keyboard::Event::Key { serial, .. }
                | wl_keyboard::Event::Modifiers { serial, .. } => {
                    state.latest_input_serial = Some(serial);
                }
                _ => {}
            }
        }
    }

    impl Dispatch<WlDataDeviceManager, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlDataDeviceManager,
            _: wl_data_device_manager::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlDataOffer, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlDataOffer,
            _: wayland_client::protocol::wl_data_offer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlDataDevice, ()> for WaylandDndState {
        fn event(
            _: &mut Self,
            _: &WlDataDevice,
            event: wl_data_device::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            // Inbound DnD & clipboard are already handled by winit's own wl_data_device.
            // Destroy each offer exactly once upon creation to avoid leaks or double-destroy protocol errors.
            if let wl_data_device::Event::DataOffer { id } = event {
                id.destroy();
            }
        }

        event_created_child!(WaylandDndState, WlDataDevice, [
            wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ()),
        ]);
    }

    impl Dispatch<WlDataSource, Arc<DataSourcePayload>> for WaylandDndState {
        fn event(
            state: &mut Self,
            source: &WlDataSource,
            event: wl_data_source::Event,
            payload: &Arc<DataSourcePayload>,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_data_source::Event::Send { mime_type, fd } => {
                    let payload = Arc::clone(payload);
                    std::thread::spawn(move || {
                        let mut file = std::fs::File::from(fd);
                        match mime_type.as_str() {
                            "text/uri-list" => {
                                let data = format_uri_list(&payload.paths);
                                let _ = file.write_all(data.as_bytes());
                            }
                            "x-special/gnome-copied-files" => {
                                let data =
                                    format_gnome_clipboard_files(&payload.paths, payload.is_cut);
                                let _ = file.write_all(data.as_bytes());
                            }
                            "application/x-kde-cutselection" => {
                                let flag = if payload.is_cut { b"1" } else { b"0" };
                                let _ = file.write_all(flag);
                            }
                            "text/plain;charset=utf-8" | "text/plain" | "UTF8_STRING" => {
                                let text = if payload.is_clipboard {
                                    format_uri_list(&payload.paths)
                                } else {
                                    payload
                                        .paths
                                        .iter()
                                        .map(|p| p.to_string_lossy())
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                };
                                let _ = file.write_all(text.as_bytes());
                            }
                            other => {
                                if let Some(img_mime) = payload.extra_image_mime {
                                    if other == img_mime {
                                        if let Some(first) = payload.paths.first() {
                                            if let Ok(bytes) = std::fs::read(first) {
                                                let _ = file.write_all(&bytes);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _ = file.flush();
                    });
                }
                wl_data_source::Event::Cancelled | wl_data_source::Event::DndFinished => {
                    source.destroy();
                    if state.active_source.as_ref().map(|s| s.id()) == Some(source.id()) {
                        state.active_source = None;
                        if let Some(icon) = state.active_icon.take() {
                            icon.destroy();
                        }
                        state.drag_active_flag.store(false, Ordering::SeqCst);
                    }
                    if state.active_clipboard_source.as_ref().map(|s| s.id()) == Some(source.id())
                    {
                        state.active_clipboard_source = None;
                        state.clipboard_active_flag.store(false, Ordering::SeqCst);
                    }
                }
                _ => {}
            }
        }
    }

    struct WaylandDndInner {
        conn: Connection,
        event_queue: EventQueue<WaylandDndState>,
        qh: QueueHandle<WaylandDndState>,
        origin_surface: WlSurface,
        state: WaylandDndState,
    }

    pub struct OsDndManager {
        inner: Option<Arc<Mutex<WaylandDndInner>>>,
        drag_active: Arc<AtomicBool>,
        clipboard_active: Arc<AtomicBool>,
        clipboard_thread_running: Arc<AtomicBool>,
    }

    impl OsDndManager {
        pub fn new(cc: &eframe::CreationContext) -> Self {
            let drag_active = Arc::new(AtomicBool::new(false));
            let clipboard_active = Arc::new(AtomicBool::new(false));
            let clipboard_thread_running = Arc::new(AtomicBool::new(false));
            let inner = Self::init_wayland(
                cc,
                Arc::clone(&drag_active),
                Arc::clone(&clipboard_active),
            );
            Self {
                inner,
                drag_active,
                clipboard_active,
                clipboard_thread_running,
            }
        }

        fn init_wayland(
            cc: &eframe::CreationContext,
            drag_active_flag: Arc<AtomicBool>,
            clipboard_active_flag: Arc<AtomicBool>,
        ) -> Option<Arc<Mutex<WaylandDndInner>>> {
            let display_handle = match cc.display_handle() {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("[os_dnd] display_handle error: {e}");
                    return None;
                }
            };
            let window_handle = match cc.window_handle() {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("[os_dnd] window_handle error: {e}");
                    return None;
                }
            };

            let display_ptr = match display_handle.as_raw() {
                RawDisplayHandle::Wayland(h) => h.display.as_ptr(),
                other => {
                    eprintln!("[os_dnd] non-Wayland display handle: {:?}", other);
                    return None;
                }
            };
            let surface_ptr = match window_handle.as_raw() {
                RawWindowHandle::Wayland(h) => h.surface.as_ptr(),
                other => {
                    eprintln!("[os_dnd] non-Wayland window handle: {:?}", other);
                    return None;
                }
            };

            let backend = unsafe { Backend::from_foreign_display(display_ptr as *mut _) };
            let conn = Connection::from_backend(backend);

            let surface_id = match unsafe {
                ObjectId::from_ptr(WlSurface::interface(), surface_ptr as *mut _)
            } {
                Ok(id) => id,
                Err(e) => {
                    eprintln!("[os_dnd] ObjectId::from_ptr failed: {e}");
                    return None;
                }
            };
            let origin_surface = match WlSurface::from_id(&conn, surface_id) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("[os_dnd] WlSurface::from_id failed: {e}");
                    return None;
                }
            };

            let mut event_queue = conn.new_event_queue::<WaylandDndState>();
            let qh = event_queue.handle();

            let registry = conn.display().get_registry(&qh, ());
            let _ = conn.flush();

            let mut state = WaylandDndState {
                registry: Some(registry),
                compositor: None,
                shm: None,
                seat: None,
                pointer: None,
                keyboard: None,
                data_device_manager: None,
                data_device: None,
                latest_button_serial: None,
                latest_input_serial: None,
                left_button_down: false,
                pointer_inside: true,
                pointer_pos: None,
                active_source: None,
                active_icon: None,
                drag_active_flag,
                active_clipboard_source: None,
                clipboard_active_flag,
            };

            // Roundtrip twice so registry globals (seat, data_device_manager) and
            // seat capabilities (pointer, keyboard) are bound before the first frame.
            let _ = event_queue.roundtrip(&mut state);
            let _ = event_queue.roundtrip(&mut state);

            Some(Arc::new(Mutex::new(WaylandDndInner {
                conn,
                event_queue,
                qh,
                origin_surface,
                state,
            })))
        }

        pub fn poll(&self) {
            let Some(inner) = &self.inner else { return };
            if let Ok(mut guard) = inner.try_lock() {
                let WaylandDndInner {
                    event_queue,
                    state,
                    conn,
                    ..
                } = &mut *guard;
                let _ = event_queue.dispatch_pending(state);
                let _ = conn.flush();
            }
        }

        /// Returns true when the Wayland pointer has left (or reached the outer edge of) the window
        /// while the primary mouse button is still held down with a valid Wayland grab serial.
        pub fn should_handoff_external_drag(&self, viewport_size: egui::Vec2) -> bool {
            let Some(inner) = &self.inner else {
                return false;
            };
            let Ok(guard) = inner.try_lock() else {
                return false;
            };
            let st = &guard.state;
            if !st.left_button_down || st.latest_button_serial.is_none() || st.data_device.is_none() {
                return false;
            }
            if !st.pointer_inside {
                return true;
            }
            if let Some((x, y)) = st.pointer_pos {
                let w = viewport_size.x as f64;
                let h = viewport_size.y as f64;
                if w > 10.0 && h > 10.0 {
                    const EDGE_MARGIN: f64 = 1.5;
                    return x <= EDGE_MARGIN
                        || y <= EDGE_MARGIN
                        || x >= w - EDGE_MARGIN
                        || y >= h - EDGE_MARGIN;
                }
            }
            false
        }

        pub fn is_external_drag_active(&self) -> bool {
            self.drag_active.load(Ordering::SeqCst)
        }

        /// Publishes file URIs to the Wayland clipboard with `text/uri-list`,
        /// `x-special/gnome-copied-files`, `application/x-kde-cutselection`, and plain-text MIME types
        /// so external apps (including XWayland/Flatpak IDEs like PhpStorm) can paste or move files.
        pub fn set_clipboard_files(&self, paths: &[PathBuf], is_cut: bool) -> bool {
            if paths.is_empty() {
                return false;
            }
            let Some(inner_arc) = &self.inner else {
                return false;
            };

            let set_ok = {
                let Ok(mut guard) = inner_arc.lock() else {
                    return false;
                };
                let WaylandDndInner {
                    conn,
                    qh,
                    state,
                    ..
                } = &mut *guard;

                let (Some(manager), Some(data_device), Some(serial)) = (
                    state.data_device_manager.as_ref(),
                    state.data_device.as_ref(),
                    state.latest_input_serial,
                ) else {
                    eprintln!(
                        "[os_dnd] set_clipboard_files skipped: manager={} data_device={} serial={:?}",
                        state.data_device_manager.is_some(),
                        state.data_device.is_some(),
                        state.latest_input_serial
                    );
                    return false;
                };

                if let Some(old) = state.active_clipboard_source.take() {
                    old.destroy();
                }

                let payload = Arc::new(DataSourcePayload {
                    paths: paths.to_vec(),
                    extra_image_mime: None,
                    is_clipboard: true,
                    is_cut,
                });

                let source = manager.create_data_source(qh, payload);
                source.offer("x-special/gnome-copied-files".to_string());
                source.offer("text/uri-list".to_string());
                if is_cut {
                    source.offer("application/x-kde-cutselection".to_string());
                }
                source.offer("text/plain;charset=utf-8".to_string());
                source.offer("text/plain".to_string());
                source.offer("UTF8_STRING".to_string());

                data_device.set_selection(Some(&source), serial);
                state.active_clipboard_source = Some(source);
                state.clipboard_active_flag.store(true, Ordering::SeqCst);
                let _ = conn.flush();
                true
            };

            if set_ok
                && self
                    .clipboard_thread_running
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
            {
                let inner_bg = Arc::clone(inner_arc);
                let active_bg = Arc::clone(&self.clipboard_active);
                let running_bg = Arc::clone(&self.clipboard_thread_running);
                std::thread::spawn(move || {
                    while active_bg.load(Ordering::SeqCst) {
                        if let Ok(mut guard) = inner_bg.try_lock() {
                            let WaylandDndInner {
                                event_queue,
                                state,
                                conn,
                                ..
                            } = &mut *guard;
                            let _ = event_queue.dispatch_pending(state);
                            let _ = conn.flush();
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    running_bg.store(false, Ordering::SeqCst);
                });
            }

            set_ok
        }

        /// Starts a native Wayland outbound drag session with a visual thumbnail/file icon surface.
        pub fn start_external_drag(
            &self,
            paths: Vec<PathBuf>,
            thumb: Option<Arc<egui::ColorImage>>,
            is_dir: bool,
        ) -> bool {
            if paths.is_empty() {
                return false;
            }
            let Some(inner_arc) = &self.inner else {
                return false;
            };

            let started = {
                let Ok(mut guard) = inner_arc.lock() else {
                    return false;
                };
                let WaylandDndInner {
                    conn,
                    qh,
                    origin_surface,
                    state,
                    ..
                } = &mut *guard;

                if state.data_device_manager.is_none()
                    || state.data_device.is_none()
                    || state.latest_button_serial.is_none()
                {
                    eprintln!(
                        "[os_dnd] start_external_drag skipped: manager={} data_device={} button_serial={:?}",
                        state.data_device_manager.is_some(),
                        state.data_device.is_some(),
                        state.latest_button_serial
                    );
                    return false;
                }
                let serial = state.latest_button_serial.unwrap();

                // Clean up any previous unfinished source/icon (always destroy source before icon surface)
                if let Some(old) = state.active_source.take() {
                    old.destroy();
                }
                if let Some(old_icon) = state.active_icon.take() {
                    old_icon.destroy();
                }

                let first_path = paths[0].clone();
                let pending_icon = state.prepare_drag_icon(
                    qh,
                    thumb.as_deref(),
                    &first_path,
                    is_dir,
                );

                let extra_image_mime = if paths.len() == 1 {
                    image_mime_for_path(&paths[0])
                } else {
                    None
                };

                let payload = Arc::new(DataSourcePayload {
                    paths,
                    extra_image_mime,
                    is_clipboard: false,
                    is_cut: false,
                });

                let manager = state.data_device_manager.as_ref().unwrap();
                let data_device = state.data_device.as_ref().unwrap();

                let source = manager.create_data_source(qh, payload);
                source.offer("text/uri-list".to_string());
                source.offer("x-special/gnome-copied-files".to_string());
                if let Some(img_mime) = extra_image_mime {
                    source.offer(img_mime.to_string());
                }
                source.offer("text/plain;charset=utf-8".to_string());
                source.offer("text/plain".to_string());

                if source.version() >= 3 {
                    source.set_actions(DndAction::Copy | DndAction::Move);
                }

                // Assign drag-icon role FIRST via start_drag, then attach(0, 0) + offset() + commit().
                // Note: In wl_surface v5+, passing non-zero x/y to attach() raises a fatal invalid_offset protocol error.
                data_device.start_drag(
                    Some(&source),
                    origin_surface,
                    pending_icon.as_ref().map(|i| &i.surface),
                    serial,
                );

                if let Some(icon) = pending_icon {
                    icon.surface.attach(Some(&icon.buffer), 0, 0);
                    if icon.surface.version() >= 5 {
                        icon.surface.offset(10, 10);
                    }
                    icon.surface.damage(0, 0, icon.width, icon.height);
                    icon.surface.commit();
                    state.active_icon = Some(ActiveDragIcon {
                        surface: icon.surface,
                        buffer: icon.buffer,
                        pool: icon.pool,
                    });
                }

                state.active_source = Some(source);
                state.drag_active_flag.store(true, Ordering::SeqCst);
                let _ = conn.flush();
                true
            };

            if started {
                let inner_bg = Arc::clone(inner_arc);
                let active_bg = Arc::clone(&self.drag_active);
                std::thread::spawn(move || {
                    let deadline = Instant::now() + Duration::from_secs(60);
                    while active_bg.load(Ordering::SeqCst) && Instant::now() < deadline {
                        if let Ok(mut guard) = inner_bg.lock() {
                            let WaylandDndInner {
                                event_queue,
                                state,
                                conn,
                                ..
                            } = &mut *guard;
                            let _ = event_queue.dispatch_pending(state);
                            let _ = conn.flush();
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                });
            }

            started
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod fallback {
    use std::path::PathBuf;
    use std::sync::Arc;

    pub struct OsDndManager;

    impl OsDndManager {
        pub fn new(_cc: &eframe::CreationContext) -> Self {
            Self
        }
        pub fn poll(&self) {}
        pub fn should_handoff_external_drag(&self, _viewport_size: egui::Vec2) -> bool {
            false
        }
        pub fn is_external_drag_active(&self) -> bool {
            false
        }
        pub fn set_clipboard_files(&self, _paths: &[PathBuf], _is_cut: bool) -> bool {
            false
        }
        pub fn start_external_drag(
            &self,
            _paths: Vec<PathBuf>,
            _thumb: Option<Arc<egui::ColorImage>>,
            _is_dir: bool,
        ) -> bool {
            false
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux_wayland::OsDndManager;
#[cfg(not(target_os = "linux"))]
pub use fallback::OsDndManager;
