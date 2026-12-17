use crate::game::{VIEW_H, VIEW_W};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Menu,
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Play,
    Again,
    Resume,
    Restart,
    Menu,
    Sound,
    Pause,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

pub const CARD_DELAY: f32 = 0.30;
pub const CARD_DURATION: f32 = 0.42;
pub const GAME_OVER_READY: f32 = CARD_DELAY + CARD_DURATION;
pub const SOUND_RECT: Rect = Rect::new(422.0, 16.0, 36.0, 36.0);
pub const PAUSE_RECT: Rect = Rect::new(378.0, 16.0, 36.0, 36.0);
pub const PLAY_RECT: Rect = Rect::new(116.0, 514.0, 248.0, 62.0);
pub const RESUME_RECT: Rect = Rect::new(102.0, 320.0, 276.0, 58.0);
pub const RESTART_RECT: Rect = Rect::new(102.0, 396.0, 132.0, 46.0);
pub const PAUSE_MENU_RECT: Rect = Rect::new(246.0, 396.0, 132.0, 46.0);
pub const AGAIN_RECT: Rect = Rect::new(82.0, 422.0, 244.0, 58.0);
pub const AGAIN_MENU_RECT: Rect = Rect::new(336.0, 422.0, 60.0, 58.0);

pub fn buttons(mode: Mode, state_time: f32) -> Vec<(Button, Rect)> {
    match mode {
        Mode::Menu => vec![(Button::Play, PLAY_RECT), (Button::Sound, SOUND_RECT)],
        Mode::Playing => vec![(Button::Pause, PAUSE_RECT), (Button::Sound, SOUND_RECT)],
        Mode::Paused => vec![
            (Button::Resume, RESUME_RECT),
            (Button::Restart, RESTART_RECT),
            (Button::Menu, PAUSE_MENU_RECT),
        ],
        Mode::GameOver => {
            let mut items = vec![(Button::Sound, SOUND_RECT)];
            if state_time >= GAME_OVER_READY {
                items.push((Button::Again, AGAIN_RECT));
                items.push((Button::Menu, AGAIN_MENU_RECT));
            }
            items
        }
    }
}

pub fn button_at(mode: Mode, state_time: f32, x: f32, y: f32) -> Option<Button> {
    buttons(mode, state_time)
        .into_iter()
        .find_map(|(button, rect)| rect.contains(x, y).then_some(button))
}

pub fn scene_transform(width: f32, height: f32) -> (f32, f32, f32) {
    let scale = (width / VIEW_W).min(height / VIEW_H).max(0.01);
    let ox = (width - VIEW_W * scale) * 0.5;
    let oy = (height - VIEW_H * scale) * 0.5;
    (ox, oy, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_do_not_overlap_each_other() {
        for (mode, time) in [
            (Mode::Menu, 0.0),
            (Mode::Playing, 1.0),
            (Mode::Paused, 1.0),
            (Mode::GameOver, 2.0),
        ] {
            let list = buttons(mode, time);
            for (index, (_, first)) in list.iter().enumerate() {
                for (_, second) in list.iter().skip(index + 1) {
                    let separated = first.x + first.w <= second.x
                        || second.x + second.w <= first.x
                        || first.y + first.h <= second.y
                        || second.y + second.h <= first.y;
                    assert!(separated, "{:?} {:?} overlap", mode, list);
                }
            }
        }
    }

    #[test]
    fn game_over_buttons_wait_for_the_card() {
        assert!(button_at(Mode::GameOver, 0.1, 200.0, 450.0).is_none());
        assert_eq!(
            button_at(Mode::GameOver, GAME_OVER_READY + 0.01, 200.0, 450.0),
            Some(Button::Again)
        );
    }

    #[test]
    fn scene_transform_fits_and_centers() {
        let (ox, oy, scale) = scene_transform(960.0, 1520.0);
        assert_eq!(scale, 2.0);
        assert_eq!(ox, 0.0);
        assert_eq!(oy, 0.0);
        let (ox, _, scale) = scene_transform(1000.0, 760.0);
        assert_eq!(scale, 1.0);
        assert_eq!(ox, 260.0);
    }
}
