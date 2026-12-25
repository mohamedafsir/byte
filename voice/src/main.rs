//! Byte's voice: a small helper that Byte starts when it wants to talk and closes afterwards, so the
//! memory a voice needs is only used while Byte is chatty.
//!
//! Byte writes one line per remark to stdin: `pitch<TAB>volume<TAB>text`. An empty text only gets
//! the voice ready. A new line replaces the one being spoken. The helper answers `busy` and `done`
//! on stdout, and leaves when Byte closes stdin.
//!
//! `Byte-voice --wav out.wav 1.1 "Hello"` writes a file instead, `--sounds "Hello"` prints the sounds,
//! and `--times "Hello"` tells how long each step takes.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod words;

use misaki_rs::{G2P, Language};
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    sync::mpsc,
    time::Duration,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

const VOCAB: &[u8] = include_bytes!("../model/vocab.json");
const RATE: f32 = 24_000.0;
const END: i32 = 10;

struct Speaker {
    vocab: HashMap<String, i32>,
    g2p: G2P,
    serena: model::Serena,
}

impl Speaker {
    fn new() -> Res<Self> {
        // The dictionary and the model get ready side by side.
        let words = std::thread::spawn(|| G2P::with_fallback(Language::EnglishUS, Some(Box::new(words::Guess))));
        let serena = model::Serena::new()?;
        Ok(Self { vocab: serde_json::from_slice(VOCAB)?, g2p: words.join().map_err(|_| "no dictionary")?, serena })
    }

    fn sounds(&self, text: &str) -> Res<String> {
        Ok(self.g2p.g2p(&words::speakable(text)).map_err(|e| format!("{e:?}"))?.0)
    }

    /// Speaks into a WAV file in memory. None if there is nothing to say out loud.
    fn speak(&self, text: &str, pitch: f32, volume: f32) -> Res<Option<Vec<u8>>> {
        let sounds = self.sounds(text)?;
        if !sounds.chars().any(char::is_alphabetic) {
            return Ok(None);
        }
        let mut ids = vec![0];
        ids.extend(sounds.chars().filter_map(|c| self.vocab.get(c.encode_utf8(&mut [0; 4]) as &str)));
        ids.truncate(500);
        ids.extend([END, 0]);
        // A higher pitch is made by playing faster, so the words are spoken slower first.
        let (wave, lengths) = self.serena.run(ids, 0.94 / pitch)?;
        // The last sound is only a stop mark: cut the noise it leaves.
        let frame = wave.len() / lengths.iter().sum::<i32>().max(1) as usize;
        let extra = (lengths.last().copied().unwrap_or(1) - 1).max(0) as usize * frame;
        Ok(Some(wav(&wave[..wave.len().saturating_sub(extra)], (RATE * pitch) as u32, volume)))
    }
}

/// Evens out the loudness, fades the ends so they don't click, and adds the file header.
fn wav(wave: &[f32], rate: u32, volume: f32) -> Vec<u8> {
    let peak = wave.iter().fold(0.05f32, |m, v| m.max(v.abs()));
    let fade = rate as usize / 200;
    // Silence around it: some speakers miss the first moment, or run a little behind at the end.
    let (before, after) = (rate as usize / 25, rate as usize / 3);
    let size = (before + wave.len() + after) as u32 * 2;
    let mut f = Vec::with_capacity(44 + size as usize);
    f.extend(b"RIFF");
    f.extend((36 + size).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend([1, 0, 1, 0]); // plain samples, one channel
    f.extend(rate.to_le_bytes());
    f.extend((rate * 2).to_le_bytes());
    f.extend([2, 0, 16, 0]); // 16 bits
    f.extend(b"data");
    f.extend(size.to_le_bytes());
    f.resize(f.len() + before * 2, 0);
    for (i, v) in wave.iter().enumerate() {
        let edge = (i.min(wave.len() - 1 - i) as f32 / fade as f32).min(1.0);
        f.extend(((v / peak * 0.9 * volume * edge * 32767.0) as i16).to_le_bytes());
    }
    f.resize(f.len() + after * 2, 0);
    f
}

/// Plays without waiting. The sound must stay in memory until it ends or `hush` is called.
fn play(sound: &[u8]) -> bool {
    unsafe { PlaySoundW(sound.as_ptr().cast(), std::ptr::null_mut(), SND_ASYNC | SND_MEMORY | SND_NODEFAULT) != 0 }
}

fn hush() {
    unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
}

fn seconds(sound: &[u8]) -> f32 {
    let rate = u32::from_le_bytes([sound[24], sound[25], sound[26], sound[27]]);
    (sound.len() - 44) as f32 / 2.0 / rate as f32
}

fn tell(what: &str) {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{what}").and_then(|()| out.flush());
}

fn parse(line: &str) -> Option<(f32, f32, &str)> {
    let mut parts = line.splitn(3, '\t');
    let pitch: f32 = parts.next()?.parse().ok()?;
    let volume: f32 = parts.next()?.parse().ok()?;
    Some((pitch.clamp(0.8, 1.5), volume.clamp(0.0, 1.0), parts.next()?.trim()))
}

fn main() -> Res<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--sounds", ref texts @ ..] => {
            let s = Speaker::new()?;
            for t in texts {
                tell(&format!("{t}\n   {}\n   {}", words::speakable(t), s.sounds(t)?));
            }
            return Ok(());
        }
        ["--times", text] => {
            let t = std::time::Instant::now();
            let s = Speaker::new()?;
            let ready = t.elapsed();
            let sound = s.speak(text, 1.1, 0.2)?.ok_or("nothing to say")?;
            let spoken = t.elapsed();
            play(&sound);
            tell(&format!("ready {ready:.2?}, spoken {:.2?}, speakers {:.2?}", spoken - ready, t.elapsed() - spoken));
            std::thread::sleep(Duration::from_secs_f32(seconds(&sound)));
            return Ok(());
        }
        ["--wav", file, pitch, text] => {
            let sound = Speaker::new()?.speak(text, pitch.parse()?, 1.0)?.ok_or("nothing to say")?;
            return Ok(std::fs::write(file, sound)?);
        }
        _ => {}
    }

    let (send, lines) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    // Opening the speakers takes a moment too: do it at the same time, with a bit of silence.
    let speakers = std::thread::spawn(|| {
        let silence = wav(&[0.0; 240], 24_000, 0.0);
        unsafe { PlaySoundW(silence.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_NODEFAULT) };
    });
    let speaker = Speaker::new()?;
    let _ = speakers.join();
    let mut playing: Option<Vec<u8>> = None;
    loop {
        let next = match &playing {
            Some(sound) => lines.recv_timeout(Duration::from_secs_f32(seconds(sound) + 0.1)),
            None => lines.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
        };
        let mut line = match next {
            Ok(line) => line,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                hush();
                playing = None;
                tell("done");
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break, // Byte is gone
        };
        // Only the newest remark matters.
        while let Ok(newer) = lines.try_recv() {
            line = newer;
        }
        let Some((pitch, volume, text)) = parse(&line).filter(|p| !p.2.is_empty()) else {
            continue;
        };
        hush();
        playing = None;
        if let Ok(Some(sound)) = speaker.speak(text, pitch, volume) {
            if play(&sound) {
                playing = Some(sound);
                tell("busy");
                continue;
            }
        }
        tell("done");
    }
    hush();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_byte_sends() {
        assert_eq!(parse("1.1\t0.5\tHi\tthere"), Some((1.1, 0.5, "Hi\tthere")));
        assert_eq!(parse("9\t7\t"), Some((1.5, 1.0, "")));
        assert_eq!(parse("hello"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn sound_files_are_whole() {
        let f = wav(&vec![0.5; 24_000], 24_000, 1.0);
        let (before, after) = (960, 8_000);
        assert_eq!(f.len(), 44 + (before + 24_000 + after) * 2);
        assert_eq!(f.len() as u32 - 8, u32::from_le_bytes([f[4], f[5], f[6], f[7]]));
        assert!((seconds(&f) - 1.373).abs() < 0.001);
        let at = |i: usize| i16::from_le_bytes([f[44 + i * 2], f[45 + i * 2]]);
        assert_eq!((at(0), at(before), at(before + 23_999), at(before + 24_000 + after - 1)), (0, 0, 0, 0));
        assert_eq!(at(before + 12_000), (0.9 * 32767.0) as i16);
        assert!(at(before + 23_800) > 20_000, "the end must not be cut");
    }

    #[test]
    fn every_sound_is_known_to_the_voice() {
        let s = Speaker::new().unwrap();
        for text in words::SAMPLES {
            let sounds = s.sounds(text).unwrap();
            let odd: String = sounds.chars().filter(|c| !s.vocab.contains_key(&c.to_string())).collect();
            assert!(odd.is_empty(), "{text}: {sounds} has {odd}");
        }
    }
}
