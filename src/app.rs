use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui::Rgba;
use gpui::{
    Context, CursorStyle, FocusHandle, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Render, Styled, Subscription, Window, canvas, div,
    prelude::*,
};

use crate::audio::{Audio, Sound};
use crate::game::{
    BIRD_START_Y, BIRD_X, GROUND_Y, GameEvent, PIPE_WIDTH, Run, RunState, VIEW_H, VIEW_W,
};
use crate::scene;
use crate::storage::{self, SaveData};
use crate::ui::{self, Button, GAME_OVER_READY, Mode, scene_transform};

#[derive(Clone, Copy, Debug, Default)]
pub struct LaunchOptions {
    pub muted: bool,
    pub reset_best: bool,
    pub autopilot: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleKind {
    Dust,
    Feather,
    Spark,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub gravity: f32,
    pub drag: f32,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub rotation: f32,
    pub spin: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug)]
pub struct Confetti {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub gravity: f32,
    pub drag: f32,
    pub rotation: f32,
    pub spin: f32,
    pub width: f32,
    pub height: f32,
    pub age: f32,
    pub phase: f32,
    pub color: Rgba,
}

#[derive(Clone)]
pub struct Scene {
    pub mode: Mode,
    pub ready: bool,
    pub state_time: f32,
    pub play_time: f32,
    pub clock: f32,
    pub run: Run,
    pub best: u32,
    pub new_best: bool,
    pub muted: bool,
    pub sound_ready: bool,
    pub autopilot: bool,
    pub hover: Option<Button>,
    pub pressed: Option<Button>,
    pub particles: Vec<Particle>,
    pub confetti: Vec<Confetti>,
    pub score_pulse: f32,
    pub flash: f32,
    pub shake: f32,
    pub wing_time: f32,
}

pub struct FlappyApp {
    focus_handle: FocusHandle,
    mode: Mode,
    ready: bool,
    state_time: f32,
    play_time: f32,
    clock: f32,
    run: Run,
    best: u32,
    run_start_best: u32,
    new_best: bool,
    muted: bool,
    sound_ready: bool,
    autopilot: bool,
    hover: Option<Button>,
    pressed: Option<Button>,
    mouse_pos: (f32, f32),
    particles: Vec<Particle>,
    confetti: Vec<Confetti>,
    score_pulse: f32,
    flash: f32,
    shake: f32,
    wing_time: f32,
    last_frame: Instant,
    seed_state: u32,
    fx_state: u32,
    audio: Audio,
    _activation: Subscription,
}

impl FlappyApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>, options: LaunchOptions) -> Self {
        let stored = storage::load();
        let best = if options.reset_best { 0 } else { stored.best };
        let muted = options.muted || stored.muted;
        if options.reset_best {
            storage::save(SaveData { best: 0, muted });
        }
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let audio = Audio::new();
        let sound_ready = audio.available();
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.mode == Mode::Playing {
                this.mode = Mode::Paused;
                this.state_time = 0.0;
                this.hover = None;
                this.pressed = None;
                this.audio.play(Sound::Pause);
                cx.notify();
            }
        });
        let mut seed_state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64 as u32)
            .unwrap_or(0x51f1_5eed)
            ^ 0xa53c_9e1f;
        if seed_state == 0 {
            seed_state = 0x9e37_79b9;
        }
        let first_seed = xorshift(&mut seed_state);
        let mut fx_state = first_seed ^ 0x85eb_ca6b;
        if fx_state == 0 {
            fx_state = 0xc2b2_ae35;
        }
        Self {
            focus_handle,
            mode: Mode::Menu,
            ready: false,
            state_time: 0.0,
            play_time: 0.0,
            clock: 0.0,
            run: Run::new(first_seed),
            best,
            run_start_best: best,
            new_best: false,
            muted,
            sound_ready,
            autopilot: options.autopilot,
            hover: None,
            pressed: None,
            mouse_pos: (-1000.0, -1000.0),
            particles: Vec::new(),
            confetti: Vec::new(),
            score_pulse: 0.0,
            flash: 0.0,
            shake: 0.0,
            wing_time: 10.0,
            last_frame: Instant::now(),
            seed_state,
            fx_state,
            audio,
            _activation: activation,
        }
    }

    fn snapshot(&self) -> Scene {
        Scene {
            mode: self.mode,
            ready: self.ready,
            state_time: self.state_time,
            play_time: self.play_time,
            clock: self.clock,
            run: self.run.clone(),
            best: self.best,
            new_best: self.new_best,
            muted: self.muted,
            sound_ready: self.sound_ready,
            autopilot: self.autopilot,
            hover: self.hover,
            pressed: self.pressed,
            particles: self.particles.clone(),
            confetti: self.confetti.clone(),
            score_pulse: self.score_pulse,
            flash: self.flash,
            shake: self.shake,
            wing_time: self.wing_time,
        }
    }

    fn advance(&mut self, dt: f32, cx: &mut Context<Self>) {
        self.state_time += dt;
        if self.mode != Mode::Paused {
            self.clock += dt;
        }
        self.score_pulse = (self.score_pulse - dt * 4.6).max(0.0);
        self.flash = (self.flash - dt * 4.2).max(0.0);
        self.shake = (self.shake - dt * 4.2).max(0.0);

        match self.mode {
            Mode::Menu => {
                self.wing_time += dt;
                self.run.ground_offset = (self.run.ground_offset + 62.0 * dt) % 2400.0;
                if self.autopilot && self.state_time > 0.95 {
                    self.start_game(cx);
                }
            }
            Mode::Playing => {
                self.wing_time += dt;
                if self.ready {
                    self.run.ground_offset = (self.run.ground_offset + 58.0 * dt) % 2400.0;
                    let target_y = BIRD_START_Y + (self.clock * 2.6).sin() * 5.0;
                    self.run.bird_y += (target_y - self.run.bird_y) * (1.0 - (-dt * 8.0).exp());
                    self.run.rotation += (0.04 - self.run.rotation) * (1.0 - (-dt * 9.0).exp());
                    if self.autopilot && self.state_time > 0.48 {
                        self.flap_now(cx);
                    }
                } else {
                    self.play_time += dt;
                    if self.autopilot {
                        self.auto_flap(cx);
                    }
                    let events = self.run.tick(dt);
                    self.handle_events(events, cx);
                }
            }
            Mode::Paused => {}
            Mode::GameOver => {
                if !self.run.landed {
                    let events = self.run.tick(dt);
                    self.handle_events(events, cx);
                }
                self.wing_time += dt;
                if self.autopilot && self.state_time > 2.9 {
                    self.start_game(cx);
                }
            }
        }

        self.update_particles(dt);
        self.update_confetti(dt);
        let next_hover = ui::button_at(
            self.mode,
            self.state_time,
            self.mouse_pos.0,
            self.mouse_pos.1,
        );
        if next_hover != self.hover {
            self.hover = next_hover;
        }
    }

    fn auto_flap(&mut self, cx: &mut Context<Self>) {
        if self.run.state != RunState::Flying {
            return;
        }
        let next_pipe = self
            .run
            .pipes
            .iter()
            .find(|pipe| pipe.x + PIPE_WIDTH + 10.0 > BIRD_X - 8.0);
        let target = next_pipe
            .map(|pipe| (pipe.gap_top + pipe.gap_bottom) * 0.5 + 8.0)
            .unwrap_or(350.0);
        let falling = self.run.bird_vy > -70.0;
        let below = self.run.bird_y > target + 13.0;
        let urgent = self.run.bird_y > target + 38.0 || self.run.bird_y > GROUND_Y - 95.0;
        if (below && falling) || urgent {
            self.flap_now(cx);
        }
    }

    fn handle_events(&mut self, events: Vec<GameEvent>, _cx: &mut Context<Self>) {
        for event in events {
            match event {
                GameEvent::Flap => {
                    self.wing_time = 0.0;
                    self.play_sound(Sound::Flap);
                    self.spawn_flap_particles();
                }
                GameEvent::Score => {
                    self.score_pulse = 1.0;
                    self.play_sound(Sound::Score);
                    self.spawn_score_sparkles();
                    if self.run.score > self.best {
                        self.best = self.run.score;
                        storage::save(SaveData {
                            best: self.best,
                            muted: self.muted,
                        });
                    }
                }
                GameEvent::Crashed => {
                    self.new_best = self.run.score > self.run_start_best && self.run.score > 0;
                    self.mode = Mode::GameOver;
                    self.state_time = 0.0;
                    self.shake = 1.0;
                    self.flash = 0.72;
                    self.hover = None;
                    self.pressed = None;
                    self.play_sound(Sound::Crash);
                    self.spawn_crash_particles();
                    if self.new_best {
                        self.play_sound(Sound::Best);
                        self.spawn_confetti();
                    }
                    storage::save(SaveData {
                        best: self.best,
                        muted: self.muted,
                    });
                }
                GameEvent::Landed => {
                    self.play_sound(Sound::Land);
                    self.shake = self.shake.max(0.28);
                    self.spawn_land_dust();
                }
            }
        }
    }

    fn start_game(&mut self, cx: &mut Context<Self>) {
        let seed = self.next_seed();
        self.run = Run::new(seed);
        self.run_start_best = self.best;
        self.new_best = false;
        self.mode = Mode::Playing;
        self.ready = true;
        self.state_time = 0.0;
        self.play_time = 0.0;
        self.wing_time = 8.0;
        self.score_pulse = 0.0;
        self.flash = 0.0;
        self.shake = 0.0;
        self.hover = None;
        self.pressed = None;
        self.particles.clear();
        self.confetti.clear();
        self.play_sound(Sound::Start);
        cx.notify();
    }

    fn go_menu(&mut self, cx: &mut Context<Self>) {
        let seed = self.next_seed();
        self.run = Run::new(seed);
        self.mode = Mode::Menu;
        self.ready = false;
        self.state_time = 0.0;
        self.play_time = 0.0;
        self.new_best = false;
        self.score_pulse = 0.0;
        self.flash = 0.0;
        self.shake = 0.0;
        self.hover = None;
        self.pressed = None;
        self.particles.clear();
        self.confetti.clear();
        self.play_sound(Sound::Button);
        cx.notify();
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Playing => {
                self.mode = Mode::Paused;
                self.state_time = 0.0;
                self.hover = None;
                self.pressed = None;
                self.play_sound(Sound::Pause);
                cx.notify();
            }
            Mode::Paused => {
                self.mode = Mode::Playing;
                self.state_time = 0.0;
                self.hover = None;
                self.pressed = None;
                self.play_sound(Sound::Button);
                cx.notify();
            }
            _ => {}
        }
    }

    fn play_sound(&self, sound: Sound) {
        if !self.muted {
            self.audio.play(sound);
        }
    }

    fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.muted;
        storage::save(SaveData {
            best: self.best,
            muted: self.muted,
        });
        if !self.muted {
            self.play_sound(Sound::Button);
        }
        cx.notify();
    }

    fn flap_now(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Playing && self.run.state == RunState::Flying {
            if self.ready {
                self.ready = false;
                self.play_time = 0.0;
            }
            let events = self.run.flap();
            self.handle_events(events, cx);
            cx.notify();
        }
    }

    fn activate_button(&mut self, button: Button, cx: &mut Context<Self>) {
        match button {
            Button::Play | Button::Again => self.start_game(cx),
            Button::Resume => self.toggle_pause(cx),
            Button::Restart => {
                self.play_sound(Sound::Button);
                self.start_game(cx);
            }
            Button::Menu => self.go_menu(cx),
            Button::Sound => self.toggle_mute(cx),
            Button::Pause => self.toggle_pause(cx),
        }
    }

    fn logical_position(&self, window: &Window, x: f32, y: f32) -> (f32, f32) {
        let viewport = window.viewport_size();
        let (ox, oy, scale) = scene_transform(viewport.width.as_f32(), viewport.height.as_f32());
        ((x - ox) / scale, (y - oy) / scale)
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.is_held {
            return;
        }
        let key = event.keystroke.key.to_ascii_lowercase();
        let character = event
            .keystroke
            .key_char
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let is_flap = matches!(key.as_str(), "space" | "up" | "w" | "enter")
            || matches!(character.as_str(), " " | "w");
        match key.as_str() {
            "a" => {
                if matches!(self.mode, Mode::Menu | Mode::Playing) {
                    self.autopilot = !self.autopilot;
                    self.play_sound(Sound::Button);
                    cx.notify();
                }
            }
            "m" => self.toggle_mute(cx),
            "p" | "escape" => match self.mode {
                Mode::Playing | Mode::Paused => self.toggle_pause(cx),
                Mode::GameOver if key == "escape" => self.go_menu(cx),
                _ => {}
            },
            "r" => {
                if self.mode != Mode::Menu {
                    self.start_game(cx);
                }
            }
            _ if is_flap => match self.mode {
                Mode::Menu => self.start_game(cx),
                Mode::Playing => {
                    if key != "enter" || self.ready {
                        self.flap_now(cx);
                    }
                }
                Mode::Paused => {
                    if key == "enter" || key == "space" {
                        self.toggle_pause(cx);
                    }
                }
                Mode::GameOver => {
                    if self.state_time >= GAME_OVER_READY {
                        self.start_game(cx);
                    }
                }
            },
            _ => {}
        }
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (x, y) =
            self.logical_position(window, event.position.x.as_f32(), event.position.y.as_f32());
        self.mouse_pos = (x, y);
        let next = ui::button_at(self.mode, self.state_time, x, y);
        if next != self.hover {
            self.hover = next;
            cx.notify();
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (x, y) =
            self.logical_position(window, event.position.x.as_f32(), event.position.y.as_f32());
        self.mouse_pos = (x, y);
        if let Some(button) = ui::button_at(self.mode, self.state_time, x, y) {
            self.pressed = Some(button);
            self.hover = Some(button);
            cx.notify();
        } else if self.mode == Mode::Playing {
            self.flap_now(cx);
        }
    }

    fn on_mouse_up(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) =
            self.logical_position(window, event.position.x.as_f32(), event.position.y.as_f32());
        self.mouse_pos = (x, y);
        let pressed = self.pressed.take();
        self.hover = ui::button_at(self.mode, self.state_time, x, y);
        if let Some(button) = pressed
            && ui::button_at(self.mode, self.state_time, x, y) == Some(button)
        {
            self.activate_button(button, cx);
        }
        cx.notify();
    }

    fn on_mouse_up_out(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pressed = None;
        cx.notify();
    }

    fn next_seed(&mut self) -> u32 {
        let value = xorshift(&mut self.seed_state);
        if value == 0 { 0x9e37_79b9 } else { value }
    }

    fn random(&mut self) -> f32 {
        ((xorshift(&mut self.fx_state) >> 8) as f32) / 16_777_216.0
    }

    fn random_range(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.random()
    }

    fn random_signed(&mut self, range: f32) -> f32 {
        self.random_range(-range, range)
    }

    fn push_particle(&mut self, particle: Particle) {
        if self.particles.len() < 240 {
            self.particles.push(particle);
        }
    }

    fn spawn_flap_particles(&mut self) {
        let bird_y = self.run.bird_y;
        let colors = [
            gpui::rgb(0xfff8e2),
            gpui::rgb(0xffe9a3),
            gpui::rgb(0xfffdf4),
        ];
        for index in 0..5 {
            let color = colors[index % colors.len()].alpha(0.86);
            let particle = Particle {
                kind: ParticleKind::Dust,
                x: BIRD_X - 15.0 + self.random_signed(4.0),
                y: bird_y + 9.0 + self.random_range(-3.0, 7.0),
                vx: self.random_range(-105.0, -28.0),
                vy: self.random_range(16.0, 74.0),
                gravity: 36.0,
                drag: 2.8,
                life: self.random_range(0.3, 0.52),
                max_life: 0.52,
                size: self.random_range(2.4, 4.4),
                rotation: 0.0,
                spin: 0.0,
                color,
            };
            let life = particle.life;
            let mut particle = particle;
            particle.max_life = life;
            self.push_particle(particle);
        }
    }

    fn spawn_score_sparkles(&mut self) {
        let colors = [
            gpui::rgb(0xffe066),
            gpui::rgb(0xfff8df),
            gpui::rgb(0xffa76b),
            gpui::rgb(0x8ff1df),
        ];
        let origin_x = BIRD_X + 8.0;
        let origin_y = self.run.bird_y - 6.0;
        for index in 0..9 {
            let angle = self.random_range(0.0, std::f32::consts::TAU);
            let speed = self.random_range(34.0, 118.0);
            let color = colors[index % colors.len()];
            let particle = Particle {
                kind: ParticleKind::Spark,
                x: origin_x + self.random_signed(5.0),
                y: origin_y + self.random_signed(5.0),
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 18.0,
                gravity: 120.0,
                drag: 1.6,
                life: self.random_range(0.4, 0.72),
                max_life: 0.72,
                size: self.random_range(2.4, 4.6),
                rotation: self.random_range(0.0, 1.6),
                spin: self.random_signed(5.0),
                color,
            };
            let life = particle.life;
            let mut particle = particle;
            particle.max_life = life;
            self.push_particle(particle);
        }
    }

    fn spawn_crash_particles(&mut self) {
        let origin_x = BIRD_X + 2.0;
        let origin_y = self.run.bird_y - 2.0;
        let feather_colors = [
            gpui::rgb(0xffd23f),
            gpui::rgb(0xffb52c),
            gpui::rgb(0xfff0b4),
            gpui::rgb(0xf58d25),
        ];
        for index in 0..18 {
            let angle = self.random_range(0.0, std::f32::consts::TAU);
            let speed = self.random_range(70.0, 255.0);
            let color = feather_colors[index % feather_colors.len()];
            let particle = Particle {
                kind: ParticleKind::Feather,
                x: origin_x + self.random_signed(8.0),
                y: origin_y + self.random_signed(8.0),
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 65.0,
                gravity: 520.0,
                drag: 0.8,
                life: self.random_range(0.65, 1.15),
                max_life: 1.15,
                size: self.random_range(3.2, 5.4),
                rotation: self.random_range(0.0, std::f32::consts::TAU),
                spin: self.random_signed(7.0),
                color,
            };
            let life = particle.life;
            let mut particle = particle;
            particle.max_life = life;
            self.push_particle(particle);
        }
        let spark_colors = [
            gpui::rgb(0xfff2ad),
            gpui::rgb(0xffffff),
            gpui::rgb(0xff9864),
        ];
        for index in 0..12 {
            let angle = self.random_range(0.0, std::f32::consts::TAU);
            let speed = self.random_range(85.0, 290.0);
            let color = spark_colors[index % spark_colors.len()];
            let particle = Particle {
                kind: ParticleKind::Spark,
                x: origin_x,
                y: origin_y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed - 30.0,
                gravity: 190.0,
                drag: 1.2,
                life: self.random_range(0.3, 0.55),
                max_life: 0.55,
                size: self.random_range(2.6, 4.5),
                rotation: self.random_range(0.0, 1.5),
                spin: self.random_signed(8.0),
                color,
            };
            let life = particle.life;
            let mut particle = particle;
            particle.max_life = life;
            self.push_particle(particle);
        }
        for _ in 0..6 {
            let particle = Particle {
                kind: ParticleKind::Dust,
                x: origin_x + self.random_signed(14.0),
                y: origin_y + self.random_signed(10.0),
                vx: self.random_signed(46.0),
                vy: self.random_range(-34.0, 10.0),
                gravity: -14.0,
                drag: 1.8,
                life: 0.48,
                max_life: 0.48,
                size: self.random_range(4.5, 8.0),
                rotation: 0.0,
                spin: 0.0,
                color: gpui::rgb(0xfff3d7).alpha(0.5),
            };
            self.push_particle(particle);
        }
    }

    fn spawn_land_dust(&mut self) {
        for _ in 0..10 {
            let particle = Particle {
                kind: ParticleKind::Dust,
                x: BIRD_X + self.random_signed(20.0),
                y: GROUND_Y - 3.0 + self.random_signed(2.0),
                vx: self.random_signed(82.0),
                vy: self.random_range(-68.0, -16.0),
                gravity: 26.0,
                drag: 2.2,
                life: self.random_range(0.32, 0.56),
                max_life: 0.56,
                size: self.random_range(2.8, 5.2),
                rotation: 0.0,
                spin: 0.0,
                color: gpui::rgb(0xf6e6bf).alpha(0.64),
            };
            let life = particle.life;
            let mut particle = particle;
            particle.max_life = life;
            self.push_particle(particle);
        }
    }

    fn spawn_confetti(&mut self) {
        let palette = [
            gpui::rgb(0xffd04a),
            gpui::rgb(0xff7858),
            gpui::rgb(0x5cd4bd),
            gpui::rgb(0xfff4d8),
            gpui::rgb(0xffa23e),
            gpui::rgb(0x53a8ca),
        ];
        for index in 0..60 {
            let color = palette[index % palette.len()];
            let width = self.random_range(4.0, 7.2);
            let x = self.random_range(14.0, VIEW_W - 14.0);
            let y = self.random_range(-140.0, -8.0);
            let vx = self.random_signed(38.0);
            let vy = self.random_range(54.0, 128.0);
            let rotation = self.random_range(0.0, std::f32::consts::TAU);
            let spin = self.random_signed(5.5);
            let height = width * self.random_range(0.45, 0.75);
            let phase = self.random_range(0.0, std::f32::consts::TAU);
            self.confetti.push(Confetti {
                x,
                y,
                vx,
                vy,
                gravity: 46.0,
                drag: 0.22,
                rotation,
                spin,
                width,
                height,
                age: 0.0,
                phase,
                color,
            });
        }
    }

    fn update_particles(&mut self, dt: f32) {
        for particle in &mut self.particles {
            particle.life -= dt;
            particle.vy += particle.gravity * dt;
            let damping = (1.0 - particle.drag * dt).max(0.0);
            particle.vx *= damping;
            particle.vy *= damping;
            particle.x += particle.vx * dt;
            particle.y += particle.vy * dt;
            particle.rotation += particle.spin * dt;
        }
        self.particles.retain(|particle| particle.life > 0.0);
    }

    fn update_confetti(&mut self, dt: f32) {
        for piece in &mut self.confetti {
            piece.age += dt;
            piece.vy += piece.gravity * dt;
            piece.vx *= (1.0 - piece.drag * dt).max(0.0);
            piece.x += (piece.vx + (piece.age * 3.1 + piece.phase).sin() * 26.0) * dt;
            piece.y += piece.vy * dt;
            piece.rotation += piece.spin * dt;
        }
        self.confetti
            .retain(|piece| piece.y < VIEW_H + 40.0 && piece.age < 6.0);
    }
}

impl Render for FlappyApp {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        self.last_frame = now;
        let cx = _cx;
        self.advance(dt, cx);
        window.request_animation_frame();

        let snapshot = self.snapshot();
        let focus_handle = self.focus_handle.clone();
        let pointer = self.hover.is_some();
        let cursor = if pointer {
            CursorStyle::PointingHand
        } else {
            CursorStyle::Arrow
        };

        div()
            .size_full()
            .overflow_hidden()
            .bg(gpui::rgb(0x0a2f38))
            .track_focus(&focus_handle)
            .cursor(cursor)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up_out))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| scene::draw(&snapshot, bounds, window, cx),
                )
                .size_full(),
            )
    }
}

fn xorshift(state: &mut u32) -> u32 {
    let mut value = *state;
    if value == 0 {
        value = 0x9e37_79b9;
    }
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    *state = value;
    value
}
