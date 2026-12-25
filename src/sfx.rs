//! Byte's small sound effects. They are calculated when needed, so there are no sound files, and
//! they have nothing to do with the voice: each works without the other.

use std::f32::consts::TAU;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const RATE: u32 = 32_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    /// Clicked.
    Boop,
    /// Picked up.
    Lift,
    /// Put down.
    Land,
    /// A speech bubble appears.
    Pop,
    /// Something needs attention.
    Chime,
    Sleep,
    Wake,
}

/// One note: when it starts and how long it rings (seconds), the pitch it slides from and to
/// (Hz), and how loud it is.
struct Note(f32, f32, f32, f32, f32);

impl Sound {
    fn notes(self) -> &'static [Note] {
        match self {
            Sound::Boop => &[Note(0.0, 0.13, 420.0, 760.0, 1.0), Note(0.09, 0.16, 1180.0, 1320.0, 0.35)],
            Sound::Lift => &[Note(0.0, 0.24, 340.0, 980.0, 0.8)],
            Sound::Land => &[Note(0.0, 0.14, 380.0, 150.0, 1.0)],
            Sound::Pop => &[Note(0.0, 0.07, 520.0, 900.0, 0.55)],
            Sound::Chime => &[Note(0.0, 0.32, 880.0, 880.0, 0.7), Note(0.15, 0.45, 1174.7, 1174.7, 0.7)],
            Sound::Sleep => &[Note(0.0, 0.3, 659.3, 640.0, 0.6), Note(0.2, 0.3, 523.3, 508.0, 0.55), Note(0.4, 0.5, 392.0, 370.0, 0.5)],
            Sound::Wake => &[Note(0.0, 0.2, 523.3, 523.3, 0.6), Note(0.11, 0.2, 659.3, 659.3, 0.6), Note(0.22, 0.35, 784.0, 800.0, 0.65)],
        }
    }

    /// The sound as a WAV file in memory.
    fn wav(self, volume: f32) -> Vec<u8> {
        let notes = self.notes();
        let length = notes.iter().map(|n| n.0 + n.1).fold(0.0, f32::max) + 0.02;
        let mut wave = vec![0.0f32; (length * RATE as f32) as usize];
        for Note(start, time, from, to, loud) in notes {
            let mut turn = 0.0f32;
            let first = (start * RATE as f32) as usize;
            let count = (time * RATE as f32) as usize;
            for (i, out) in wave[first..].iter_mut().take(count).enumerate() {
                let k = i as f32 / count as f32;
                turn += (from * (to / from).powf(k)) / RATE as f32;
                // A soft start, then it fades away: round like a bubble, never a click.
                let shape = (i as f32 / RATE as f32 / 0.006).min(1.0) * (1.0 - k) * (1.0 - k);
                let tone = (turn * TAU).sin() + 0.22 * (turn * 2.0 * TAU).sin() + 0.06 * (turn * 3.0 * TAU).sin();
                *out += tone * shape * loud;
            }
        }
        let size = wave.len() as u32 * 2;
        let mut f = Vec::with_capacity(44 + size as usize);
        f.extend(b"RIFF");
        f.extend((36 + size).to_le_bytes());
        f.extend(b"WAVEfmt ");
        f.extend(16u32.to_le_bytes());
        f.extend([1, 0, 1, 0]); // plain samples, one channel
        f.extend(RATE.to_le_bytes());
        f.extend((RATE * 2).to_le_bytes());
        f.extend([2, 0, 16, 0]); // 16 bits
        f.extend(b"data");
        f.extend(size.to_le_bytes());
        for v in wave {
            f.extend((((v * 0.55 * volume).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        f
    }
}

/// Plays one effect at a time.
#[derive(Default)]
pub struct Player {
    /// Windows reads the sound from here while it plays.
    playing: Vec<u8>,
}

impl Player {
    pub fn play(&mut self, sound: Sound, volume: f32) {
        self.stop();
        if volume > 0.0 {
            self.playing = sound.wav(volume.min(1.0));
            unsafe { PlaySoundW(self.playing.as_ptr().cast(), std::ptr::null_mut(), SND_ASYNC | SND_MEMORY | SND_NODEFAULT) };
        }
    }

    pub fn stop(&mut self) {
        if !self.playing.is_empty() {
            unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
            self.playing.clear();
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_soft_and_never_too_loud() {
        for s in [Sound::Boop, Sound::Lift, Sound::Land, Sound::Pop, Sound::Chime, Sound::Sleep, Sound::Wake] {
            let f = s.wav(1.0);
            let wave: Vec<i32> = f[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect();
            assert!(wave.len() < RATE as usize, "{s:?} is longer than a second");
            let peak = wave.iter().map(|v| v.abs()).max().unwrap();
            assert!((5_000..32_000).contains(&peak), "{s:?} peaks at {peak}");
            assert!(wave[0].abs() < 50 && wave[wave.len() - 1].abs() < 50, "{s:?} clicks");
            let jump = wave.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
            assert!(jump < 9_000, "{s:?} jumps by {jump}");
        }
    }
}
