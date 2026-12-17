use std::f32::consts::TAU;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use rodio::OutputStreamBuilder;
use rodio::buffer::SamplesBuffer;

const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Flap,
    Score,
    Crash,
    Land,
    Start,
    Button,
    Pause,
    Best,
}

pub struct Audio {
    sender: Option<Sender<Sound>>,
    available: bool,
}

impl Audio {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        let (ready_sender, ready_receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("flappy-audio".into())
            .spawn(move || audio_thread(receiver, ready_sender));
        let available = spawned.is_ok()
            && ready_receiver
                .recv_timeout(Duration::from_millis(1400))
                .unwrap_or(false);
        Self {
            sender: available.then_some(sender),
            available,
        }
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn play(&self, sound: Sound) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(sound);
        }
    }
}

fn audio_thread(receiver: Receiver<Sound>, ready_sender: Sender<bool>) {
    let stream = match OutputStreamBuilder::open_default_stream() {
        Ok(mut stream) => {
            stream.log_on_drop(false);
            stream
        }
        Err(error) => {
            let _ = ready_sender.send(false);
            eprintln!("audio output unavailable: {error}");
            return;
        }
    };
    let _ = ready_sender.send(true);
    while let Ok(sound) = receiver.recv() {
        let samples = synthesize(sound);
        stream
            .mixer()
            .add(SamplesBuffer::new(1, SAMPLE_RATE, samples));
    }
}

fn synthesize(sound: Sound) -> Vec<f32> {
    match sound {
        Sound::Flap => {
            let mut out = vec![0.0; frames(0.1)];
            add_note(
                &mut out,
                0.0,
                0.09,
                420.0,
                830.0,
                0.26,
                &[(1.0, 0.8), (2.0, 0.34), (3.0, 0.1)],
                0.003,
                1.9,
            );
            finish(out)
        }
        Sound::Score => {
            let mut out = vec![0.0; frames(0.29)];
            let bell = [(1.0, 1.0), (2.0, 0.24), (3.0, 0.07), (4.2, 0.035)];
            add_note(&mut out, 0.0, 0.13, 987.77, 987.77, 0.22, &bell, 0.004, 2.1);
            add_note(
                &mut out, 0.075, 0.19, 1318.51, 1318.51, 0.24, &bell, 0.004, 2.3,
            );
            add_note(
                &mut out, 0.125, 0.13, 1975.53, 1975.53, 0.055, &bell, 0.004, 2.6,
            );
            finish(out)
        }
        Sound::Crash => {
            let mut out = vec![0.0; frames(0.34)];
            add_note(
                &mut out,
                0.0,
                0.29,
                165.0,
                52.0,
                0.42,
                &[(1.0, 1.0), (2.0, 0.24), (3.0, 0.1)],
                0.005,
                1.7,
            );
            add_noise(&mut out, 0.0, 0.18, 0.16, 3.2, 0x51F15EED);
            add_note(
                &mut out,
                0.015,
                0.13,
                520.0,
                170.0,
                0.095,
                &[(1.0, 1.0), (2.0, 0.15)],
                0.004,
                1.8,
            );
            finish(out)
        }
        Sound::Land => {
            let mut out = vec![0.0; frames(0.17)];
            add_note(
                &mut out,
                0.0,
                0.14,
                130.0,
                58.0,
                0.27,
                &[(1.0, 1.0), (2.0, 0.18)],
                0.004,
                2.2,
            );
            add_noise(&mut out, 0.0, 0.06, 0.07, 3.4, 0x1234_5678);
            finish(out)
        }
        Sound::Start => {
            let mut out = vec![0.0; frames(0.46)];
            let bell = [(1.0, 1.0), (2.0, 0.2), (3.0, 0.06)];
            for (index, (start, frequency)) in [
                (0.0, 523.25),
                (0.065, 659.25),
                (0.13, 783.99),
                (0.2, 1046.5),
            ]
            .into_iter()
            .enumerate()
            {
                add_note(
                    &mut out,
                    start,
                    0.23,
                    frequency,
                    frequency,
                    0.16 - index as f32 * 0.012,
                    &bell,
                    0.004,
                    2.0,
                );
            }
            finish(out)
        }
        Sound::Button => {
            let mut out = vec![0.0; frames(0.075)];
            add_note(
                &mut out,
                0.0,
                0.06,
                760.0,
                900.0,
                0.12,
                &[(1.0, 1.0), (2.0, 0.16)],
                0.003,
                2.3,
            );
            finish(out)
        }
        Sound::Pause => {
            let mut out = vec![0.0; frames(0.26)];
            let bell = [(1.0, 1.0), (2.0, 0.14)];
            add_note(&mut out, 0.0, 0.1, 783.99, 783.99, 0.13, &bell, 0.004, 2.2);
            add_note(
                &mut out, 0.085, 0.15, 587.33, 587.33, 0.13, &bell, 0.004, 2.2,
            );
            finish(out)
        }
        Sound::Best => {
            let mut out = vec![0.0; frames(0.86)];
            let bell = [(1.0, 1.0), (2.0, 0.23), (3.0, 0.07), (4.1, 0.03)];
            let notes = [
                (0.0, 523.25, 0.25),
                (0.085, 659.25, 0.26),
                (0.17, 783.99, 0.27),
                (0.255, 1046.5, 0.29),
                (0.34, 1318.51, 0.3),
                (0.45, 1567.98, 0.36),
            ];
            for (index, (start, frequency, length)) in notes.into_iter().enumerate() {
                add_note(
                    &mut out,
                    start,
                    length,
                    frequency,
                    frequency,
                    if index == notes.len() - 1 {
                        0.17
                    } else {
                        0.145
                    },
                    &bell,
                    0.004,
                    2.0,
                );
            }
            add_note(
                &mut out, 0.34, 0.48, 2093.0, 2093.0, 0.045, &bell, 0.006, 2.5,
            );
            finish(out)
        }
    }
}

fn frames(duration: f32) -> usize {
    (duration * SAMPLE_RATE as f32).round() as usize
}

#[allow(clippy::too_many_arguments)]
fn add_note(
    out: &mut [f32],
    start: f32,
    duration: f32,
    start_frequency: f32,
    end_frequency: f32,
    amplitude: f32,
    harmonics: &[(f32, f32)],
    attack: f32,
    decay_power: f32,
) {
    let start_index = (start * SAMPLE_RATE as f32).round() as usize;
    let length = frames(duration);
    if start_index >= out.len() || length == 0 {
        return;
    }
    let usable = length.min(out.len() - start_index);
    let mut phase = 0.0_f32;
    for index in 0..usable {
        let amount = index as f32 / length as f32;
        let frequency = start_frequency + (end_frequency - start_frequency) * amount;
        phase += frequency * TAU / SAMPLE_RATE as f32;
        let attack_env = (index as f32 / (attack * SAMPLE_RATE as f32).max(1.0)).clamp(0.0, 1.0);
        let decay_env = (1.0 - amount).max(0.0).powf(decay_power);
        let mut value = 0.0_f32;
        for &(ratio, level) in harmonics {
            value += (phase * ratio).sin() * level;
        }
        out[start_index + index] += value * amplitude * attack_env * decay_env;
    }
}

fn add_noise(
    out: &mut [f32],
    start: f32,
    duration: f32,
    amplitude: f32,
    decay_power: f32,
    seed: u32,
) {
    let start_index = (start * SAMPLE_RATE as f32).round() as usize;
    let length = frames(duration);
    if start_index >= out.len() || length == 0 {
        return;
    }
    let usable = length.min(out.len() - start_index);
    let mut state = seed;
    let mut smoothed = 0.0_f32;
    for index in 0..usable {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let raw = ((state >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
        smoothed = smoothed * 0.55 + raw * 0.45;
        let amount = index as f32 / length as f32;
        let envelope = (1.0 - amount).max(0.0).powf(decay_power);
        let attack = (index as f32 / (0.002 * SAMPLE_RATE as f32).max(1.0)).clamp(0.0, 1.0);
        out[start_index + index] += smoothed * amplitude * envelope * attack;
    }
}

fn finish(mut samples: Vec<f32>) -> Vec<f32> {
    let peak = samples
        .iter()
        .fold(0.0_f32, |current, sample| current.max(sample.abs()));
    if peak > 0.88 {
        let scale = 0.88 / peak;
        for sample in &mut samples {
            *sample *= scale;
        }
    }
    for sample in &mut samples {
        *sample = sample.clamp(-1.0, 1.0);
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_produces_clean_bounded_audio() {
        for sound in [
            Sound::Flap,
            Sound::Score,
            Sound::Crash,
            Sound::Land,
            Sound::Start,
            Sound::Button,
            Sound::Pause,
            Sound::Best,
        ] {
            let samples = synthesize(sound);
            assert!(samples.len() > 200, "{sound:?} was unexpectedly short");
            let peak = samples
                .iter()
                .fold(0.0_f32, |current, sample| current.max(sample.abs()));
            assert!(peak > 0.02, "{sound:?} was silent");
            assert!(peak <= 1.0, "{sound:?} clipped");
            assert!(samples.iter().all(|sample| sample.is_finite()));
        }
    }

    #[test]
    fn synthesis_is_deterministic() {
        assert_eq!(synthesize(Sound::Score), synthesize(Sound::Score));
        assert_eq!(synthesize(Sound::Crash), synthesize(Sound::Crash));
    }
}
