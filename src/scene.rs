#![allow(clippy::too_many_arguments)]

use std::f32::consts::{PI, TAU};

use gpui::{
    App, Background, BorderStyle, Bounds, ContentMask, Font, FontWeight, LineCap, LineJoin,
    PathBuilder, PathStyle, Pixels, Point, Rgba, ShapedLine, StrokeOptions, TextAlign, TextRun,
    Window, linear_color_stop, linear_gradient, point, px, quad, rgb, size, transparent_black,
};

use crate::app::{Confetti, ParticleKind, Scene};
use crate::game::{
    BIRD_X, GROUND_Y, PIPE_CAP_HEIGHT, PIPE_CAP_OVERHANG, PIPE_WIDTH, RunState, VIEW_H, VIEW_W,
    lerp,
};
use crate::ui::{self, Button, Mode, Rect};

const DISPLAY_FONT: &str = "Lilita One";
const BODY_FONT: &str = "Rounded Mplus 1c";
const INK: u32 = 0x103B45;
const SKY_HORIZON: f32 = 526.0;
const CARD_FILL: u32 = 0xFFF6E4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Anchor {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ButtonIcon {
    None,
    Play,
    Restart,
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug)]
struct Pose {
    x: f32,
    y: f32,
    rotation: f32,
    scale: f32,
}

impl Pose {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (sin, cos) = self.rotation.sin_cos();
        (
            self.x + self.scale * (x * cos - y * sin),
            self.y + self.scale * (x * sin + y * cos),
        )
    }
}

struct Painter<'a> {
    window: &'a mut Window,
    cx: &'a mut App,
    ox: f32,
    oy: f32,
    scale: f32,
}

impl<'a> Painter<'a> {
    fn point(&self, x: f32, y: f32) -> Point<Pixels> {
        point(px(self.ox + x * self.scale), px(self.oy + y * self.scale))
    }

    fn length(&self, value: f32) -> Pixels {
        px(value * self.scale)
    }

    fn with_shift(&mut self, dx: f32, dy: f32, draw: impl FnOnce(&mut Self)) {
        let old_ox = self.ox;
        let old_oy = self.oy;
        self.ox += dx * self.scale;
        self.oy += dy * self.scale;
        draw(self);
        self.ox = old_ox;
        self.oy = old_oy;
    }

    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, color: impl Into<Background>) {
        self.window.paint_quad(quad(
            Bounds::new(self.point(x, y), size(self.length(w), self.length(h))),
            px(0.0),
            color,
            px(0.0),
            transparent_black(),
            BorderStyle::default(),
        ));
    }

    fn rounded(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: impl Into<Background>,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let radius = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        self.window.paint_quad(quad(
            Bounds::new(self.point(x, y), size(self.length(w), self.length(h))),
            self.length(radius),
            color,
            px(0.0),
            transparent_black(),
            BorderStyle::default(),
        ));
    }

    fn rounded_gradient(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        angle: f32,
        from: Rgba,
        to: Rgba,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let radius = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        self.window.paint_quad(quad(
            Bounds::new(self.point(x, y), size(self.length(w), self.length(h))),
            self.length(radius),
            linear_gradient(
                angle,
                linear_color_stop(from, 0.0),
                linear_color_stop(to, 1.0),
            ),
            px(0.0),
            transparent_black(),
            BorderStyle::default(),
        ));
    }

    fn circle(&mut self, x: f32, y: f32, radius: f32, color: impl Into<Background>) {
        self.rounded(
            x - radius,
            y - radius,
            radius * 2.0,
            radius * 2.0,
            radius,
            color,
        );
    }

    fn panel(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Rgba,
        outline: Rgba,
        outline_width: f32,
    ) {
        self.rounded(
            x - outline_width,
            y - outline_width,
            w + outline_width * 2.0,
            h + outline_width * 2.0,
            radius + outline_width,
            outline,
        );
        self.rounded(x, y, w, h, radius, fill);
    }

    fn soft_shadow(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        spread: f32,
        offset_y: f32,
        alpha: f32,
    ) {
        let shadow = rgb(0x052A32);
        for index in 0..7 {
            let progress = index as f32 / 6.0;
            let grow = spread * (1.0 - progress);
            let layer_alpha = alpha * (0.12 + 0.16 * progress);
            self.rounded(
                x - grow,
                y - grow + offset_y,
                w + grow * 2.0,
                h + grow * 2.0,
                radius + grow,
                shadow.alpha(layer_alpha),
            );
        }
    }

    fn polygon(&mut self, points: &[(f32, f32)], color: Rgba) {
        if points.len() < 3 {
            return;
        }
        let mut builder = PathBuilder::fill();
        let mapped: Vec<Point<Pixels>> = points.iter().map(|&(x, y)| self.point(x, y)).collect();
        builder.add_polygon(&mapped, true);
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    fn stroke_path(
        &mut self,
        points: &[(f32, f32)],
        width: f32,
        color: Rgba,
        closed: bool,
        dash: Option<(f32, f32)>,
    ) {
        if points.len() < 2 {
            return;
        }
        let mut builder =
            PathBuilder::stroke(self.length(width)).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: width * self.scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                miter_limit: 4.0,
            }));
        if let Some((dash_len, gap_len)) = dash {
            builder = builder.dash_array(&[self.length(dash_len), self.length(gap_len)]);
        }
        builder.move_to(self.point(points[0].0, points[0].1));
        for &(x, y) in &points[1..] {
            builder.line_to(self.point(x, y));
        }
        if closed {
            builder.close();
        }
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    fn stroke_circle(&mut self, x: f32, y: f32, radius: f32, width: f32, color: Rgba) {
        let points = circle_points(x, y, radius, 40);
        self.stroke_path(&points, width, color, true, None);
    }

    fn shape(
        &mut self,
        text: &str,
        size: f32,
        family: &str,
        weight: FontWeight,
        color: Rgba,
    ) -> ShapedLine {
        let run = TextRun {
            len: text.len(),
            font: Font {
                family: family.into(),
                weight,
                ..Default::default()
            },
            color: color.into(),
            ..Default::default()
        };
        self.window.text_system().shape_line(
            text.to_string().into(),
            self.length(size),
            &[run],
            None,
        )
    }

    fn text_layout(
        &mut self,
        text: &str,
        size: f32,
        family: &str,
        weight: FontWeight,
        color: Rgba,
        x: f32,
        y: f32,
        anchor: Anchor,
    ) -> (ShapedLine, Point<Pixels>, Pixels) {
        let line = self.shape(text, size, family, weight, color);
        let width = line.width().as_f32();
        let size_px = size * self.scale;
        let (ascent, descent, cap_height) = font_ratios(family);
        let line_height = size_px * 1.3;
        let baseline_offset = (line_height - (ascent + descent) * size_px) * 0.5 + ascent * size_px;
        let anchor_x = self.ox + x * self.scale;
        let left = match anchor {
            Anchor::Left => anchor_x,
            Anchor::Center => anchor_x - width * 0.5,
            Anchor::Right => anchor_x - width,
        };
        let target_baseline = self.oy + y * self.scale + cap_height * size_px * 0.5;
        let top = target_baseline - baseline_offset;
        (line, point(px(left), px(top)), px(line_height))
    }

    fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        family: &str,
        weight: FontWeight,
        color: Rgba,
        anchor: Anchor,
    ) {
        let (line, origin, line_height) =
            self.text_layout(text, size, family, weight, color, x, y, anchor);
        let _ = line.paint(
            origin,
            line_height,
            TextAlign::Left,
            None,
            self.window,
            self.cx,
        );
    }

    fn measure(&mut self, text: &str, size: f32, family: &str, weight: FontWeight) -> f32 {
        let line = self.shape(text, size, family, weight, rgb(0xFFFFFF));
        line.width().as_f32() / self.scale
    }

    fn display_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        fill: Rgba,
        outline: Rgba,
        thickness: f32,
        shadow: f32,
        anchor: Anchor,
    ) {
        let (fill_line, origin, line_height) = self.text_layout(
            text,
            size,
            DISPLAY_FONT,
            FontWeight::NORMAL,
            fill,
            x,
            y,
            anchor,
        );
        if thickness <= 0.0 && shadow <= 0.0 {
            let _ = fill_line.paint(
                origin,
                line_height,
                TextAlign::Left,
                None,
                self.window,
                self.cx,
            );
            return;
        }
        let (outline_line, _, _) = self.text_layout(
            text,
            size,
            DISPLAY_FONT,
            FontWeight::NORMAL,
            outline,
            x,
            y,
            anchor,
        );
        if shadow > 0.0 {
            let _ = outline_line.paint(
                point(origin.x, origin.y + self.length(shadow)),
                line_height,
                TextAlign::Left,
                None,
                self.window,
                self.cx,
            );
        }
        if thickness > 0.0 {
            for index in 0..16 {
                let angle = index as f32 * TAU / 16.0;
                let dx = angle.cos() * thickness;
                let dy = angle.sin() * thickness;
                let _ = outline_line.paint(
                    point(origin.x + self.length(dx), origin.y + self.length(dy)),
                    line_height,
                    TextAlign::Left,
                    None,
                    self.window,
                    self.cx,
                );
            }
        }
        let _ = fill_line.paint(
            origin,
            line_height,
            TextAlign::Left,
            None,
            self.window,
            self.cx,
        );
    }
}

fn font_ratios(family: &str) -> (f32, f32, f32) {
    if family == DISPLAY_FONT {
        (0.923, 0.220, 0.704)
    } else {
        (1.075, 0.320, 0.730)
    }
}

pub fn draw(scene: &Scene, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let width = bounds.size.width.as_f32();
    let height = bounds.size.height.as_f32();
    window.paint_quad(quad(
        bounds,
        px(0.0),
        rgb(0x0A2F38),
        px(0.0),
        transparent_black(),
        BorderStyle::default(),
    ));
    let (base_ox, base_oy, scale) = ui::scene_transform(width, height);
    let shake = scene.shake.clamp(0.0, 1.0).powf(1.7);
    let shake_x = if shake > 0.001 {
        (scene.clock * 93.0).sin() * 6.5 * shake
    } else {
        0.0
    };
    let shake_y = if shake > 0.001 {
        (scene.clock * 79.0 + 1.4).cos() * 5.0 * shake
    } else {
        0.0
    };
    let scene_bounds = Bounds::new(
        point(px(base_ox), px(base_oy)),
        size(px(VIEW_W * scale), px(VIEW_H * scale)),
    );
    window.with_content_mask(
        Some(ContentMask {
            bounds: scene_bounds,
        }),
        |window| {
            let mut p = Painter {
                window,
                cx,
                ox: base_ox + shake_x * scale,
                oy: base_oy + shake_y * scale,
                scale,
            };

            draw_sky(&mut p, scene);
            draw_horizon(&mut p, scene);
            if scene.mode != Mode::Menu {
                draw_pipes(&mut p, scene);
            }
            draw_ground(&mut p, scene);

            if scene.mode == Mode::Menu {
                draw_menu(&mut p, scene);
                return;
            }

            draw_run_bird(&mut p, scene);
            draw_particles(&mut p, scene);

            if scene.flash > 0.0 {
                p.quad(
                    0.0,
                    0.0,
                    VIEW_W,
                    VIEW_H,
                    rgb(0xFFF3D8).alpha((scene.flash * 0.72).clamp(0.0, 0.7)),
                );
            }

            match scene.mode {
                Mode::Playing => draw_playing_hud(&mut p, scene),
                Mode::Paused => draw_pause_overlay(&mut p, scene),
                Mode::GameOver => draw_game_over_overlay(&mut p, scene),
                Mode::Menu => {}
            }
        },
    );
}

fn draw_sky(p: &mut Painter, scene: &Scene) {
    let t = scene.clock;
    p.quad(0.0, 0.0, VIEW_W, VIEW_H, rgb(0xFFE4AB));
    p.quad(
        0.0,
        0.0,
        VIEW_W,
        232.0,
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x0C759E), 0.0),
            linear_color_stop(rgb(0x46B7CA), 1.0),
        ),
    );
    p.quad(
        0.0,
        230.0,
        VIEW_W,
        170.0,
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x46B7CA), 0.0),
            linear_color_stop(rgb(0x9CE2DC), 1.0),
        ),
    );
    p.quad(
        0.0,
        398.0,
        VIEW_W,
        132.0,
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0x9CE2DC), 0.0),
            linear_color_stop(rgb(0xFDE8BA), 1.0),
        ),
    );
    p.quad(
        0.0,
        528.0,
        VIEW_W,
        48.0,
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xFDE8BA), 0.0),
            linear_color_stop(rgb(0xFDE8BA), 1.0),
        ),
    );

    let sun_x = 360.0;
    let sun_y = 150.0;
    p.circle(sun_x, sun_y, 140.0, rgb(0xFFF0B8).alpha(0.075));
    p.circle(sun_x, sun_y, 112.0, rgb(0xFFF1BA).alpha(0.105));
    p.circle(sun_x, sun_y, 88.0, rgb(0xFFF3C2).alpha(0.15));
    p.circle(sun_x, sun_y, 62.0, rgb(0xFFF3C6).alpha(0.85));
    p.circle(sun_x, sun_y, 56.0, rgb(0xFFF5CE));
    p.circle(sun_x - 12.0, sun_y - 14.0, 40.0, rgb(0xFFFBE6).alpha(0.78));
    for index in 0..12 {
        let angle = index as f32 * TAU / 12.0 + 0.18;
        let inner = 72.0;
        let outer = 78.0 + (index % 2) as f32 * 4.0;
        let start = (sun_x + angle.cos() * inner, sun_y + angle.sin() * inner);
        let end = (sun_x + angle.cos() * outer, sun_y + angle.sin() * outer);
        p.stroke_path(&[start, end], 2.4, rgb(0xFFF4CC).alpha(0.45), false, None);
    }

    for index in 0..3 {
        let x = 292.0 + index as f32 * 19.0 + (t * 0.42 + index as f32).sin() * 11.0;
        let y = 88.0 + index as f32 * 12.0 + (t * 1.5 + index as f32 * 0.9).sin() * 3.5;
        let scale = 0.9 - index as f32 * 0.12;
        let flap = (t * 6.2 + index as f32 * 0.8).sin();
        draw_distant_bird(p, x, y, scale, flap, rgb(0x165B69).alpha(0.46));
    }

    let clouds = [
        (52.0, 96.0, 0.96, 4.4, 0.72),
        (338.0, 64.0, 0.62, 2.6, 0.50),
        (430.0, 250.0, 0.84, 5.2, 0.64),
        (18.0, 286.0, 0.64, 3.5, 0.48),
        (204.0, 438.0, 0.82, 6.0, 0.56),
        (366.0, 466.0, 0.54, 2.9, 0.44),
        (128.0, 480.0, 0.46, 2.2, 0.36),
    ];
    for (start_x, y, scale, speed, alpha) in clouds {
        let x = wrap(start_x + t * speed, -94.0, 668.0);
        draw_cloud(p, x, y, scale, alpha);
    }
}

fn draw_distant_bird(p: &mut Painter, x: f32, y: f32, scale: f32, flap: f32, color: Rgba) {
    let lift = flap * 3.0 * scale;
    let points = [
        (x - 9.0 * scale, y + 1.0 * scale + lift),
        (x - 5.0 * scale, y - 1.6 * scale),
        (x, y + 1.2 * scale),
        (x + 5.0 * scale, y - 1.6 * scale),
        (x + 9.0 * scale, y + 1.0 * scale + lift),
    ];
    p.stroke_path(&points, 1.7 * scale, color, false, None);
}

fn draw_cloud(p: &mut Painter, x: f32, y: f32, scale: f32, alpha: f32) {
    let shade = rgb(0xF3D6AB).alpha(alpha * 0.56);
    let light = rgb(0xFFFBEF).alpha(alpha);
    p.rounded(
        x - 44.0 * scale,
        y + 3.0 * scale,
        88.0 * scale,
        14.0 * scale,
        7.0 * scale,
        shade,
    );
    for (dx, dy, radius) in [
        (-29.0, 1.0, 14.0),
        (-6.0, -2.0, 18.0),
        (20.0, 0.0, 15.0),
        (35.0, 4.0, 10.0),
    ] {
        p.circle(
            x + dx * scale,
            y + (dy + 4.0) * scale,
            radius * scale,
            shade,
        );
    }
    p.rounded(
        x - 40.0 * scale,
        y + 2.0 * scale,
        80.0 * scale,
        14.0 * scale,
        7.0 * scale,
        light,
    );
    for (dx, dy, radius) in [
        (-33.0, 2.0, 11.0),
        (-21.0, -6.0, 15.0),
        (-4.0, -15.0, 20.0),
        (15.0, -10.0, 17.0),
        (31.0, -1.0, 12.0),
        (8.0, 1.0, 19.0),
        (-12.0, 4.0, 16.0),
    ] {
        p.circle(x + dx * scale, y + dy * scale, radius * scale, light);
    }
    p.circle(
        x - 12.0 * scale,
        y - 12.0 * scale,
        8.0 * scale,
        rgb(0xFFFFFF).alpha(alpha * 0.32),
    );
}

fn draw_horizon(p: &mut Painter, scene: &Scene) {
    let t = scene.clock;
    let far_left = [
        (-30.0, 530.0),
        (-30.0, 510.0),
        (4.0, 502.0),
        (24.0, 490.0),
        (46.0, 478.0),
        (64.0, 470.0),
        (82.0, 466.0),
        (98.0, 476.0),
        (116.0, 484.0),
        (136.0, 494.0),
        (156.0, 488.0),
        (178.0, 500.0),
        (202.0, 508.0),
        (232.0, 514.0),
        (262.0, 520.0),
        (284.0, 530.0),
    ];
    p.polygon(&far_left, rgb(0x8ACBC3).alpha(0.88));
    let far_right = [
        (286.0, 530.0),
        (308.0, 520.0),
        (326.0, 506.0),
        (342.0, 494.0),
        (360.0, 484.0),
        (380.0, 474.0),
        (398.0, 484.0),
        (416.0, 494.0),
        (434.0, 498.0),
        (454.0, 510.0),
        (476.0, 504.0),
        (510.0, 516.0),
        (510.0, 530.0),
    ];
    p.polygon(&far_right, rgb(0x7AC0BD).alpha(0.9));
    let mid_left = [
        (42.0, 530.0),
        (56.0, 518.0),
        (74.0, 506.0),
        (92.0, 500.0),
        (110.0, 503.0),
        (128.0, 510.0),
        (150.0, 516.0),
        (174.0, 522.0),
        (198.0, 530.0),
    ];
    p.polygon(&mid_left, rgb(0x4F9EA5));
    let mid_right = [
        (350.0, 530.0),
        (370.0, 518.0),
        (390.0, 510.0),
        (412.0, 506.0),
        (434.0, 512.0),
        (456.0, 518.0),
        (482.0, 522.0),
        (510.0, 530.0),
    ];
    p.polygon(&mid_right, rgb(0x4B99A1));

    let islet = [
        (64.0, 530.0),
        (72.0, 516.0),
        (82.0, 507.0),
        (92.0, 503.0),
        (104.0, 507.0),
        (116.0, 516.0),
        (126.0, 530.0),
    ];
    p.polygon(&islet, rgb(0x2D7D87));
    draw_palm(p, 92.0, 505.0, 43.0, -4.0, rgb(0x1D5B67));
    draw_palm(p, 102.0, 508.0, 31.0, 3.5, rgb(0x256B75));

    p.rounded_gradient(
        0.0,
        SKY_HORIZON,
        VIEW_W,
        GROUND_Y - SKY_HORIZON + 2.0,
        0.0,
        180.0,
        rgb(0x6BD1D4),
        rgb(0x0A7089),
    );
    p.quad(
        0.0,
        SKY_HORIZON,
        VIEW_W,
        38.0,
        linear_gradient(
            180.0,
            linear_color_stop(rgb(0xCFF7EF).alpha(0.4), 0.0),
            linear_color_stop(rgb(0xCFF7EF).alpha(0.0), 1.0),
        ),
    );
    p.rounded(
        0.0,
        SKY_HORIZON - 1.2,
        VIEW_W,
        2.2,
        1.1,
        rgb(0xF8FADF).alpha(0.55),
    );

    let reflection_x = 360.0;
    for index in 0..9 {
        let y = 538.0 + index as f32 * 15.5;
        let shimmer = (t * 2.1 + index as f32 * 0.9).sin();
        let half = 10.0 + index as f32 * 1.7 + shimmer * 6.0;
        let alpha = 0.42 - index as f32 * 0.033;
        p.rounded(
            reflection_x - half,
            y,
            half * 2.0,
            3.4,
            1.7,
            rgb(0xFFF1BF).alpha(alpha.clamp(0.08, 0.5)),
        );
        if index % 2 == 0 {
            p.rounded(
                reflection_x + half + 6.0,
                y + 1.0,
                9.0,
                2.6,
                1.3,
                rgb(0xFFF1BF).alpha(alpha * 0.7),
            );
        }
    }

    for (row_index, base_y) in [545.0_f32, 563.0, 586.0, 613.0, 642.0, 669.0]
        .into_iter()
        .enumerate()
    {
        let amplitude = 1.5 + row_index as f32 * 0.18;
        let speed = 0.9 + row_index as f32 * 0.16;
        let mut points = Vec::with_capacity(52);
        for step in 0..=52 {
            let x = -12.0 + step as f32 * 9.8;
            let y = base_y
                + (x * 0.047 + t * speed + row_index as f32 * 0.8).sin() * amplitude
                + (x * 0.11 - t * 0.6 + row_index as f32).cos() * 0.7;
            points.push((x, y));
        }
        let alpha = 0.22 - row_index as f32 * 0.015;
        p.stroke_path(&points, 1.7, rgb(0xD8FCF2).alpha(alpha), false, None);
        if row_index % 2 == 0 {
            let mut dashed = Vec::new();
            for step in 0..=26 {
                let x = 20.0 + step as f32 * 18.0 + ((t * 7.0 + row_index as f32 * 13.0) % 18.0);
                let y = base_y
                    + 3.0
                    + (x * 0.047 + t * speed + row_index as f32 * 0.8).sin() * amplitude;
                dashed.push((x, y));
            }
            p.stroke_path(
                &dashed,
                1.5,
                rgb(0xF3FEF8).alpha(alpha * 0.85),
                false,
                Some((8.0, 15.0)),
            );
        }
    }

    draw_sailboat(p, 178.0, 528.0 + (t * 1.35).sin() * 1.3);
}

fn draw_palm(p: &mut Painter, base_x: f32, base_y: f32, height: f32, lean: f32, color: Rgba) {
    let mut trunk = Vec::new();
    for step in 0..=9 {
        let amount = step as f32 / 9.0;
        let x = base_x + lean * amount * amount;
        let y = base_y - height * amount;
        trunk.push((x, y));
    }
    p.stroke_path(&trunk, 2.6, color, false, None);
    let top_x = base_x + lean;
    let top_y = base_y - height;
    let fronds = [
        (-2.95, 31.0, 12.0, 2.0),
        (-2.52, 37.0, 15.0, 2.2),
        (-2.08, 36.0, 16.0, 2.2),
        (-1.63, 33.0, 14.0, 2.1),
        (-1.16, 35.0, 15.0, 2.1),
        (-0.72, 32.0, 12.0, 2.0),
        (-0.28, 27.0, 9.0, 1.8),
    ];
    for (angle, length, droop, width) in fronds {
        let leaf = leaf_polygon(top_x, top_y, angle, length, droop, width);
        p.polygon(&leaf, color);
    }
    p.circle(top_x, top_y, 2.4, color);
}

fn leaf_polygon(
    base_x: f32,
    base_y: f32,
    angle: f32,
    length: f32,
    droop: f32,
    width: f32,
) -> Vec<(f32, f32)> {
    let mut upper = Vec::new();
    let mut lower = Vec::new();
    let segments = 8;
    let dir_x = angle.cos();
    let dir_y = angle.sin();
    let perp_x = -dir_y;
    let perp_y = dir_x;
    for step in 0..=segments {
        let amount = step as f32 / segments as f32;
        let reach = length * amount;
        let center_x = base_x + dir_x * reach;
        let center_y = base_y + dir_y * reach + droop * amount * amount;
        let half = width * (PI * amount).sin().max(0.0) * (0.55 + amount * 0.45);
        upper.push((center_x + perp_x * half, center_y + perp_y * half));
        lower.push((center_x - perp_x * half, center_y - perp_y * half));
    }
    lower.reverse();
    upper.extend(lower);
    upper
}

fn draw_sailboat(p: &mut Painter, x: f32, y: f32) {
    let mast = rgb(0x123E48);
    p.stroke_path(&[(x, y - 26.0), (x, y - 2.0)], 1.8, mast, false, None);
    p.polygon(
        &[(x + 1.5, y - 25.0), (x + 1.5, y - 3.0), (x + 16.0, y - 3.0)],
        rgb(0xFFF4D6),
    );
    p.polygon(
        &[(x - 1.5, y - 18.0), (x - 1.5, y - 3.0), (x - 11.0, y - 3.0)],
        rgb(0xFFE2A4),
    );
    p.polygon(
        &[
            (x - 18.0, y - 1.0),
            (x + 18.0, y - 1.0),
            (x + 11.0, y + 7.0),
            (x - 12.0, y + 7.0),
        ],
        rgb(0x16434D),
    );
    p.rounded(x - 12.0, y + 2.0, 23.0, 2.0, 1.0, rgb(0xFFF2CC).alpha(0.45));
    p.rounded(
        x - 15.0,
        y + 10.0,
        30.0,
        1.8,
        0.9,
        rgb(0xD9FBF2).alpha(0.32),
    );
}

fn draw_ground(p: &mut Painter, scene: &Scene) {
    let offset = scene.run.ground_offset;
    let t = scene.clock;
    p.rounded_gradient(
        0.0,
        707.0,
        VIEW_W,
        VIEW_H - 707.0,
        0.0,
        180.0,
        rgb(0xE5B572),
        rgb(0xC98D50),
    );
    p.quad(0.0, 725.0, VIEW_W, 6.0, rgb(0xD09A5A).alpha(0.5));
    p.quad(0.0, 748.0, VIEW_W, 6.0, rgb(0xB77C43).alpha(0.32));

    for index in 0..9 {
        let x = wrap(index as f32 * 72.0 + 16.0 - offset, -40.0, 580.0);
        let y = 728.0 + ((index * 37) % 23) as f32;
        let width = 8.0 + ((index * 13) % 7) as f32;
        p.rounded(x, y, width, 4.2, 2.1, rgb(0xF0D095).alpha(0.52));
        p.rounded(
            x + 2.5,
            y + 2.0,
            width - 3.0,
            2.0,
            1.0,
            rgb(0xA96F3C).alpha(0.26),
        );
        p.circle(x - 9.0, y + 9.0, 1.8, rgb(0xB67D45).alpha(0.4));
    }

    let mut grass_top = Vec::new();
    let mut grass_highlight = Vec::new();
    for step in 0..=50 {
        let x = step as f32 * 10.0 - 5.0;
        let y =
            GROUND_Y - 1.4 + ((x + offset) * 0.055).sin() * 2.0 + ((x + offset) * 0.13).cos() * 0.9;
        grass_top.push((x, y));
        grass_highlight.push((x, y + 1.4));
    }
    let mut grass_polygon = grass_top.clone();
    grass_polygon.push((485.0, 722.0));
    grass_polygon.push((-5.0, 722.0));
    p.polygon(&grass_polygon, rgb(0x95D65B));

    let mut grass_dark = Vec::new();
    for step in 0..=50 {
        let x = step as f32 * 10.0 - 5.0;
        let y = 705.0 + ((x + offset) * 0.06 + 1.1).sin() * 1.7 + ((x + offset) * 0.12).cos() * 0.7;
        grass_dark.push((x, y));
    }
    let mut dark_polygon = grass_dark.clone();
    dark_polygon.push((485.0, 722.0));
    dark_polygon.push((-5.0, 722.0));
    p.polygon(&dark_polygon, rgb(0x6EB847));

    p.stroke_path(
        &grass_highlight,
        2.3,
        rgb(0xD9F5A5).alpha(0.86),
        false,
        None,
    );

    for index in 0..12 {
        let x = wrap(index as f32 * 53.0 + 14.0 - offset, -30.0, 540.0);
        let base_y = 695.0 + ((index * 3) % 4) as f32;
        let sway = (t * 2.3 + index as f32).sin() * 1.4;
        let dark = rgb(0x4E9E3C).alpha(0.9);
        let light = rgb(0xCFF28B).alpha(0.85);
        p.stroke_path(
            &[(x, base_y), (x - 3.5 + sway * 0.4, base_y - 8.0)],
            2.2,
            dark,
            false,
            None,
        );
        p.stroke_path(
            &[(x, base_y), (x + sway, base_y - 11.0)],
            2.3,
            dark,
            false,
            None,
        );
        p.stroke_path(
            &[(x + 1.0, base_y), (x + 5.5 + sway * 0.3, base_y - 7.0)],
            2.1,
            dark,
            false,
            None,
        );
        p.stroke_path(
            &[(x + 0.8, base_y - 4.0), (x + 2.2 + sway, base_y - 10.0)],
            1.2,
            light,
            false,
            None,
        );
        if index % 4 == 1 {
            let flower_x = x + 20.0;
            let flower_y = base_y + 1.0;
            let petal = rgb(0xFF8C69);
            for petal_index in 0..5 {
                let angle = petal_index as f32 * TAU / 5.0 + 0.3;
                p.circle(
                    flower_x + angle.cos() * 3.1,
                    flower_y + angle.sin() * 3.1,
                    2.1,
                    petal,
                );
            }
            p.circle(flower_x, flower_y, 1.9, rgb(0xFFE27B));
        }
    }
}

fn draw_pipes(p: &mut Painter, scene: &Scene) {
    for pipe in &scene.run.pipes {
        if pipe.x > VIEW_W + 24.0 || pipe.x + PIPE_WIDTH < -24.0 {
            continue;
        }
        draw_pipe_pair(p, pipe.x, pipe.gap_top, pipe.gap_bottom);
    }
}

fn draw_pipe_pair(p: &mut Painter, x: f32, gap_top: f32, gap_bottom: f32) {
    let outline = rgb(0x0A3B38);
    let shadow = rgb(0x062A31).alpha(0.14);
    let cap_top = gap_top - PIPE_CAP_HEIGHT;
    let cap_bottom = gap_bottom;
    let cap_x = x - PIPE_CAP_OVERHANG;
    let cap_w = PIPE_WIDTH + PIPE_CAP_OVERHANG * 2.0;

    let top_body_start = -30.0;
    let top_body_end = gap_top - 8.0;
    let bottom_body_start = gap_bottom + 8.0;
    let bottom_body_end = GROUND_Y + 34.0;

    p.rounded(
        x + 6.0,
        top_body_start + 5.0,
        PIPE_WIDTH,
        top_body_end - top_body_start,
        9.0,
        shadow,
    );
    p.rounded(
        x + 6.0,
        bottom_body_start + 5.0,
        PIPE_WIDTH,
        bottom_body_end - bottom_body_start,
        9.0,
        shadow,
    );
    p.rounded(
        cap_x + 6.0,
        cap_top + 4.0,
        cap_w,
        PIPE_CAP_HEIGHT,
        10.0,
        rgb(0x062A31).alpha(0.12),
    );
    p.rounded(
        cap_x + 6.0,
        cap_bottom + 4.0,
        cap_w,
        PIPE_CAP_HEIGHT,
        10.0,
        rgb(0x062A31).alpha(0.12),
    );

    draw_pipe_body(p, x, top_body_start, top_body_end);
    draw_pipe_body(p, x, bottom_body_start, bottom_body_end);
    draw_pipe_cap(p, cap_x, cap_top, cap_w, gap_top, outline);
    draw_pipe_cap(p, cap_x, cap_bottom, cap_w, gap_bottom, outline);
}

fn draw_pipe_body(p: &mut Painter, x: f32, y_start: f32, y_end: f32) {
    let height = y_end - y_start;
    if height <= 0.0 {
        return;
    }
    let outline = rgb(0x0A3B38);
    p.rounded(x - 3.0, y_start, PIPE_WIDTH + 6.0, height, 10.0, outline);
    p.rounded_gradient(
        x,
        y_start + 3.0,
        PIPE_WIDTH,
        height - 6.0,
        7.0,
        90.0,
        rgb(0x55D98B),
        rgb(0x0E785A),
    );
    p.rounded(
        x + 10.0,
        y_start + 3.0,
        6.5,
        height - 6.0,
        3.25,
        rgb(0xC9FAC3).alpha(0.56),
    );
    p.rounded(
        x + 20.0,
        y_start + 3.0,
        2.8,
        height - 6.0,
        1.4,
        rgb(0xDDFBD2).alpha(0.25),
    );
    p.rounded(
        x + PIPE_WIDTH - 15.0,
        y_start + 3.0,
        11.0,
        height - 6.0,
        5.5,
        rgb(0x073C38).alpha(0.2),
    );
    let seam_step = 56.0;
    let mut seam = gap_y_start_for_body(y_start, y_end);
    while seam < y_end - 8.0 {
        p.rounded(
            x + 3.0,
            seam,
            PIPE_WIDTH - 6.0,
            2.2,
            1.1,
            rgb(0x073C38).alpha(0.12),
        );
        seam += seam_step;
    }
}

fn gap_y_start_for_body(y_start: f32, _y_end: f32) -> f32 {
    if y_start < 0.0 {
        24.0
    } else {
        ((y_start / 56.0).ceil() * 56.0) + 8.0
    }
}

fn draw_pipe_cap(p: &mut Painter, x: f32, y: f32, w: f32, _edge: f32, outline: Rgba) {
    p.rounded(x, y, w, PIPE_CAP_HEIGHT, 10.0, outline);
    p.rounded_gradient(
        x + 3.0,
        y + 3.0,
        w - 6.0,
        PIPE_CAP_HEIGHT - 6.0,
        7.5,
        90.0,
        rgb(0x7DE9A5),
        rgb(0x11916B),
    );
    p.rounded(
        x + 12.0,
        y + 7.0,
        7.2,
        PIPE_CAP_HEIGHT - 14.0,
        3.6,
        rgb(0xD3FCCA).alpha(0.68),
    );
    p.rounded(
        x + 23.0,
        y + 7.0,
        3.0,
        PIPE_CAP_HEIGHT - 14.0,
        1.5,
        rgb(0xE4FDDD).alpha(0.32),
    );
    p.rounded(
        x + w - 18.0,
        y + 6.0,
        12.0,
        PIPE_CAP_HEIGHT - 12.0,
        6.0,
        rgb(0x073D38).alpha(0.22),
    );
    p.rounded(
        x + 10.0,
        y + 5.0,
        w - 20.0,
        2.2,
        1.1,
        rgb(0xF1FFE8).alpha(0.35),
    );
    p.rounded(
        x + 10.0,
        y + PIPE_CAP_HEIGHT - 8.0,
        w - 20.0,
        3.2,
        1.6,
        rgb(0x063834).alpha(0.14),
    );
}

fn draw_run_bird(p: &mut Painter, scene: &Scene) {
    let dead = scene.run.state == RunState::Crashed;
    let wing = if dead {
        0.82
    } else if scene.ready {
        0.08 + (scene.clock * 4.6).sin() * 0.68
    } else {
        flap_wing(scene.wing_time, scene.clock)
    };
    let blink = !dead
        && if scene.ready {
            (scene.clock + 0.5) % 3.2 > 3.06
        } else {
            (scene.clock + 1.35) % 4.1 > 3.95
        };
    draw_bird(
        p,
        BIRD_X,
        scene.run.bird_y,
        scene.run.rotation,
        1.0,
        wing,
        blink,
        dead,
    );
}

fn flap_wing(time_since_flap: f32, clock: f32) -> f32 {
    let time = time_since_flap.max(0.0);
    if time < 0.065 {
        -0.96
    } else if time < 0.22 {
        lerp(-0.96, 0.84, ease_out_cubic((time - 0.065) / 0.155))
    } else if time < 0.56 {
        lerp(0.84, 0.34, ease_in_out((time - 0.22) / 0.34))
    } else {
        0.34 + (clock * 5.2).sin() * 0.035
    }
}

fn draw_bird(
    p: &mut Painter,
    x: f32,
    y: f32,
    rotation: f32,
    scale: f32,
    wing: f32,
    blink: bool,
    dead: bool,
) {
    let pose = Pose {
        x,
        y,
        rotation,
        scale,
    };
    let outline = rgb(0x123B44);
    let outline_width = 3.1 * scale;
    let thin_outline = 2.55 * scale;

    let tail_feathers = [
        (-20.0, 4.2, 11.5, 5.1, 0.36),
        (-22.0, 0.0, 12.2, 5.4, 0.0),
        (-20.0, -4.2, 11.2, 4.9, -0.34),
    ];
    for (cx, cy, rx, ry, angle) in tail_feathers {
        let points = posed_ellipse(pose, cx, cy, rx, ry, angle, 26);
        p.polygon(&points, rgb(0xFFAE2C));
        p.stroke_path(&points, outline_width * 0.86, outline, true, None);
    }

    let body = posed_ellipse(pose, 0.0, 0.0, 19.5, 16.5, 0.0, 36);
    p.polygon(&body, rgb(0xFFD23F));
    p.stroke_path(&body, outline_width, outline, true, None);

    let lower_shade = posed_ellipse(pose, 1.6, 6.3, 14.8, 8.8, 0.04, 28);
    p.polygon(&lower_shade, rgb(0xF4AE2B).alpha(0.58));
    let belly = posed_ellipse(pose, 5.0, 6.9, 11.2, 7.2, 0.05, 28);
    p.polygon(&belly, rgb(0xFFF0B5));
    let cheek = posed_ellipse(pose, 3.0, 2.6, 3.4, 2.6, 0.0, 18);
    p.polygon(&cheek, rgb(0xFF9B69).alpha(0.52));

    let wing_y = -1.0 + wing * 7.7;
    let wing_angle = wing * 0.55;
    let wing_points = posed_ellipse(pose, -8.2, wing_y, 10.8, 6.2, wing_angle, 26);
    p.polygon(&wing_points, rgb(0xFFB32D));
    p.stroke_path(&wing_points, thin_outline, outline, true, None);
    let wing_shine = posed_ellipse(pose, -9.4, wing_y - 1.1, 6.4, 3.2, wing_angle, 20);
    p.polygon(&wing_shine, rgb(0xFFDD6B).alpha(0.9));

    let white = posed_ellipse(pose, 7.7, -6.5, 6.7, 7.2, 0.0, 30);
    p.polygon(&white, rgb(0xFFFFFF));
    p.stroke_path(&white, thin_outline, outline, true, None);
    if dead {
        let a = pose.point(5.4, -8.8);
        let b = pose.point(10.0, -4.2);
        let c = pose.point(10.0, -8.8);
        let d = pose.point(5.4, -4.2);
        p.stroke_path(&[a, b], 2.2 * scale, outline, false, None);
        p.stroke_path(&[c, d], 2.2 * scale, outline, false, None);
    } else if blink {
        let lid = vec![
            pose.point(4.4, -6.5),
            pose.point(7.7, -5.5),
            pose.point(11.0, -6.5),
        ];
        p.stroke_path(&lid, 2.1 * scale, outline, false, None);
    } else {
        let pupil = posed_ellipse(pose, 9.0, -6.2, 3.25, 3.6, 0.0, 18);
        p.polygon(&pupil, rgb(0x16323B));
        let glint = posed_ellipse(pose, 10.1, -7.35, 1.25, 1.25, 0.0, 12);
        p.polygon(&glint, rgb(0xFFFFFF));
    }

    let lower_beak_local = [
        (14.0, 2.0),
        (22.0, 3.6),
        (26.5, 5.0),
        (22.0, 7.8),
        (15.5, 8.8),
        (12.5, 6.0),
    ];
    let lower_beak: Vec<(f32, f32)> = lower_beak_local
        .iter()
        .map(|&(lx, ly)| pose.point(lx, ly))
        .collect();
    p.polygon(&lower_beak, rgb(0xF16E24));
    p.stroke_path(&lower_beak, thin_outline * 0.94, outline, true, None);

    let upper_beak_local = [
        (14.5, -6.2),
        (20.0, -5.0),
        (25.5, -2.5),
        (30.0, 0.8),
        (25.8, 2.6),
        (19.0, 3.2),
        (14.0, 2.2),
    ];
    let upper_beak: Vec<(f32, f32)> = upper_beak_local
        .iter()
        .map(|&(lx, ly)| pose.point(lx, ly))
        .collect();
    p.polygon(&upper_beak, rgb(0xFF8B2D));
    p.stroke_path(&upper_beak, thin_outline * 0.94, outline, true, None);
    let beak_shine_local = [
        (19.0, -3.4),
        (24.8, -1.0),
        (26.0, 0.0),
        (22.0, 0.0),
        (18.4, -2.0),
    ];
    let beak_shine: Vec<(f32, f32)> = beak_shine_local
        .iter()
        .map(|&(lx, ly)| pose.point(lx, ly))
        .collect();
    p.polygon(&beak_shine, rgb(0xFFB45D).alpha(0.62));
}

fn draw_particles(p: &mut Painter, scene: &Scene) {
    for particle in &scene.particles {
        let life_ratio = (particle.life / particle.max_life.max(0.001)).clamp(0.0, 1.0);
        let alpha = life_ratio.powf(0.65) * particle.color.a;
        let color = particle.color.alpha(alpha);
        match particle.kind {
            ParticleKind::Dust => {
                let grow = if particle.kind == ParticleKind::Dust {
                    1.0 + (1.0 - life_ratio) * 0.8
                } else {
                    1.0
                };
                p.circle(particle.x, particle.y, particle.size * grow, color);
            }
            ParticleKind::Spark => {
                let outer = particle.size * (0.75 + 0.45 * life_ratio);
                let points = star_points(
                    particle.x,
                    particle.y,
                    outer,
                    outer * 0.28,
                    4,
                    particle.rotation,
                );
                p.polygon(&points, color);
            }
            ParticleKind::Feather => {
                let points = ellipse_points(
                    particle.x,
                    particle.y,
                    particle.size * 1.5,
                    particle.size * 0.64,
                    particle.rotation,
                    14,
                );
                p.polygon(&points, color);
                let tip = ellipse_points(
                    particle.x,
                    particle.y,
                    particle.size * 0.95,
                    particle.size * 0.25,
                    particle.rotation,
                    10,
                );
                p.polygon(&tip, rgb(0xFFF7D9).alpha(alpha * 0.5));
            }
        }
    }
}

fn draw_confetti(p: &mut Painter, scene: &Scene) {
    for piece in &scene.confetti {
        let alpha = (1.0 - (piece.age / 6.0)).clamp(0.0, 1.0);
        draw_confetti_piece(p, piece, piece.color.alpha(alpha));
    }
}

fn draw_confetti_piece(p: &mut Painter, piece: &Confetti, color: Rgba) {
    let (sin, cos) = piece.rotation.sin_cos();
    let half_w = piece.width * 0.5;
    let half_h = piece.height * 0.5;
    let corners = [
        (-half_w, -half_h),
        (half_w, -half_h),
        (half_w, half_h),
        (-half_w, half_h),
    ];
    let points: Vec<(f32, f32)> = corners
        .iter()
        .map(|&(x, y)| (piece.x + x * cos - y * sin, piece.y + x * sin + y * cos))
        .collect();
    p.polygon(&points, color);
}

fn draw_menu(p: &mut Painter, scene: &Scene) {
    let t = scene.clock;
    draw_top_icons(p, scene);
    draw_best_pill(p, 18.0, 18.0, 122.0, 36.0, scene.best);
    if scene.autopilot {
        draw_demo_badge(p, 34.0);
    }

    p.rounded(148.0, 24.0, 184.0, 24.0, 12.0, rgb(0x0B3641).alpha(0.34));
    p.text(
        "A SUNNY LITTLE ARCADE",
        240.0,
        36.2,
        9.8,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(0xFFF5DB).alpha(0.92),
        Anchor::Center,
    );

    let sparkle_color = rgb(0xFFF3C4);
    draw_sparkle(
        p,
        72.0,
        118.0,
        7.0,
        (t * 1.8).sin() * 0.4,
        sparkle_color.alpha(0.9),
    );
    draw_sparkle(
        p,
        410.0,
        102.0,
        5.5,
        0.4 + (t * 1.5 + 1.0).sin() * 0.35,
        rgb(0xFFD55D).alpha(0.92),
    );
    draw_sparkle(
        p,
        416.0,
        208.0,
        7.5,
        0.2 + (t * 1.7 + 2.0).sin() * 0.35,
        sparkle_color.alpha(0.86),
    );
    draw_sparkle(
        p,
        68.0,
        224.0,
        4.8,
        (t * 1.9 + 0.5).sin() * 0.4,
        rgb(0xFFD55D).alpha(0.8),
    );

    p.display_text(
        "FLAPPY",
        238.0,
        123.0,
        98.0,
        rgb(0xFFF6DE),
        rgb(0x103A45),
        5.6,
        6.4,
        Anchor::Center,
    );
    p.display_text(
        "BIRD",
        246.0,
        194.0,
        68.0,
        rgb(0xFFD044),
        rgb(0x103A45),
        5.0,
        5.4,
        Anchor::Center,
    );

    let hero_x = 240.0;
    let hero_y = 354.0 + (t * 2.05).sin() * 6.0;
    p.circle(hero_x, hero_y, 112.0, rgb(0xFFF1B8).alpha(0.07));
    p.circle(hero_x, hero_y, 94.0, rgb(0xFFEFAF).alpha(0.095));
    p.stroke_circle(hero_x, hero_y, 86.0, 1.6, rgb(0xFFF4CE).alpha(0.25));
    for index in 0..18 {
        let angle = index as f32 * TAU / 18.0 + t * 0.26;
        let pulse = ((t * 1.7 + index as f32 * 0.9).sin() + 1.0) * 0.5;
        let x = hero_x + angle.cos() * 95.0;
        let y = hero_y + angle.sin() * 95.0;
        p.circle(
            x,
            y,
            1.4 + pulse * 1.1,
            rgb(0xFFF4CE).alpha(0.24 + pulse * 0.34),
        );
    }
    let hero_wing = 0.05 + (t * 5.2).sin() * 0.82;
    let hero_blink = (t + 0.8) % 4.3 > 4.1;
    draw_bird(
        p,
        hero_x,
        hero_y,
        (t * 2.05 + 0.7).sin() * 0.075,
        1.72,
        hero_wing,
        hero_blink,
        false,
    );
    draw_sparkle(
        p,
        326.0,
        430.0,
        4.6,
        0.3 + (t * 2.0).sin() * 0.3,
        rgb(0xFFF7DD).alpha(0.75),
    );
    draw_sparkle(
        p,
        150.0,
        438.0,
        3.8,
        0.1 + (t * 1.6 + 1.4).sin() * 0.3,
        rgb(0xFFE170).alpha(0.8),
    );

    draw_button(
        p,
        scene,
        Button::Play,
        Some("PLAY"),
        ButtonIcon::Play,
        ButtonKind::Primary,
    );
    draw_menu_hint(p, 598.0);
}

fn draw_demo_badge(p: &mut Painter, y: f32) {
    p.rounded(18.0, y, 96.0, 24.0, 12.0, rgb(0x0B3641).alpha(0.4));
    p.circle(32.0, y + 12.0, 3.2, rgb(0xFFD34F));
    p.text(
        "AUTOPILOT",
        41.0,
        y + 12.3,
        8.6,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(0xFFF5DC),
        Anchor::Left,
    );
}

fn draw_best_pill(p: &mut Painter, x: f32, y: f32, w: f32, h: f32, best: u32) {
    p.rounded(x + 1.0, y + 4.5, w, h, h * 0.5, rgb(0x072A32).alpha(0.22));
    p.panel(x, y, w, h, h * 0.5, rgb(0xFFF4DB), rgb(INK), 2.4);
    let star = star_points(x + 22.0, y + h * 0.5, 7.5, 3.2, 5, -PI * 0.5);
    p.polygon(&star, rgb(0xFFC63C));
    p.stroke_path(&star, 1.1, rgb(0x8C5A1F).alpha(0.8), true, None);
    p.text(
        "BEST",
        x + 35.0,
        y + h * 0.5 + 0.2,
        9.0,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(INK).alpha(0.63),
        Anchor::Left,
    );
    p.text(
        &best.to_string(),
        x + w - 13.0,
        y + h * 0.5 + 0.3,
        18.5,
        DISPLAY_FONT,
        FontWeight::NORMAL,
        rgb(INK),
        Anchor::Right,
    );
}

fn draw_menu_hint(p: &mut Painter, y: f32) {
    let label = "or click PLAY";
    let label_width = p.measure(label, 11.5, BODY_FONT, FontWeight::BOLD);
    let key_width = 60.0;
    let gap = 8.0;
    let total = key_width + gap + label_width;
    let start = 240.0 - total * 0.5;
    p.rounded(
        start + 1.0,
        y - 10.0,
        key_width,
        24.0,
        7.0,
        rgb(0x072A32).alpha(0.25),
    );
    p.panel(
        start,
        y - 12.0,
        key_width,
        24.0,
        7.0,
        rgb(0x103B45),
        rgb(0x0A2B33),
        1.8,
    );
    p.text(
        "SPACE",
        start + key_width * 0.5,
        y + 0.2,
        9.4,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(0xFFF4DA),
        Anchor::Center,
    );
    p.text(
        label,
        start + key_width + gap,
        y + 0.4,
        11.5,
        BODY_FONT,
        FontWeight::BOLD,
        rgb(INK).alpha(0.82),
        Anchor::Left,
    );
}

fn draw_playing_hud(p: &mut Painter, scene: &Scene) {
    draw_best_pill(p, 18.0, 18.0, 118.0, 34.0, scene.best);
    if scene.autopilot {
        draw_demo_badge(p, 58.0);
    }
    draw_top_icons(p, scene);

    let pulse = scene.score_pulse.clamp(0.0, 1.0);
    let score_size = 64.0 + 14.0 * pulse.powf(1.45);
    p.display_text(
        &scene.run.score.to_string(),
        240.0,
        61.0 - pulse * 3.0,
        score_size,
        rgb(0xFFF8E2),
        rgb(0x0E3943),
        4.8,
        5.2,
        Anchor::Center,
    );

    if scene.ready {
        let bob = (scene.clock * 2.3).sin() * 3.0;
        p.display_text(
            "GET READY",
            240.0,
            222.0 + bob,
            43.0,
            rgb(0xFFF7DF),
            rgb(0x0E3943),
            4.2,
            4.8,
            Anchor::Center,
        );
    }

    if scene.ready || (scene.play_time < 2.4 && scene.run.state == RunState::Flying) {
        let alpha = if scene.ready || scene.play_time < 1.7 {
            1.0
        } else {
            ((2.4 - scene.play_time) / 0.7).clamp(0.0, 1.0)
        };
        let y = 132.0 - (1.0 - alpha) * 4.0;
        let label = if scene.ready {
            "SPACE / CLICK TO START"
        } else {
            "SPACE / CLICK TO FLAP"
        };
        let width = p.measure(label, 10.4, BODY_FONT, FontWeight::EXTRA_BOLD) + 34.0;
        p.rounded(
            240.0 - width * 0.5,
            y - 16.0,
            width,
            32.0,
            16.0,
            rgb(0x0A3039).alpha(0.38 * alpha),
        );
        p.text(
            label,
            240.0,
            y + 0.2,
            10.4,
            BODY_FONT,
            FontWeight::EXTRA_BOLD,
            rgb(0xFFF6DE).alpha(alpha),
            Anchor::Center,
        );
    }
}

fn draw_top_icons(p: &mut Painter, scene: &Scene) {
    for (button, rect) in ui::buttons(scene.mode, scene.state_time) {
        match button {
            Button::Sound => draw_icon_button(p, scene, button, rect, IconGlyph::Sound),
            Button::Pause => draw_icon_button(p, scene, button, rect, IconGlyph::Pause),
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
enum IconGlyph {
    Sound,
    Pause,
}

fn draw_icon_button(p: &mut Painter, scene: &Scene, button: Button, rect: Rect, glyph: IconGlyph) {
    let hovered = scene.hover == Some(button);
    let pressed = scene.pressed == Some(button);
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y
        + rect.h * 0.5
        + if pressed {
            1.5
        } else if hovered {
            -1.5
        } else {
            0.0
        };
    let radius = 18.0;
    p.circle(
        cx,
        rect.y + rect.h * 0.5 + 3.0,
        radius,
        rgb(0x06272F).alpha(if pressed { 0.12 } else { 0.22 }),
    );
    let fill_alpha = if hovered { 0.78 } else { 0.45 };
    p.circle(cx, cy, radius, rgb(0x0B3641).alpha(fill_alpha));
    p.stroke_circle(
        cx,
        cy,
        radius - 0.7,
        1.3,
        rgb(0xFFF6DD).alpha(if hovered { 0.58 } else { 0.24 }),
    );
    let cream = rgb(0xFFF7E2);
    match glyph {
        IconGlyph::Sound => draw_speaker_icon(p, cx, cy, scene.muted || !scene.sound_ready, cream),
        IconGlyph::Pause => draw_pause_icon(p, cx, cy, cream),
    }
}

fn draw_speaker_icon(p: &mut Painter, cx: f32, cy: f32, muted: bool, color: Rgba) {
    p.rounded(cx - 8.0, cy - 3.0, 5.4, 6.0, 1.4, color);
    p.polygon(
        &[
            (cx - 3.5, cy - 3.2),
            (cx + 2.6, cy - 8.2),
            (cx + 2.6, cy + 8.2),
            (cx - 3.5, cy + 3.2),
        ],
        color,
    );
    if muted {
        p.stroke_path(
            &[(cx + 5.4, cy - 4.0), (cx + 11.2, cy + 4.0)],
            2.0,
            color,
            false,
            None,
        );
        p.stroke_path(
            &[(cx + 11.2, cy - 4.0), (cx + 5.4, cy + 4.0)],
            2.0,
            color,
            false,
            None,
        );
    } else {
        for (radius, alpha) in [(5.6, 0.95), (9.4, 0.78)] {
            let points = arc_points(cx + 1.6, cy, radius, -0.72, 0.72, 10);
            p.stroke_path(&points, 1.9, color.alpha(alpha), false, None);
        }
    }
}

fn draw_pause_icon(p: &mut Painter, cx: f32, cy: f32, color: Rgba) {
    p.rounded(cx - 5.8, cy - 7.2, 4.4, 14.4, 2.2, color);
    p.rounded(cx + 1.4, cy - 7.2, 4.4, 14.4, 2.2, color);
}

fn draw_sparkle(p: &mut Painter, x: f32, y: f32, size: f32, rotation: f32, color: Rgba) {
    let points = star_points(x, y, size, size * 0.22, 4, rotation);
    p.polygon(&points, color);
}

fn draw_pause_overlay(p: &mut Painter, scene: &Scene) {
    p.quad(0.0, 0.0, VIEW_W, VIEW_H, rgb(0x061D26).alpha(0.56));
    let card_x = 58.0;
    let card_y = 202.0;
    let card_w = 364.0;
    let card_h = 322.0;
    p.soft_shadow(card_x, card_y + 4.0, card_w, card_h, 30.0, 22.0, 10.0, 0.32);
    p.panel(
        card_x,
        card_y,
        card_w,
        card_h,
        30.0,
        rgb(CARD_FILL),
        rgb(INK),
        3.2,
    );
    p.stroke_path(
        &[
            (card_x + 28.0, card_y + 15.0),
            (card_x + card_w * 0.5, card_y + 13.0),
            (card_x + card_w - 28.0, card_y + 15.0),
        ],
        1.6,
        rgb(0xFFFFFF).alpha(0.7),
        false,
        None,
    );
    p.display_text(
        "PAUSED",
        240.0,
        252.0,
        49.0,
        rgb(INK),
        rgb(INK),
        0.0,
        0.0,
        Anchor::Center,
    );
    p.text(
        "TAKE A BREATH.",
        240.0,
        292.0,
        10.2,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(INK).alpha(0.55),
        Anchor::Center,
    );
    draw_button(
        p,
        scene,
        Button::Resume,
        Some("RESUME"),
        ButtonIcon::Play,
        ButtonKind::Primary,
    );
    draw_button(
        p,
        scene,
        Button::Restart,
        Some("RESTART"),
        ButtonIcon::Restart,
        ButtonKind::Secondary,
    );
    draw_button(
        p,
        scene,
        Button::Menu,
        Some("MENU"),
        ButtonIcon::Home,
        ButtonKind::Secondary,
    );
    p.text(
        "P or ESC to resume",
        240.0,
        472.0,
        10.4,
        BODY_FONT,
        FontWeight::BOLD,
        rgb(INK).alpha(0.5),
        Anchor::Center,
    );
}

fn draw_game_over_overlay(p: &mut Painter, scene: &Scene) {
    let dim = (scene.state_time / 0.26).clamp(0.0, 1.0) * 0.5;
    p.quad(0.0, 0.0, VIEW_W, VIEW_H, rgb(0x061D26).alpha(dim));
    draw_confetti(p, scene);
    draw_top_icons(p, scene);

    let progress = ((scene.state_time - ui::CARD_DELAY) / ui::CARD_DURATION).clamp(0.0, 1.0);
    if progress <= 0.0 {
        return;
    }
    let slide = (1.0 - ease_out_back(progress)) * 58.0;
    p.with_shift(0.0, slide, |p| draw_game_over_card(p, scene));
}

fn draw_game_over_card(p: &mut Painter, scene: &Scene) {
    let card_x = 56.0;
    let card_y = 166.0;
    let card_w = 368.0;
    let card_h = 414.0;
    p.soft_shadow(card_x, card_y + 5.0, card_w, card_h, 32.0, 24.0, 11.0, 0.34);
    p.panel(
        card_x,
        card_y,
        card_w,
        card_h,
        31.0,
        rgb(CARD_FILL),
        rgb(INK),
        3.2,
    );
    p.stroke_path(
        &[
            (card_x + 30.0, card_y + 15.0),
            (card_x + card_w * 0.5, card_y + 13.0),
            (card_x + card_w - 30.0, card_y + 15.0),
        ],
        1.7,
        rgb(0xFFFFFF).alpha(0.72),
        false,
        None,
    );

    p.display_text(
        "GAME OVER",
        240.0,
        207.0,
        45.0,
        rgb(0xFF7356),
        rgb(INK),
        2.6,
        3.4,
        Anchor::Center,
    );

    if scene.new_best {
        let bounce = (scene.clock * 5.4).sin() * 1.2;
        let y = 247.0 + bounce;
        p.panel(
            180.0,
            y - 12.0,
            120.0,
            24.0,
            12.0,
            rgb(0xFFD34F),
            rgb(INK),
            2.1,
        );
        let star_left = star_points(196.0, y, 5.4, 2.3, 5, -PI * 0.5);
        let star_right = star_points(284.0, y, 5.4, 2.3, 5, -PI * 0.5);
        p.polygon(&star_left, rgb(INK));
        p.polygon(&star_right, rgb(INK));
        p.text(
            "NEW BEST!",
            240.0,
            y + 0.4,
            10.8,
            BODY_FONT,
            FontWeight::EXTRA_BOLD,
            rgb(INK),
            Anchor::Center,
        );
    } else {
        p.text(
            "EVERY FLAP COUNTS",
            240.0,
            247.0,
            10.2,
            BODY_FONT,
            FontWeight::EXTRA_BOLD,
            rgb(INK).alpha(0.52),
            Anchor::Center,
        );
    }

    draw_score_panel(p, scene);
    draw_button(
        p,
        scene,
        Button::Again,
        Some("PLAY AGAIN"),
        ButtonIcon::Restart,
        ButtonKind::Primary,
    );
    draw_button(
        p,
        scene,
        Button::Menu,
        None,
        ButtonIcon::Home,
        ButtonKind::Secondary,
    );
    p.text(
        "ENTER to play again",
        240.0,
        504.0,
        10.4,
        BODY_FONT,
        FontWeight::BOLD,
        rgb(INK).alpha(0.5),
        Anchor::Center,
    );
}

fn draw_score_panel(p: &mut Painter, scene: &Scene) {
    let panel_x = 82.0;
    let panel_y = 272.0;
    let panel_w = 316.0;
    let panel_h = 128.0;
    p.rounded(panel_x, panel_y, panel_w, panel_h, 22.0, rgb(0xE8C48A));
    p.rounded(
        panel_x + 2.0,
        panel_y + 2.0,
        panel_w - 4.0,
        panel_h - 4.0,
        20.0,
        rgb(0xFFEDC9),
    );
    p.rounded(
        panel_x + 14.0,
        panel_y + 5.0,
        panel_w - 28.0,
        3.0,
        1.5,
        rgb(0xFFFFFF).alpha(0.36),
    );

    let tier = MedalTier::for_score(scene.run.score);
    draw_medal(p, 138.0, 321.0, tier);
    p.text(
        tier.label(),
        138.0,
        374.0,
        9.6,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(INK).alpha(0.76),
        Anchor::Center,
    );

    let divider_x = 208.0;
    p.rounded(
        divider_x,
        panel_y + 20.0,
        1.8,
        panel_h - 40.0,
        0.9,
        rgb(0xD9B273).alpha(0.6),
    );

    p.text(
        "SCORE",
        294.0,
        291.0,
        10.2,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(INK).alpha(0.54),
        Anchor::Center,
    );
    let score_text = scene.run.score.to_string();
    let score_size = if scene.run.score >= 100 { 44.0 } else { 54.0 };
    p.display_text(
        &score_text,
        294.0,
        324.0,
        score_size,
        rgb(INK),
        rgb(INK),
        0.0,
        0.0,
        Anchor::Center,
    );
    let best_label = format!("BEST {}", scene.best.max(scene.run.score));
    let best_width = p.measure(&best_label, 11.6, BODY_FONT, FontWeight::EXTRA_BOLD);
    let total = 12.0 + 5.0 + best_width;
    let start = 294.0 - total * 0.5;
    let star = star_points(start + 6.0, 372.0, 6.6, 2.8, 5, -PI * 0.5);
    p.polygon(&star, rgb(0xFFB935));
    p.stroke_path(&star, 1.0, rgb(0x8A591F).alpha(0.65), true, None);
    p.text(
        &best_label,
        start + 17.0,
        372.0,
        11.6,
        BODY_FONT,
        FontWeight::EXTRA_BOLD,
        rgb(INK).alpha(0.78),
        Anchor::Left,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MedalTier {
    Rookie,
    Bronze,
    Silver,
    Gold,
    Diamond,
}

impl MedalTier {
    fn for_score(score: u32) -> Self {
        if score >= 25 {
            Self::Diamond
        } else if score >= 16 {
            Self::Gold
        } else if score >= 8 {
            Self::Silver
        } else if score >= 3 {
            Self::Bronze
        } else {
            Self::Rookie
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Rookie => "ROOKIE",
            Self::Bronze => "BRONZE",
            Self::Silver => "SILVER",
            Self::Gold => "GOLD",
            Self::Diamond => "DIAMOND",
        }
    }

    fn colors(self) -> (u32, u32, u32) {
        match self {
            Self::Rookie => (0xF6A24A, 0xA8612A, 0xFFD68A),
            Self::Bronze => (0xD8925D, 0x8B5432, 0xF8C79D),
            Self::Silver => (0xC7D2DD, 0x7B8B9B, 0xF5FAFD),
            Self::Gold => (0xFFD158, 0xB47D1C, 0xFFF1AE),
            Self::Diamond => (0x76E2E9, 0x2E9CB1, 0xD6FBFF),
        }
    }
}

fn draw_medal(p: &mut Painter, cx: f32, cy: f32, tier: MedalTier) {
    let (base_hex, dark_hex, light_hex) = tier.colors();
    let base = rgb(base_hex);
    let dark = rgb(dark_hex);
    let light = rgb(light_hex);

    let ribbon_left = [
        (cx - 13.0, cy - 39.0),
        (cx + 2.0, cy - 31.0),
        (cx - 4.0, cy - 9.0),
        (cx - 22.0, cy - 23.0),
    ];
    let ribbon_right = [
        (cx + 13.0, cy - 39.0),
        (cx - 2.0, cy - 31.0),
        (cx + 4.0, cy - 9.0),
        (cx + 22.0, cy - 23.0),
    ];
    p.polygon(&ribbon_left, rgb(0xFF7658));
    p.stroke_path(&ribbon_left, 1.7, rgb(INK).alpha(0.62), true, None);
    p.polygon(&ribbon_right, rgb(0xE96148));
    p.stroke_path(&ribbon_right, 1.7, rgb(INK).alpha(0.62), true, None);
    p.polygon(
        &[
            (cx - 13.0, cy - 39.0),
            (cx - 6.0, cy - 35.5),
            (cx - 8.0, cy - 30.0),
            (cx - 16.0, cy - 33.0),
        ],
        rgb(0xFFB18F).alpha(0.5),
    );

    p.circle(cx, cy + 2.5, 28.0, rgb(INK).alpha(0.16));
    p.circle(cx, cy, 29.0, dark);
    p.rounded_gradient(cx - 26.0, cy - 26.0, 52.0, 52.0, 26.0, 135.0, light, base);
    p.stroke_circle(cx, cy, 21.0, 1.5, light.alpha(0.6));
    p.stroke_circle(cx, cy, 25.0, 1.0, dark.alpha(0.45));

    if tier == MedalTier::Diamond {
        let gem = [
            (cx - 10.0, cy - 7.0),
            (cx, cy - 11.0),
            (cx + 10.0, cy - 7.0),
            (cx + 7.0, cy + 4.0),
            (cx, cy + 11.0),
            (cx - 7.0, cy + 4.0),
        ];
        p.polygon(&gem, rgb(0xFFFFFF).alpha(0.9));
        p.stroke_path(&gem, 1.5, dark.alpha(0.65), true, None);
        p.stroke_path(
            &[(cx - 10.0, cy - 7.0), (cx + 10.0, cy - 7.0)],
            1.2,
            dark.alpha(0.45),
            false,
            None,
        );
        p.stroke_path(
            &[(cx - 7.0, cy + 4.0), (cx + 7.0, cy + 4.0)],
            1.2,
            dark.alpha(0.45),
            false,
            None,
        );
    } else {
        let star = star_points(cx, cy, 12.5, 5.4, 5, -PI * 0.5);
        p.polygon(&star, rgb(0xFFFCF0).alpha(0.92));
        p.stroke_path(&star, 1.4, dark.alpha(0.58), true, None);
    }
    p.circle(cx - 14.0, cy - 15.5, 3.2, rgb(0xFFFFFF).alpha(0.56));
}

fn draw_button(
    p: &mut Painter,
    scene: &Scene,
    button: Button,
    label: Option<&str>,
    icon: ButtonIcon,
    kind: ButtonKind,
) {
    let Some(rect) = button_rect(scene, button) else {
        return;
    };
    let hovered = scene.hover == Some(button);
    let pressed = scene.pressed == Some(button);
    let lift = if pressed {
        2.0
    } else if hovered {
        -2.2
    } else {
        0.0
    };
    let x = rect.x;
    let y = rect.y + lift;
    let radius = rect.h * 0.5;
    let ink = rgb(INK);
    let label = label.unwrap_or("");

    match kind {
        ButtonKind::Primary => {
            let shadow_offset = if pressed {
                3.5
            } else if hovered {
                8.0
            } else {
                6.0
            };
            p.rounded(
                x + 2.0,
                rect.y + shadow_offset,
                rect.w - 4.0,
                rect.h,
                radius,
                rgb(0x062A32).alpha(if pressed { 0.17 } else { 0.25 }),
            );
            p.rounded(
                x - 3.0,
                y - 3.0,
                rect.w + 6.0,
                rect.h + 6.0,
                radius + 3.0,
                ink,
            );
            let top = if hovered {
                rgb(0xFFEC8E)
            } else {
                rgb(0xFFE16C)
            };
            let bottom = if hovered {
                rgb(0xFFD253)
            } else {
                rgb(0xFFC43C)
            };
            p.rounded_gradient(x, y, rect.w, rect.h, radius, 180.0, top, bottom);
            p.rounded(
                x + 16.0,
                y + 5.0,
                rect.w - 32.0,
                2.5,
                1.25,
                rgb(0xFFFBE1).alpha(if hovered { 0.7 } else { 0.5 }),
            );
            p.rounded(
                x + 14.0,
                y + rect.h - 8.5,
                rect.w - 28.0,
                3.2,
                1.6,
                rgb(0xB86C1E).alpha(0.2),
            );
            draw_button_content(
                p,
                x + rect.w * 0.5,
                y + rect.h * 0.5 + 0.4,
                label,
                icon,
                ink,
                25.0,
                DISPLAY_FONT,
                FontWeight::NORMAL,
                17.0,
                12.0,
            );
        }
        ButtonKind::Secondary => {
            let shadow_offset = if pressed {
                2.0
            } else if hovered {
                5.0
            } else {
                3.6
            };
            p.rounded(
                x + 1.0,
                rect.y + shadow_offset,
                rect.w - 2.0,
                rect.h,
                radius,
                rgb(0x062A32).alpha(0.18),
            );
            p.rounded(
                x - 2.3,
                y - 2.3,
                rect.w + 4.6,
                rect.h + 4.6,
                radius + 2.3,
                ink,
            );
            let top = if hovered {
                rgb(0xFFFFFF)
            } else {
                rgb(0xFFF9EC)
            };
            let bottom = if hovered {
                rgb(0xFFF4DA)
            } else {
                rgb(0xFFEAC4)
            };
            p.rounded_gradient(x, y, rect.w, rect.h, radius, 180.0, top, bottom);
            p.rounded(
                x + 9.0,
                y + 4.0,
                rect.w - 18.0,
                2.0,
                1.0,
                rgb(0xFFFFFF).alpha(0.7),
            );
            draw_button_content(
                p,
                x + rect.w * 0.5,
                y + rect.h * 0.5 + 0.4,
                label,
                icon,
                ink,
                15.0,
                BODY_FONT,
                FontWeight::EXTRA_BOLD,
                14.0,
                8.0,
            );
        }
    }
}

fn draw_button_content(
    p: &mut Painter,
    center_x: f32,
    center_y: f32,
    label: &str,
    icon: ButtonIcon,
    color: Rgba,
    text_size: f32,
    family: &str,
    weight: FontWeight,
    icon_size: f32,
    gap: f32,
) {
    let text_width = if label.is_empty() {
        0.0
    } else {
        p.measure(label, text_size, family, weight)
    };
    let icon_width = if icon == ButtonIcon::None {
        0.0
    } else {
        icon_size
    };
    let actual_gap = if text_width > 0.0 && icon_width > 0.0 {
        gap
    } else {
        0.0
    };
    let total = icon_width + actual_gap + text_width;
    let mut cursor = center_x - total * 0.5;
    if icon != ButtonIcon::None {
        draw_button_icon(
            p,
            icon,
            cursor + icon_width * 0.5,
            center_y,
            icon_size,
            color,
        );
        cursor += icon_width + actual_gap;
    }
    if !label.is_empty() {
        p.text(
            label,
            cursor,
            center_y,
            text_size,
            family,
            weight,
            color,
            Anchor::Left,
        );
    }
}

fn button_rect(scene: &Scene, button: Button) -> Option<Rect> {
    if scene.mode == Mode::GameOver {
        if button == Button::Again {
            return Some(ui::AGAIN_RECT);
        }
        if button == Button::Menu {
            return Some(ui::AGAIN_MENU_RECT);
        }
    }
    ui::buttons(scene.mode, scene.state_time)
        .into_iter()
        .find_map(|(candidate, rect)| (candidate == button).then_some(rect))
}

fn draw_button_icon(p: &mut Painter, icon: ButtonIcon, cx: f32, cy: f32, size: f32, color: Rgba) {
    let s = size;
    match icon {
        ButtonIcon::None => {}
        ButtonIcon::Play => {
            p.polygon(
                &[
                    (cx - s * 0.3, cy - s * 0.46),
                    (cx - s * 0.3, cy + s * 0.46),
                    (cx + s * 0.5, cy),
                ],
                color,
            );
        }
        ButtonIcon::Restart => {
            let points = arc_points(cx, cy, s * 0.39, -PI * 0.95, PI * 0.72, 18);
            p.stroke_path(&points, 2.2, color, false, None);
            let end_x = cx + (PI * 0.72).cos() * s * 0.39;
            let end_y = cy + (PI * 0.72).sin() * s * 0.39;
            p.polygon(
                &[
                    (end_x + s * 0.1, end_y - s * 0.38),
                    (end_x + s * 0.32, end_y + s * 0.12),
                    (end_x - s * 0.2, end_y + s * 0.07),
                ],
                color,
            );
        }
        ButtonIcon::Home => {
            let roof = [
                (cx - s * 0.52, cy - s * 0.02),
                (cx, cy - s * 0.5),
                (cx + s * 0.52, cy - s * 0.02),
            ];
            p.stroke_path(&roof, 2.2, color, false, None);
            let walls = [
                (cx - s * 0.38, cy - s * 0.08),
                (cx - s * 0.38, cy + s * 0.48),
                (cx + s * 0.38, cy + s * 0.48),
                (cx + s * 0.38, cy - s * 0.08),
            ];
            p.stroke_path(&walls, 2.2, color, false, None);
            p.rounded(
                cx - s * 0.12,
                cy + s * 0.13,
                s * 0.24,
                s * 0.35,
                s * 0.05,
                color,
            );
        }
    }
}

fn ellipse_points(
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    rotation: f32,
    segments: u32,
) -> Vec<(f32, f32)> {
    let (sin, cos) = rotation.sin_cos();
    let mut points = Vec::with_capacity(segments as usize);
    for index in 0..segments {
        let angle = index as f32 * TAU / segments as f32;
        let x = angle.cos() * rx;
        let y = angle.sin() * ry;
        points.push((cx + x * cos - y * sin, cy + x * sin + y * cos));
    }
    points
}

fn posed_ellipse(
    pose: Pose,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    rotation: f32,
    segments: u32,
) -> Vec<(f32, f32)> {
    ellipse_points(cx, cy, rx, ry, rotation, segments)
        .into_iter()
        .map(|(x, y)| pose.point(x, y))
        .collect()
}

fn circle_points(cx: f32, cy: f32, radius: f32, segments: u32) -> Vec<(f32, f32)> {
    ellipse_points(cx, cy, radius, radius, 0.0, segments)
}

fn star_points(
    cx: f32,
    cy: f32,
    outer: f32,
    inner: f32,
    points: u32,
    rotation: f32,
) -> Vec<(f32, f32)> {
    let mut result = Vec::with_capacity((points * 2) as usize);
    for index in 0..points * 2 {
        let angle = rotation + index as f32 * PI / points as f32;
        let radius = if index % 2 == 0 { outer } else { inner };
        result.push((cx + angle.cos() * radius, cy + angle.sin() * radius));
    }
    result
}

fn arc_points(
    cx: f32,
    cy: f32,
    radius: f32,
    start: f32,
    end: f32,
    segments: u32,
) -> Vec<(f32, f32)> {
    let mut points = Vec::with_capacity(segments as usize + 1);
    for index in 0..=segments {
        let amount = index as f32 / segments as f32;
        let angle = lerp(start, end, amount);
        points.push((cx + angle.cos() * radius, cy + angle.sin() * radius));
    }
    points
}

fn wrap(value: f32, min: f32, span: f32) -> f32 {
    min + (value - min).rem_euclid(span)
}

fn ease_out_cubic(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    1.0 - (1.0 - amount).powi(3)
}

fn ease_in_out(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    if amount < 0.5 {
        2.0 * amount * amount
    } else {
        1.0 - (-2.0 * amount + 2.0).powi(2) * 0.5
    }
}

fn ease_out_back(value: f32) -> f32 {
    let amount = value.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (amount - 1.0).powi(3) + c1 * (amount - 1.0).powi(2)
}
