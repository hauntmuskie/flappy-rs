#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Flying,
    Crashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathCause {
    Pipe,
    Ground,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameEvent {
    Flap,
    Score,
    Crashed,
    Landed,
}

#[derive(Clone, Debug)]
pub struct Pipe {
    pub x: f32,
    pub gap_top: f32,
    pub gap_bottom: f32,
    pub scored: bool,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub state: RunState,
    pub bird_y: f32,
    pub bird_vy: f32,
    pub rotation: f32,
    pub pipes: Vec<Pipe>,
    pub score: u32,
    pub ground_offset: f32,
    pub elapsed: f32,
    pub death_cause: Option<DeathCause>,
    pub landed: bool,
    pub crash_time: f32,
    rng_state: u32,
    last_gap_center: f32,
}

pub const VIEW_W: f32 = 480.0;
pub const VIEW_H: f32 = 760.0;
pub const GROUND_Y: f32 = 686.0;
pub const BIRD_X: f32 = 124.0;
pub const BIRD_RADIUS: f32 = 12.5;
pub const BIRD_START_Y: f32 = 326.0;
pub const PIPE_WIDTH: f32 = 68.0;
pub const PIPE_CAP_OVERHANG: f32 = 8.0;
pub const PIPE_CAP_HEIGHT: f32 = 30.0;
pub const GRAVITY: f32 = 1680.0;
pub const FLAP_VELOCITY: f32 = -530.0;
pub const MAX_FALL_SPEED: f32 = 780.0;
pub const CEILING_Y: f32 = 10.0;
pub const INITIAL_PIPE_X: f32 = 552.0;
pub const INITIAL_GAP_CENTER: f32 = 350.0;
pub const TOP_PIPE_MIN_HEIGHT: f32 = 110.0;
pub const BOTTOM_PIPE_MIN_HEIGHT: f32 = 104.0;
pub const MAX_DIFFICULTY_SCORE: u32 = 24;
pub const BASE_GAP: f32 = 182.0;
pub const MIN_GAP: f32 = 158.0;
pub const BASE_SPEED: f32 = 176.0;
pub const MAX_SPEED: f32 = 230.0;
pub const BASE_SPACING: f32 = 256.0;
pub const MAX_SPACING: f32 = 284.0;
pub const MAX_STEP: f32 = 1.0 / 120.0;

impl Run {
    pub fn new(seed: u32) -> Self {
        let mut run = Self {
            state: RunState::Flying,
            bird_y: BIRD_START_Y,
            bird_vy: 0.0,
            rotation: 0.0,
            pipes: Vec::with_capacity(4),
            score: 0,
            ground_offset: 0.0,
            elapsed: 0.0,
            death_cause: None,
            landed: false,
            crash_time: 0.0,
            rng_state: if seed == 0 { 0x9e37_79b9 } else { seed },
            last_gap_center: INITIAL_GAP_CENTER,
        };
        let gap = gap_size(0.0);
        let spacing = pipe_spacing(0.0);
        let mut center = INITIAL_GAP_CENTER;
        for index in 0..3 {
            if index > 0 {
                center = run.next_gap_center(center, gap, 0.0);
            }
            run.pipes.push(Pipe {
                x: INITIAL_PIPE_X + index as f32 * spacing,
                gap_top: center - gap * 0.5,
                gap_bottom: center + gap * 0.5,
                scored: false,
            });
        }
        run.last_gap_center = center;
        run
    }

    pub fn flap(&mut self) -> Vec<GameEvent> {
        if self.state != RunState::Flying {
            return Vec::new();
        }
        self.bird_vy = FLAP_VELOCITY;
        vec![GameEvent::Flap]
    }

    pub fn tick(&mut self, dt: f32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let mut remaining = dt.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let step = remaining.min(MAX_STEP);
            self.step(step, &mut events);
            remaining -= step;
        }
        events
    }

    pub fn difficulty(&self) -> f32 {
        difficulty_for_score(self.score)
    }

    fn step(&mut self, dt: f32, events: &mut Vec<GameEvent>) {
        if self.state == RunState::Flying {
            self.elapsed += dt;
            let difficulty = self.difficulty();
            let speed = pipe_speed(difficulty);
            let spacing = pipe_spacing(difficulty);
            let gap = gap_size(difficulty);

            self.ground_offset = (self.ground_offset + speed * dt) % 2400.0;
            self.bird_vy = (self.bird_vy + GRAVITY * dt).min(MAX_FALL_SPEED);
            self.bird_y += self.bird_vy * dt;

            if self.bird_y < CEILING_Y {
                self.bird_y = CEILING_Y;
                self.bird_vy = self.bird_vy.max(0.0);
            }

            let target = flight_rotation(self.bird_vy);
            self.rotation += (target - self.rotation) * (1.0 - (-dt * 11.0).exp());

            for pipe in &mut self.pipes {
                pipe.x -= speed * dt;
            }

            while self
                .pipes
                .last()
                .is_some_and(|pipe| pipe.x < VIEW_W + spacing)
            {
                let new_x = self
                    .pipes
                    .last()
                    .map_or(INITIAL_PIPE_X, |pipe| pipe.x + spacing);
                let center = self.next_gap_center(self.last_gap_center, gap, difficulty);
                self.last_gap_center = center;
                self.pipes.push(Pipe {
                    x: new_x,
                    gap_top: center - gap * 0.5,
                    gap_bottom: center + gap * 0.5,
                    scored: false,
                });
            }

            self.pipes
                .retain(|pipe| pipe.x + PIPE_WIDTH + PIPE_CAP_OVERHANG > -8.0);

            for pipe in &mut self.pipes {
                if !pipe.scored && pipe.x + PIPE_WIDTH < BIRD_X - 2.0 {
                    pipe.scored = true;
                    self.score += 1;
                    events.push(GameEvent::Score);
                }
            }

            if self.bird_y + BIRD_RADIUS >= GROUND_Y {
                self.bird_y = GROUND_Y - BIRD_RADIUS;
                self.bird_vy = 0.0;
                self.state = RunState::Crashed;
                self.death_cause = Some(DeathCause::Ground);
                self.crash_time = self.elapsed;
                self.landed = true;
                self.rotation = self.rotation.max(1.36);
                events.push(GameEvent::Crashed);
                events.push(GameEvent::Landed);
                return;
            }

            for pipe in &self.pipes {
                if circle_hits_rect(
                    BIRD_X,
                    self.bird_y,
                    BIRD_RADIUS,
                    pipe.x + 3.0,
                    -1000.0,
                    PIPE_WIDTH - 6.0,
                    pipe.gap_top - 3.0 + 1000.0,
                ) || circle_hits_rect(
                    BIRD_X,
                    self.bird_y,
                    BIRD_RADIUS,
                    pipe.x + 3.0,
                    pipe.gap_bottom + 3.0,
                    PIPE_WIDTH - 6.0,
                    GROUND_Y - pipe.gap_bottom - 3.0,
                ) {
                    self.state = RunState::Crashed;
                    self.death_cause = Some(DeathCause::Pipe);
                    self.crash_time = self.elapsed;
                    events.push(GameEvent::Crashed);
                    return;
                }
            }
        } else if !self.landed {
            self.elapsed += dt;
            self.bird_vy = (self.bird_vy + GRAVITY * 0.92 * dt).min(MAX_FALL_SPEED);
            self.bird_y += self.bird_vy * dt;
            self.rotation += (1.52 - self.rotation) * (1.0 - (-dt * 10.0).exp());
            if self.bird_y + BIRD_RADIUS >= GROUND_Y {
                self.bird_y = GROUND_Y - BIRD_RADIUS;
                self.bird_vy = 0.0;
                self.landed = true;
                events.push(GameEvent::Landed);
            }
        }
    }

    fn next_gap_center(&mut self, previous: f32, gap: f32, difficulty: f32) -> f32 {
        let min_center = TOP_PIPE_MIN_HEIGHT + gap * 0.5;
        let max_center = GROUND_Y - BOTTOM_PIPE_MIN_HEIGHT - gap * 0.5;
        let spread = lerp(132.0, 112.0, difficulty);
        let offset = (self.next_random() * 2.0 - 1.0) * spread;
        (previous + offset).clamp(min_center, max_center)
    }

    fn next_random(&mut self) -> f32 {
        let mut value = self.rng_state;
        value ^= value << 13;
        value ^= value >> 17;
        value ^= value << 5;
        self.rng_state = value;
        ((value >> 8) as f32) / 16_777_216.0
    }
}

pub fn difficulty_for_score(score: u32) -> f32 {
    (score as f32 / MAX_DIFFICULTY_SCORE as f32).clamp(0.0, 1.0)
}

pub fn gap_size(difficulty: f32) -> f32 {
    lerp(BASE_GAP, MIN_GAP, difficulty.clamp(0.0, 1.0))
}

pub fn pipe_speed(difficulty: f32) -> f32 {
    lerp(BASE_SPEED, MAX_SPEED, difficulty.clamp(0.0, 1.0))
}

pub fn pipe_spacing(difficulty: f32) -> f32 {
    lerp(BASE_SPACING, MAX_SPACING, difficulty.clamp(0.0, 1.0))
}

pub fn flight_rotation(velocity: f32) -> f32 {
    let amount = ((velocity + 140.0) / 760.0).clamp(0.0, 1.0);
    -0.42 + amount * 1.85
}

pub fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount.clamp(0.0, 1.0)
}

fn circle_hits_rect(cx: f32, cy: f32, radius: f32, rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
    if rw <= 0.0 || rh <= 0.0 {
        return false;
    }
    let nearest_x = cx.clamp(rx, rx + rw);
    let nearest_y = cy.clamp(ry, ry + rh);
    let dx = cx - nearest_x;
    let dy = cy - nearest_y;
    dx * dx + dy * dy < radius * radius
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_run(seed: u32) -> Run {
        let mut run = Run::new(seed);
        run.pipes.clear();
        run
    }

    #[test]
    fn new_run_is_ready_with_three_pipes() {
        let run = Run::new(42);
        assert_eq!(run.state, RunState::Flying);
        assert_eq!(run.score, 0);
        assert_eq!(run.bird_y, BIRD_START_Y);
        assert_eq!(run.pipes.len(), 3);
        for pipe in &run.pipes {
            assert!(pipe.gap_top > TOP_PIPE_MIN_HEIGHT);
            assert!(pipe.gap_bottom < GROUND_Y - BOTTOM_PIPE_MIN_HEIGHT);
            assert!(pipe.gap_bottom - pipe.gap_top >= MIN_GAP - 0.01);
        }
    }

    #[test]
    fn flap_only_works_while_flying() {
        let mut run = Run::new(7);
        assert_eq!(run.flap(), vec![GameEvent::Flap]);
        assert_eq!(run.bird_vy, FLAP_VELOCITY);
        run.state = RunState::Crashed;
        run.bird_vy = 100.0;
        assert!(run.flap().is_empty());
        assert_eq!(run.bird_vy, 100.0);
    }

    #[test]
    fn gravity_pulls_the_bird_down() {
        let mut run = open_run(7);
        let before = run.bird_y;
        let events = run.tick(0.1);
        assert!(events.is_empty());
        assert!(run.bird_y > before);
        assert!(run.bird_vy > 0.0);
    }

    #[test]
    fn ceiling_clamps_the_bird_without_crashing() {
        let mut run = open_run(3);
        run.bird_y = CEILING_Y;
        run.bird_vy = -400.0;
        run.tick(0.01);
        assert!((run.bird_y - CEILING_Y).abs() < 0.1);
        assert_eq!(run.state, RunState::Flying);
        assert!(run.bird_vy >= 0.0);
    }

    #[test]
    fn hitting_the_ground_ends_the_run() {
        let mut run = open_run(11);
        run.bird_y = GROUND_Y - 40.0;
        run.bird_vy = 500.0;
        let mut events = Vec::new();
        for _ in 0..12 {
            events.extend(run.tick(0.02));
        }
        assert_eq!(run.state, RunState::Crashed);
        assert_eq!(run.death_cause, Some(DeathCause::Ground));
        assert!(run.landed);
        assert!(events.contains(&GameEvent::Crashed));
        assert!(events.contains(&GameEvent::Landed));
        assert!((run.bird_y - (GROUND_Y - BIRD_RADIUS)).abs() < 0.001);
    }

    #[test]
    fn hitting_a_pipe_ends_the_run_then_the_bird_lands() {
        let mut run = open_run(11);
        run.pipes.push(Pipe {
            x: BIRD_X - 12.0,
            gap_top: 380.0,
            gap_bottom: 560.0,
            scored: false,
        });
        let events = run.tick(0.01);
        assert_eq!(run.state, RunState::Crashed);
        assert_eq!(run.death_cause, Some(DeathCause::Pipe));
        assert!(events.contains(&GameEvent::Crashed));
        assert!(!run.landed);
        for _ in 0..60 {
            run.tick(0.02);
        }
        assert!(run.landed);
    }

    #[test]
    fn a_pipe_scores_exactly_once_when_passed() {
        let mut run = open_run(23);
        run.pipes.push(Pipe {
            x: BIRD_X - PIPE_WIDTH - 4.0,
            gap_top: 0.0,
            gap_bottom: GROUND_Y,
            scored: false,
        });
        let events = run.tick(0.01);
        assert_eq!(events, vec![GameEvent::Score]);
        assert_eq!(run.score, 1);
        run.tick(0.1);
        assert_eq!(run.score, 1);
    }

    #[test]
    fn pipes_stay_inside_playable_vertical_bounds() {
        for seed in 1..80 {
            let mut run = Run::new(seed);
            for _ in 0..900 {
                if run.state == RunState::Crashed {
                    break;
                }
                for pipe in &run.pipes {
                    let gap = pipe.gap_bottom - pipe.gap_top;
                    let min_center = TOP_PIPE_MIN_HEIGHT + gap * 0.5;
                    let max_center = GROUND_Y - BOTTOM_PIPE_MIN_HEIGHT - gap * 0.5;
                    let center = (pipe.gap_top + pipe.gap_bottom) * 0.5;
                    assert!(
                        (MIN_GAP - 0.05..=BASE_GAP + 0.05).contains(&gap),
                        "seed {seed}"
                    );
                    assert!(center >= min_center - 0.05, "seed {seed}");
                    assert!(center <= max_center + 0.05, "seed {seed}");
                }
                if run.bird_y > 380.0 && run.bird_vy > -50.0 {
                    run.flap();
                }
                run.tick(1.0 / 60.0);
            }
        }
    }

    #[test]
    fn difficulty_increases_with_score() {
        assert_eq!(difficulty_for_score(0), 0.0);
        assert_eq!(difficulty_for_score(MAX_DIFFICULTY_SCORE), 1.0);
        assert_eq!(difficulty_for_score(999), 1.0);
        assert!(gap_size(1.0) < gap_size(0.0));
        assert!(pipe_speed(1.0) > pipe_speed(0.0));
        assert!(pipe_spacing(1.0) > pipe_spacing(0.0));
    }

    #[test]
    fn long_flying_session_never_spawns_a_burst() {
        let mut run = open_run(5);
        run.bird_y = 330.0;
        for _ in 0..600 {
            if run.bird_y > 340.0 {
                run.flap();
            }
            run.tick(1.0 / 60.0);
            assert!(run.pipes.len() <= 5);
            if run.state == RunState::Crashed {
                break;
            }
        }
    }
}
