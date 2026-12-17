use std::f32::consts::TAU;
use std::time::{Duration, Instant};
use egui::{Align2, Color32, CornerRadius, FontId, Id, LayerId, Order, Painter, Pos2, Rect, RichText, Stroke, Vec2};

const UNLOCK_CLICKS: u8 = 7;
const CLICK_TIMEOUT: Duration = Duration::from_secs(4);

const CAT_QUOTES: &[&str] = &[
    "¡Miau! Te ordené 0 carpetas.",
    "¿Eso era un .zip o un ratón?",
    "Ctrl+Z no devuelve las croquetas.",
    "*ronroneo a 60 FPS*",
    "No borres System32... ah, estás en Linux.",
    "¡Ese punto rojo es MÍO!",
    "Me senté sobre tu teclado: asdfghjkl",
    "¿Hacemos una siesta en /tmp?",
    "chmod +x miau.sh",
    "sudo apt install atun",
    "rm -rf /perros (es broma)",
    "¡Atrapado! Ahora dame un premio.",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ParticleKind {
    Confetti,
    Paw,
    Heart,
    SleepZ,
}

struct Particle {
    pos: Pos2,
    vel: Vec2,
    color: Color32,
    size: f32,
    age: f32,
    max_age: f32,
    kind: ParticleKind,
}

struct FishTreat {
    pos: Pos2,
    age: f32,
}

pub enum LogoClickOutcome {
    None,
    Hint(&'static str),
    Activated,
    Deactivated,
}

pub struct RocoEasterEgg {
    pub active: bool,
    click_count: u8,
    last_click: Option<Instant>,
    wiggle_until: Option<Instant>,
    cat_pos: Pos2,
    cat_vel: Vec2,
    facing_right: bool,
    walk_phase: f32,
    pounce_timer: f32,
    pounce_cooldown: f32,
    idle_seconds: f32,
    sleep_z_timer: f32,
    blink_timer: f32,
    paw_timer: f32,
    last_pointer_pos: Option<Pos2>,
    pub score: u32,
    speech: Option<(String, Instant)>,
    treats: Vec<FishTreat>,
    particles: Vec<Particle>,
    last_frame: Option<Instant>,
    rng_state: u64,
}

impl Default for RocoEasterEgg {
    fn default() -> Self {
        Self {
            active: false,
            click_count: 0,
            last_click: None,
            wiggle_until: None,
            cat_pos: Pos2::new(140.0, 200.0),
            cat_vel: Vec2::ZERO,
            facing_right: true,
            walk_phase: 0.0,
            pounce_timer: 0.0,
            pounce_cooldown: 0.0,
            idle_seconds: 0.0,
            sleep_z_timer: 0.0,
            blink_timer: 2.5,
            paw_timer: 0.0,
            last_pointer_pos: None,
            score: 0,
            speech: None,
            treats: Vec::new(),
            particles: Vec::new(),
            last_frame: None,
            rng_state: 0x524F_434F_4649_4C45, // "ROCOFILE"
        }
    }
}

impl RocoEasterEgg {
    pub fn new() -> Self {
        Self::default()
    }

    fn next_rand(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        ((x >> 11) as f32) / ((1u64 << 53) as f32)
    }

    fn pick_quote(&mut self) -> String {
        let idx = (self.next_rand() * CAT_QUOTES.len() as f32) as usize;
        CAT_QUOTES[idx.min(CAT_QUOTES.len() - 1)].to_string()
    }

    /// Returns a subtle bounce offset (y_offset, scale_bump) when the user clicks the logo.
    pub fn logo_bounce_offset(&self) -> f32 {
        let Some(until) = self.wiggle_until else {
            return 0.0;
        };
        let now = Instant::now();
        if now >= until {
            return 0.0;
        }
        let remaining = (until - now).as_secs_f32() / 0.28;
        -(remaining * std::f32::consts::PI).sin() * 3.5
    }

    pub fn is_animating_logo(&self) -> bool {
        self.wiggle_until.map_or(false, |u| Instant::now() < u)
    }

    /// Registers a click on the Rocofile brand logo in the sidebar.
    pub fn register_logo_click(&mut self, origin: Pos2) -> LogoClickOutcome {
        let now = Instant::now();
        self.wiggle_until = Some(now + Duration::from_millis(280));

        if self.active {
            self.deactivate();
            return LogoClickOutcome::Deactivated;
        }

        if let Some(prev) = self.last_click {
            if now.duration_since(prev) > CLICK_TIMEOUT {
                self.click_count = 0;
            }
        }
        self.last_click = Some(now);
        self.click_count = self.click_count.saturating_add(1);

        match self.click_count {
            3 => LogoClickOutcome::Hint("Rocoto te está mirando..."),
            4 => LogoClickOutcome::Hint("Rocoto ronronea sospechosamente..."),
            5 => LogoClickOutcome::Hint("¡Cuidado! Rocoto está abriendo el cajón..."),
            6 => LogoClickOutcome::Hint("Un clic más y Rocoto se escapa del archivador..."),
            c if c >= UNLOCK_CLICKS => {
                self.activate(origin);
                LogoClickOutcome::Activated
            }
            _ => LogoClickOutcome::None,
        }
    }

    pub fn activate(&mut self, origin: Pos2) {
        self.active = true;
        self.click_count = 0;
        self.cat_pos = origin + Vec2::new(60.0, 24.0);
        self.cat_vel = Vec2::new(140.0, -40.0);
        self.facing_right = true;
        self.pounce_timer = 0.45;
        self.pounce_cooldown = 0.8;
        self.idle_seconds = 0.0;
        self.score = 0;
        self.treats.clear();
        self.particles.clear();
        self.last_frame = Some(Instant::now());
        self.speech = Some((
            "¡Por fin salí del archivador!".to_string(),
            Instant::now() + Duration::from_secs(4),
        ));
        self.spawn_confetti(origin + Vec2::new(30.0, 12.0), 34);
    }

    pub fn deactivate(&mut self) {
        self.active = false;
        self.click_count = 0;
        self.treats.clear();
        self.particles.clear();
        self.speech = None;
        self.last_frame = None;
    }

    pub fn spawn_treat(&mut self, viewport: Rect) {
        let margin_x = 120.0f32.min(viewport.width() * 0.25);
        let margin_y = 110.0f32.min(viewport.height() * 0.25);
        let x = viewport.left() + margin_x + self.next_rand() * (viewport.width() - margin_x * 2.0).max(40.0);
        let y = viewport.top() + margin_y + self.next_rand() * (viewport.height() - margin_y * 2.0).max(40.0);
        self.treats.push(FishTreat {
            pos: Pos2::new(x, y),
            age: 0.0,
        });
        self.idle_seconds = 0.0;
    }

    fn spawn_confetti(&mut self, origin: Pos2, count: usize) {
        const PALETTE: &[Color32] = &[
            Color32::from_rgb(255, 162, 64),
            Color32::from_rgb(100, 185, 255),
            Color32::from_rgb(255, 100, 130),
            Color32::from_rgb(80, 220, 140),
            Color32::from_rgb(255, 220, 80),
            Color32::from_rgb(195, 130, 255),
        ];
        for _ in 0..count {
            let angle = self.next_rand() * TAU;
            let speed = 80.0 + self.next_rand() * 220.0;
            let col_idx = (self.next_rand() * PALETTE.len() as f32) as usize;
            let size = 3.5 + self.next_rand() * 3.5;
            let max_age = 0.9 + self.next_rand() * 0.7;
            self.particles.push(Particle {
                pos: origin,
                vel: Vec2::new(angle.cos() * speed, angle.sin() * speed - 70.0),
                color: PALETTE[col_idx.min(PALETTE.len() - 1)],
                size,
                age: 0.0,
                max_age,
                kind: ParticleKind::Confetti,
            });
        }
    }

    fn spawn_hearts(&mut self, origin: Pos2, count: usize) {
        for _ in 0..count {
            let spread = (self.next_rand() - 0.5) * 65.0;
            let dx = (self.next_rand() - 0.5) * 20.0;
            let vy = -55.0 - self.next_rand() * 40.0;
            let size = 5.5 + self.next_rand() * 2.5;
            let max_age = 1.0 + self.next_rand() * 0.4;
            self.particles.push(Particle {
                pos: origin + Vec2::new(dx, -14.0),
                vel: Vec2::new(spread, vy),
                color: Color32::from_rgb(255, 95, 135),
                size,
                age: 0.0,
                max_age,
                kind: ParticleKind::Heart,
            });
        }
    }

    fn spawn_paw(&mut self, pos: Pos2) {
        self.particles.push(Particle {
            pos,
            vel: Vec2::ZERO,
            color: Color32::from_rgb(255, 175, 95),
            size: 4.0,
            age: 0.0,
            max_age: 1.6,
            kind: ParticleKind::Paw,
        });
    }

    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.active {
            if self.is_animating_logo() {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            return;
        }

        ctx.request_repaint_after(Duration::from_millis(16));

        let now = Instant::now();
        let dt = self
            .last_frame
            .map(|prev| (now - prev).as_secs_f32().clamp(0.001, 0.05))
            .unwrap_or(0.016);
        self.last_frame = Some(now);

        let viewport = ctx.viewport_rect();
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());

        // Track idle time for napping behavior
        if let Some(p) = pointer_pos {
            let moved = self
                .last_pointer_pos
                .map_or(true, |prev| prev.distance(p) > 2.5);
            if moved {
                self.idle_seconds = 0.0;
                self.last_pointer_pos = Some(p);
            } else {
                self.idle_seconds += dt;
            }
        } else {
            self.idle_seconds += dt;
        }

        // Update treats bobbing
        for t in &mut self.treats {
            t.age += dt;
        }

        // Pick target: nearest fish treat first, otherwise pointer (laser dot)
        let target_treat_idx = self
            .treats
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = a.pos.distance_sq(self.cat_pos);
                let db = b.pos.distance_sq(self.cat_pos);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i);

        let target_pos = if let Some(idx) = target_treat_idx {
            self.idle_seconds = 0.0;
            Some(self.treats[idx].pos)
        } else if self.idle_seconds < 3.2 {
            pointer_pos
        } else {
            None
        };

        self.pounce_timer = (self.pounce_timer - dt).max(0.0);
        self.pounce_cooldown = (self.pounce_cooldown - dt).max(0.0);
        self.blink_timer -= dt;
        if self.blink_timer <= -0.14 {
            self.blink_timer = 2.4 + self.next_rand() * 3.0;
        }

        let is_sleeping = target_pos.is_none() && self.idle_seconds >= 3.2 && self.cat_vel.length() < 12.0;

        if let Some(target) = target_pos {
            let to_target = target - self.cat_pos;
            let dist = to_target.length();
            if dist > 4.0 {
                self.facing_right = to_target.x >= 0.0;
            }

            if dist > 26.0 {
                let max_speed: f32 = if target_treat_idx.is_some() { 380.0 } else { 280.0 };
                let desired_vel = (to_target / dist) * max_speed.min(dist * 3.2);
                let steer = (desired_vel - self.cat_vel) * (dt * 7.5).min(1.0);
                self.cat_vel += steer;
                self.cat_pos += self.cat_vel * dt;
                self.walk_phase += dt * (self.cat_vel.length() * 0.055).clamp(4.0, 18.0);

                self.paw_timer += dt;
                if self.paw_timer >= 0.22 {
                    self.paw_timer = 0.0;
                    self.spawn_paw(self.cat_pos + Vec2::new(0.0, 14.0));
                }
            } else {
                // Reached target!
                self.cat_vel *= (1.0 - dt * 10.0).max(0.0);
                if let Some(idx) = target_treat_idx {
                    let treat_pos = self.treats.remove(idx).pos;
                    self.score += 1;
                    self.pounce_timer = 0.45;
                    self.spawn_hearts(treat_pos, 7);
                    self.spawn_confetti(treat_pos, 10);
                    let quote = self.pick_quote();
                    self.speech = Some((quote, now + Duration::from_secs(3)));
                } else if self.pounce_cooldown <= 0.0 {
                    self.score += 1;
                    self.pounce_timer = 0.40;
                    self.pounce_cooldown = 2.2;
                    self.spawn_hearts(self.cat_pos, 4);
                    let quote = self.pick_quote();
                    self.speech = Some((quote, now + Duration::from_secs(3)));
                }
            }
        } else {
            // Decelerate to a cozy rest
            self.cat_vel *= (1.0 - dt * 6.0).max(0.0);
            self.cat_pos += self.cat_vel * dt;
            if is_sleeping {
                self.sleep_z_timer += dt;
                if self.sleep_z_timer >= 0.9 {
                    self.sleep_z_timer = 0.0;
                    self.particles.push(Particle {
                        pos: self.cat_pos + Vec2::new(if self.facing_right { 16.0 } else { -16.0 }, -18.0),
                        vel: Vec2::new(10.0, -24.0),
                        color: Color32::from_rgb(160, 205, 255),
                        size: 11.0,
                        age: 0.0,
                        max_age: 1.8,
                        kind: ParticleKind::SleepZ,
                    });
                }
            }
        }

        // Clamp Roco neatly inside the viewport
        let pad = 28.0;
        self.cat_pos.x = self.cat_pos.x.clamp(viewport.left() + pad, (viewport.right() - pad).max(viewport.left() + pad));
        self.cat_pos.y = self.cat_pos.y.clamp(viewport.top() + 56.0, (viewport.bottom() - 36.0).max(viewport.top() + 56.0));

        // Update particles
        self.particles.retain_mut(|p| {
            p.age += dt;
            if p.kind == ParticleKind::Confetti {
                p.vel.y += 280.0 * dt;
            }
            p.pos += p.vel * dt;
            p.age < p.max_age
        });

        // Expire speech bubble
        if let Some((_, expires)) = &self.speech {
            if now >= *expires {
                self.speech = None;
            }
        }

        // Paint non-interactive overlay (laser dot, treats, particles, Rocoto, speech bubble)
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("roco_easter_egg_layer")));

        // 1. Particles behind Rocoto (paw prints, confetti, hearts, sleep Z)
        for p in &self.particles {
            let t = (1.0 - p.age / p.max_age).clamp(0.0, 1.0);
            let alpha = (t * 230.0) as u8;
            match p.kind {
                ParticleKind::Confetti => {
                    let c = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), alpha);
                    let r = Rect::from_center_size(p.pos, Vec2::new(p.size, p.size * 0.65));
                    painter.rect_filled(r, 1.0, c);
                }
                ParticleKind::Paw => {
                    let c = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), (t * 135.0) as u8);
                    draw_paw_icon(&painter, p.pos, 1.0, c);
                }
                ParticleKind::Heart => {
                    let c = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), alpha);
                    draw_heart_icon(&painter, p.pos, p.size * 0.85, c);
                }
                ParticleKind::SleepZ => {
                    let c = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), alpha);
                    let sz = p.size * (0.8 + (p.age / p.max_age) * 0.5);
                    painter.text(p.pos, Align2::CENTER_CENTER, "z", FontId::proportional(sz), c);
                }
            }
        }

        // 2. Fish treats
        for treat in &self.treats {
            let bob = (treat.age * 5.0).sin() * 3.0;
            draw_fish_treat(&painter, treat.pos + Vec2::new(0.0, bob));
        }

        // 3. Laser pointer dot at mouse cursor (when awake)
        if let Some(p) = pointer_pos {
            if !is_sleeping {
                painter.circle_filled(p, 9.0, Color32::from_rgba_unmultiplied(255, 45, 60, 40));
                painter.circle_filled(p, 4.5, Color32::from_rgba_unmultiplied(255, 60, 75, 150));
                painter.circle_filled(p, 2.2, Color32::from_rgb(255, 230, 230));
            }
        }

        // 4. Roco the Orange Tabby Cat!
        let hop = if self.pounce_timer > 0.0 {
            -(self.pounce_timer / 0.45 * std::f32::consts::PI).sin() * 16.0
        } else if self.cat_vel.length() > 20.0 {
            -(self.walk_phase.sin().abs()) * 4.5
        } else {
            0.0
        };
        let blinking = self.blink_timer <= 0.0;
        let happy_eyes = self.pounce_timer > 0.0;
        let look_dir = target_pos.map(|t| t - self.cat_pos).unwrap_or(Vec2::ZERO);

        draw_roco_cat(
            &painter,
            self.cat_pos,
            hop,
            self.facing_right,
            self.walk_phase,
            self.cat_vel.length() > 20.0,
            is_sleeping,
            blinking,
            happy_eyes,
            look_dir,
        );

        // 5. Speech bubble above Roco
        if let Some((msg, _)) = &self.speech {
            draw_speech_bubble(&painter, self.cat_pos + Vec2::new(0.0, hop - 34.0), msg, viewport);
        }

        // 6. Small interactive control pill centered just above bottom status bar
        let mut spawn_treat_clicked = false;
        let mut close_clicked = false;

        egui::Area::new(Id::unique("roco_easter_egg_controls"))
            .fixed_pos(Pos2::new(viewport.center().x, viewport.bottom() - 34.0))
            .pivot(Align2::CENTER_BOTTOM)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(Color32::from_rgba_unmultiplied(26, 24, 30, 238))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.2, Color32::from_rgb(245, 155, 70)))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // Vector paw badge
                            let (paw_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), egui::Sense::hover());
                            draw_paw_icon(ui.painter(), paw_rect.center() + Vec2::new(0.0, 1.5), 1.05, Color32::from_rgb(255, 175, 85));

                            ui.label(
                                RichText::new(format!("Modo Rocoto  •  {}", self.score))
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::from_rgb(255, 195, 115)),
                            );

                            // Treat button with mini vector fish icon
                            let (treat_rect, treat_resp) = ui.allocate_exact_size(Vec2::new(108.0, 22.0), egui::Sense::click());
                            let t_bg = if treat_resp.hovered() {
                                Color32::from_rgba_unmultiplied(80, 185, 245, 55)
                            } else {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                            };
                            ui.painter().rect_filled(treat_rect, 6.0, t_bg);
                            ui.painter().rect_stroke(
                                treat_rect,
                                6.0,
                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(100, 200, 255, 95)),
                                egui::StrokeKind::Inside,
                            );
                            draw_mini_fish(ui.painter(), Pos2::new(treat_rect.left() + 14.0, treat_rect.center().y));
                            ui.painter().text(
                                Pos2::new(treat_rect.left() + 26.0, treat_rect.center().y),
                                Align2::LEFT_CENTER,
                                "Lanzar premio",
                                FontId::proportional(11.0),
                                Color32::from_gray(235),
                            );
                            if treat_resp.clicked() {
                                spawn_treat_clicked = true;
                            }
                            treat_resp.on_hover_text("Lanza un pez para que Rocoto lo atrape");

                            if ui
                                .button(RichText::new("Guardar (Esc)").size(11.0).color(Color32::from_gray(205)))
                                .on_hover_text("Volver a guardar a Rocoto en el archivador")
                                .clicked()
                            {
                                close_clicked = true;
                            }
                        });
                    });
            });

        if spawn_treat_clicked {
            self.spawn_treat(viewport);
        }
        if close_clicked {
            self.deactivate();
        }
    }
}

pub fn draw_paw_icon(painter: &Painter, center: Pos2, scale: f32, color: Color32) {
    painter.circle_filled(center + Vec2::new(0.0, 1.0 * scale), 3.1 * scale, color);
    painter.circle_filled(center + Vec2::new(-3.4 * scale, -2.6 * scale), 1.45 * scale, color);
    painter.circle_filled(center + Vec2::new(0.0, -4.0 * scale), 1.5 * scale, color);
    painter.circle_filled(center + Vec2::new(3.4 * scale, -2.6 * scale), 1.45 * scale, color);
}

fn draw_heart_icon(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.42;
    painter.circle_filled(center + Vec2::new(-r * 0.72, -r * 0.25), r, color);
    painter.circle_filled(center + Vec2::new(r * 0.72, -r * 0.25), r, color);
    let tri = vec![
        center + Vec2::new(-r * 1.55, 0.0),
        center + Vec2::new(r * 1.55, 0.0),
        center + Vec2::new(0.0, r * 1.9),
    ];
    painter.add(egui::Shape::convex_polygon(tri, color, Stroke::NONE));
}

fn draw_mini_fish(painter: &Painter, center: Pos2) {
    let tail = vec![
        center + Vec2::new(-6.5, -3.2),
        center + Vec2::new(-2.0, 0.0),
        center + Vec2::new(-6.5, 3.2),
    ];
    painter.add(egui::Shape::convex_polygon(
        tail,
        Color32::from_rgb(75, 185, 245),
        Stroke::NONE,
    ));
    let body = Rect::from_center_size(center + Vec2::new(1.5, 0.0), Vec2::new(8.5, 5.5));
    painter.rect_filled(body, 2.7, Color32::from_rgb(100, 205, 255));
    painter.circle_filled(center + Vec2::new(4.0, -0.6), 0.9, Color32::from_rgb(20, 30, 45));
}

fn draw_fish_treat(painter: &Painter, center: Pos2) {
    // Soft glow
    painter.circle_filled(center, 13.0, Color32::from_rgba_unmultiplied(90, 200, 255, 38));
    // Tail triangle
    let tail = vec![
        center + Vec2::new(-10.0, -5.0),
        center + Vec2::new(-10.0, 5.0),
        center + Vec2::new(-4.0, 0.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        tail,
        Color32::from_rgb(75, 185, 245),
        Stroke::NONE,
    ));
    // Body
    let body = Rect::from_center_size(center + Vec2::new(2.0, 0.0), Vec2::new(14.0, 8.5));
    painter.rect_filled(body, 4.2, Color32::from_rgb(100, 205, 255));
    painter.rect_stroke(
        body,
        4.2,
        Stroke::new(1.0, Color32::from_rgb(200, 240, 255)),
        egui::StrokeKind::Inside,
    );
    // Eye
    painter.circle_filled(center + Vec2::new(6.0, -1.0), 1.3, Color32::from_rgb(20, 30, 45));
}

#[allow(clippy::too_many_arguments)]
fn draw_roco_cat(
    painter: &Painter,
    ground_pos: Pos2,
    hop: f32,
    facing_right: bool,
    walk_phase: f32,
    is_moving: bool,
    is_sleeping: bool,
    blinking: bool,
    happy_eyes: bool,
    look_dir: Vec2,
) {
    let dir = if facing_right { 1.0 } else { -1.0 };
    let c = ground_pos + Vec2::new(0.0, hop);

    let orange = Color32::from_rgb(245, 152, 66);
    let orange_dark = Color32::from_rgb(205, 108, 36);
    let cream = Color32::from_rgb(255, 232, 200);
    let pink = Color32::from_rgb(255, 150, 165);
    let outline = Color32::from_rgb(95, 48, 18);

    // Shadow on the ground
    painter.rect_filled(
        Rect::from_center_size(ground_pos + Vec2::new(0.0, 15.0), Vec2::new(34.0, 7.0)),
        3.5,
        Color32::from_black_alpha(65),
    );

    // Wagging tail behind body
    let tail_wag = if is_sleeping {
        0.15
    } else {
        (walk_phase * 0.7).sin() * 5.0
    };
    let tail_base = c + Vec2::new(-dir * 13.0, 4.0);
    let tail_mid = c + Vec2::new(-dir * 21.0, -3.0 + tail_wag * 0.5);
    let tail_tip = c + Vec2::new(-dir * 19.0, -13.0 + tail_wag);
    painter.line_segment([tail_base, tail_mid], Stroke::new(4.8, orange));
    painter.line_segment([tail_mid, tail_tip], Stroke::new(4.2, orange_dark));
    painter.circle_filled(tail_tip, 2.2, cream);

    // Body
    let body_rect = if is_sleeping {
        Rect::from_center_size(c + Vec2::new(0.0, 7.0), Vec2::new(32.0, 16.0))
    } else {
        Rect::from_center_size(c + Vec2::new(0.0, 5.0), Vec2::new(30.0, 18.0))
    };
    painter.rect_filled(body_rect, 9.0, orange);
    painter.rect_stroke(body_rect, 9.0, Stroke::new(1.2, outline), egui::StrokeKind::Inside);

    // Cream belly patch
    let belly_rect = Rect::from_center_size(c + Vec2::new(dir * 2.0, 9.0), Vec2::new(16.0, 7.5));
    painter.rect_filled(belly_rect, 3.8, cream);

    // Tabby stripes on back
    for offset in [-5.0, 0.0, 5.0] {
        painter.line_segment(
            [
                c + Vec2::new(offset - dir * 3.0, body_rect.top() + 1.5),
                c + Vec2::new(offset - dir * 3.0, body_rect.top() + 6.0),
            ],
            Stroke::new(2.0, orange_dark),
        );
    }

    // Animated little paws
    if !is_sleeping {
        let step_a = if is_moving { walk_phase.sin() * 4.5 } else { 0.0 };
        let step_b = -step_a;
        let paws = [
            c + Vec2::new(-8.0 + step_a, 13.5),
            c + Vec2::new(-2.0 + step_b, 14.0),
            c + Vec2::new(5.0 + step_b, 13.5),
            c + Vec2::new(10.0 + step_a, 14.0),
        ];
        for paw in paws {
            painter.circle_filled(paw, 3.2, cream);
            painter.circle_stroke(paw, 3.2, Stroke::new(0.9, outline));
        }
    }

    // Head
    let head_center = if is_sleeping {
        c + Vec2::new(dir * 10.0, 4.0)
    } else {
        c + Vec2::new(dir * 11.0, -5.0)
    };

    // Ears (left & right triangles)
    for ear_side in [-1.0f32, 1.0f32] {
        let e_base1 = head_center + Vec2::new(ear_side * 3.5, -8.5);
        let e_base2 = head_center + Vec2::new(ear_side * 10.5, -5.0);
        let e_tip = head_center + Vec2::new(ear_side * 9.5, -16.5);
        painter.add(egui::Shape::convex_polygon(
            vec![e_base1, e_tip, e_base2],
            orange,
            Stroke::new(1.1, outline),
        ));
        let inner_tip = head_center + Vec2::new(ear_side * 8.6, -13.5);
        let inner_b1 = head_center + Vec2::new(ear_side * 5.2, -8.5);
        let inner_b2 = head_center + Vec2::new(ear_side * 9.0, -6.5);
        painter.add(egui::Shape::convex_polygon(
            vec![inner_b1, inner_tip, inner_b2],
            pink,
            Stroke::NONE,
        ));
    }

    // Main round face
    painter.circle_filled(head_center, 11.5, orange);
    painter.circle_stroke(head_center, 11.5, Stroke::new(1.2, outline));

    // Forehead tabby stripes
    for dx in [-2.8, 0.0, 2.8] {
        painter.line_segment(
            [
                head_center + Vec2::new(dx, -10.2),
                head_center + Vec2::new(dx, -6.8),
            ],
            Stroke::new(1.4, orange_dark),
        );
    }

    // Cream muzzle cheeks
    painter.circle_filled(head_center + Vec2::new(dir * 2.0 - 2.6, 3.6), 3.6, cream);
    painter.circle_filled(head_center + Vec2::new(dir * 2.0 + 2.6, 3.6), 3.6, cream);

    // Eyes
    let eye_l = head_center + Vec2::new(dir * 2.0 - 4.0, -1.5);
    let eye_r = head_center + Vec2::new(dir * 2.0 + 4.0, -1.5);
    let eye_stroke = Stroke::new(1.5, Color32::from_rgb(35, 22, 15));

    if is_sleeping || blinking {
        // Closed cozy eyes
        for eye in [eye_l, eye_r] {
            painter.line_segment([eye + Vec2::new(-2.4, 0.0), eye + Vec2::new(0.0, 1.5)], eye_stroke);
            painter.line_segment([eye + Vec2::new(0.0, 1.5), eye + Vec2::new(2.4, 0.0)], eye_stroke);
        }
    } else if happy_eyes {
        // Happy ^ ^ eyes
        for eye in [eye_l, eye_r] {
            painter.line_segment([eye + Vec2::new(-2.4, 1.0), eye + Vec2::new(0.0, -1.6)], eye_stroke);
            painter.line_segment([eye + Vec2::new(0.0, -1.6), eye + Vec2::new(2.4, 1.0)], eye_stroke);
        }
    } else {
        let pupil_offset = if look_dir.length() > 1.0 {
            look_dir.normalized() * 1.1
        } else {
            Vec2::ZERO
        };
        for eye in [eye_l, eye_r] {
            painter.circle_filled(eye, 2.8, Color32::from_rgb(55, 38, 22));
            painter.circle_filled(eye + pupil_offset, 1.8, Color32::from_rgb(20, 15, 12));
            painter.circle_filled(eye + Vec2::new(-0.8, -0.9), 0.85, Color32::WHITE);
        }
    }

    // Tiny pink nose
    let nose = head_center + Vec2::new(dir * 2.0, 2.0);
    painter.circle_filled(nose, 1.7, pink);

    // Whiskers
    let w_col = Stroke::new(0.9, Color32::from_rgba_unmultiplied(255, 240, 220, 180));
    painter.line_segment([head_center + Vec2::new(-7.5, 2.5), head_center + Vec2::new(-14.5, 1.5)], w_col);
    painter.line_segment([head_center + Vec2::new(-7.5, 4.2), head_center + Vec2::new(-14.0, 5.2)], w_col);
    painter.line_segment([head_center + Vec2::new(7.5, 2.5), head_center + Vec2::new(14.5, 1.5)], w_col);
    painter.line_segment([head_center + Vec2::new(7.5, 4.2), head_center + Vec2::new(14.0, 5.2)], w_col);
}

fn draw_speech_bubble(painter: &Painter, anchor: Pos2, text: &str, viewport: Rect) {
    let galley = painter.layout_no_wrap(
        text.to_string(),
        FontId::proportional(11.5),
        Color32::from_gray(240),
    );
    let pad = Vec2::new(10.0, 5.0);
    let size = galley.size() + pad * 2.0;

    let mut cx = anchor.x;
    let half_w = size.x * 0.5;
    cx = cx.clamp(viewport.left() + half_w + 8.0, (viewport.right() - half_w - 8.0).max(viewport.left() + half_w + 8.0));
    let cy = (anchor.y - size.y * 0.5).max(viewport.top() + size.y * 0.5 + 8.0);

    let rect = Rect::from_center_size(Pos2::new(cx, cy), size);
    painter.rect_filled(rect, 8.0, Color32::from_rgba_unmultiplied(26, 24, 32, 238));
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.1, Color32::from_rgb(245, 155, 70)),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.left_top() + pad, galley, Color32::from_gray(240));
}
