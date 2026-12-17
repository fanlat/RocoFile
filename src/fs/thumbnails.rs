use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

use crate::fs::entry::{FileCategory, FileItem};

enum ThumbnailResult {
    Success(PathBuf, ColorImage),
    NotFound(PathBuf),
}

pub struct ThumbnailManager {
    textures: HashMap<PathBuf, Option<TextureHandle>>,
    images: HashMap<PathBuf, Arc<ColorImage>>,
    requested: HashSet<PathBuf>,
    request_tx: Sender<PathBuf>,
    result_rx: Receiver<ThumbnailResult>,
}

impl ThumbnailManager {
    pub fn new() -> Self {
        let (request_tx, request_rx) = channel::<PathBuf>();
        let (result_tx, result_rx) = channel::<ThumbnailResult>();

        // Background worker pool for thumbnail generation
        let request_rx = Arc::new(Mutex::new(request_rx));

        for _ in 0..3 {
            let req_rx = Arc::clone(&request_rx);
            let res_tx = result_tx.clone();

            thread::spawn(move || {
                loop {
                    let path = {
                        let rx = req_rx.lock().unwrap();
                        match rx.recv() {
                            Ok(p) => p,
                            Err(_) => break, // Channel closed
                        }
                    };

                    let result = generate_thumbnail(&path);
                    match result {
                        Some(img) => {
                            let _ = res_tx.send(ThumbnailResult::Success(path, img));
                        }
                        None => {
                            let _ = res_tx.send(ThumbnailResult::NotFound(path));
                        }
                    }
                }
            });
        }

        Self {
            textures: HashMap::new(),
            images: HashMap::new(),
            requested: HashSet::new(),
            request_tx,
            result_rx,
        }
    }

    pub fn update(&mut self, ctx: &Context) {
        let mut new_loaded = false;
        while let Ok(result) = self.result_rx.try_recv() {
            match result {
                ThumbnailResult::Success(path, color_img) => {
                    let img_arc = Arc::new(color_img);
                    let tex = ctx.load_texture(
                        format!("thumb_{}", path.to_string_lossy()),
                        (*img_arc).clone(),
                        TextureOptions::LINEAR,
                    );
                    self.images.insert(path.clone(), img_arc);
                    self.textures.insert(path, Some(tex));
                    new_loaded = true;
                }
                ThumbnailResult::NotFound(path) => {
                    self.textures.insert(path, None);
                }
            }
        }

        if new_loaded {
            ctx.request_repaint();
        }
    }

    pub fn get_image(&self, path: &Path) -> Option<Arc<ColorImage>> {
        self.images.get(path).cloned()
    }

    pub fn get_or_request(&mut self, item: &FileItem) -> Option<&TextureHandle> {
        // Never read cloud-only placeholders: opening them would trigger an automatic download.
        if item.cloud_status == crate::fs::cloud::CloudStatus::CloudOnly {
            return None;
        }

        // Only generate thumbnails for Images, Videos, 3D models and PDFs
        match item.category {
            FileCategory::Image | FileCategory::Video | FileCategory::Model3D | FileCategory::Pdf => {}
            _ => return None,
        }

        if let Some(tex_opt) = self.textures.get(&item.path) {
            return tex_opt.as_ref();
        }

        if !self.requested.contains(&item.path) {
            self.requested.insert(item.path.clone());
            let _ = self.request_tx.send(item.path.clone());
        }

        None
    }
}

fn generate_thumbnail(path: &Path) -> Option<ColorImage> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "ico" => {
            generate_image_thumbnail(path)
        }
        "pdf" => {
            generate_pdf_thumbnail(path)
        }
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "m4v" => {
            generate_video_thumbnail(path)
        }
        _ => None,
    }
}

fn generate_pdf_thumbnail(path: &Path) -> Option<ColorImage> {
    use std::process::{Command, Stdio};

    let mut cmd = Command::new("pdftoppm");
    cmd.args([
        "-png",
        "-r", "72",
        "-f", "1",
        "-l", "1",
        &path.to_string_lossy(),
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    crate::fs::platform::hide_console_window(&mut cmd);
    let output = cmd.output().ok()?;

    if output.stdout.is_empty() {
        return None;
    }

    let img = image::load_from_memory(&output.stdout).ok()?;
    let thumb = img.thumbnail(128, 128);
    let rgba = thumb.to_rgba8();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let pixels = rgba.into_raw();

    Some(ColorImage::from_rgba_unmultiplied([width, height], &pixels))
}

fn generate_image_thumbnail(path: &Path) -> Option<ColorImage> {
    let img = image::open(path).ok()?;
    let thumb = img.thumbnail(128, 128);
    let rgba = thumb.to_rgba8();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let pixels = rgba.into_raw();

    Some(ColorImage::from_rgba_unmultiplied([width, height], &pixels))
}

fn generate_video_thumbnail(path: &Path) -> Option<ColorImage> {
    use std::process::{Command, Stdio};

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-ss", "00:00:01",
        "-i", &path.to_string_lossy(),
        "-vf", "scale=128:128:force_original_aspect_ratio=decrease",
        "-vframes", "1",
        "-f", "image2pipe",
        "-vcodec", "png",
        "-",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    crate::fs::platform::hide_console_window(&mut cmd);
    let output = cmd.output().ok()?;

    if output.stdout.is_empty() {
        return None;
    }

    let img = image::load_from_memory(&output.stdout).ok()?;
    let rgba = img.to_rgba8();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let pixels = rgba.into_raw();

    Some(ColorImage::from_rgba_unmultiplied([width, height], &pixels))
}
