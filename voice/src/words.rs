//! Turns what Byte writes into what it should say, and guesses how unknown words sound.

use misaki_rs::fallback::{Fallback, FallbackError};

/// Program names that people don't say the way they are written.
const NAMES: [(&str, &str); 26] = [
    ("msedge", "Microsoft Edge"),
    ("msedgewebview2", "Edge"),
    ("explorer", "Windows Explorer"),
    ("svchost", "a Windows service"),
    ("dwm", "Windows"),
    ("csrss", "Windows"),
    ("lsass", "Windows security"),
    ("msmpeng", "Windows Defender"),
    ("searchindexer", "Windows Search"),
    ("searchhost", "Windows Search"),
    ("taskmgr", "Task Manager"),
    ("tiworker", "Windows Update"),
    ("system", "Windows"),
    ("memcompression", "Windows"),
    ("code", "V S Code"),
    ("devenv", "Visual Studio"),
    ("winword", "Word"),
    ("powerpnt", "PowerPoint"),
    ("ms-teams", "Teams"),
    ("idman", "Download Manager"),
    ("whatsapp.root", "WhatsApp"),
    ("obs64", "O B S"),
    ("vlc", "V L C"),
    ("acad", "Auto CAD"),
    ("rustc", "Rust"),
    ("py", "Python"),
];

/// Written in capitals because they are spelled out, not because Byte is shouting.
const SPELLED: [&str; 6] = ["CPU", "GPU", "PC", "USB", "VPN", "SSD"];

/// What to say for a line in a speech bubble: no *stage directions*, units and program names in full.
pub fn speakable(text: &str) -> String {
    let mut plain = String::new();
    for (i, part) in text.replace("...", ", ").replace('…', ", ").replace("°C", " degrees").split('*').enumerate() {
        if i % 2 == 0 {
            plain.push_str(part);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for token in plain.split_whitespace() {
        let word = token.trim_matches(|c: char| !c.is_alphanumeric());
        let Some(at) = token.find(word).filter(|_| !word.is_empty()) else {
            // A lone sign such as "," belongs to the word before it.
            if let Some(last) = out.last_mut().filter(|_| [",", "!", "?", "."].contains(&token)) {
                last.push_str(token);
            }
            continue;
        };
        let lower = word.to_lowercase();
        if lower.len() > 1 && lower.chars().all(|c| c == 'z') {
            continue; // snoring
        }
        let after_number = out.last().is_some_and(|w| w.chars().last().is_some_and(|c| c.is_ascii_digit()));
        let said = match lower.as_str() {
            "tb" if after_number => "terabytes".into(),
            "gb" if after_number => "gigabytes".into(),
            "mb" if after_number => "megabytes".into(),
            "kb" if after_number => "kilobytes".into(),
            "psst" => "hey".into(),
            _ => match NAMES.iter().find(|n| n.0 == lower && is_program(word, &out)) {
                Some(name) => name.1.into(),
                None if word.len() > 1 && !SPELLED.contains(&word) && !word.chars().any(char::is_lowercase) => shouted(word),
                None => word.into(),
            },
        };
        // "C:" is a drive.
        let after = token[at + word.len()..].trim_start_matches(if word.len() == 1 { ':' } else { '\0' });
        out.push(format!("{}{said}{after}", &token[..at]));
    }
    out.join(" ")
}

/// "system" and "code" are also ordinary words: Byte puts program names first in a sentence, or
/// after "Phew," and percentages.
fn is_program(word: &str, before: &[String]) -> bool {
    let ordinary = ["system", "code", "explorer", "py"].contains(&word.to_lowercase().as_str());
    !ordinary || before.last().is_none_or(|w| w.ends_with([',', '!', '.', '?']))
}

/// "I'M MELTING" is shouted, not spelled.
fn shouted(word: &str) -> String {
    let lower = word.to_lowercase();
    match lower.strip_prefix("i'") {
        Some(rest) => format!("I'{rest}"),
        None => lower,
    }
}

/// Sounds for words that aren't in the dictionary, mostly names of programs.
pub struct Guess;

impl Fallback for Guess {
    fn phonemize(&self, word: &str) -> Result<String, FallbackError> {
        Ok(guess(word))
    }
}

const LETTERS: [&str; 26] = [
    "ˈA", "bˈi", "sˈi", "dˈi", "ˈi", "ˈɛf", "ʤˈi", "ˈAʧ", "ˈI", "ʤˈA", "kˈA", "ˈɛl", "ˈɛm", "ˈɛn", "ˈO", "pˈi", "kjˈu", "ˈɑɹ", "ˈɛs", "tˈi", "jˈu", "vˈi",
    "dˈʌbᵊljˌu", "ˈɛks", "wˈI", "zˈi",
];

/// Longest first. A vowel sound starts with one of `VOWELS`.
const RULES: [(&str, &str); 62] = [
    ("tion", "ʃən"), ("ight", "It"), ("sch", "sk"), ("tch", "ʧ"), ("igh", "I"), ("ify", "əfI"),
    ("ch", "ʧ"), ("sh", "ʃ"), ("th", "θ"), ("ph", "f"), ("wh", "w"), ("ck", "k"), ("ng", "ŋ"), ("qu", "kw"), ("kn", "n"), ("wr", "ɹ"), ("dg", "ʤ"),
    ("ee", "i"), ("ea", "i"), ("oo", "u"), ("ou", "W"), ("ow", "O"), ("oa", "O"), ("ai", "A"), ("ay", "A"), ("ey", "i"), ("oi", "Y"), ("oy", "Y"), ("au", "ɔ"),
    ("aw", "ɔ"), ("ie", "i"), ("ue", "u"), ("ew", "u"), ("ar", "ɑɹ"), ("or", "ɔɹ"), ("er", "əɹ"), ("ir", "ɜɹ"), ("ur", "ɜɹ"),
    ("a", "æ"), ("b", "b"), ("c", "k"), ("d", "d"), ("e", "ɛ"), ("f", "f"), ("g", "ɡ"), ("h", "h"), ("i", "ɪ"), ("j", "ʤ"), ("k", "k"), ("l", "l"),
    ("m", "m"), ("n", "n"), ("o", "ɑ"), ("p", "p"), ("r", "ɹ"), ("s", "s"), ("t", "t"), ("u", "ʌ"), ("v", "v"), ("w", "w"), ("x", "ks"), ("z", "z"),
];
const VOWELS: &str = "AIOWYiuæɛɪɑʌɔəɜ";

fn guess(word: &str) -> String {
    let word: String = word.to_lowercase().chars().filter(char::is_ascii_alphabetic).collect();
    let vowel = |c: char| "aeiouy".contains(c);
    // Without vowels, or with four consonants in a row, it can only be spelled.
    let crowded = word.split(vowel).any(|run| run.len() > 4);
    if word.len() < 3 || crowded || !word.contains(vowel) {
        return word.bytes().map(|b| LETTERS[(b - b'a') as usize]).collect::<Vec<_>>().join(" ");
    }
    let mut sounds: Vec<&str> = Vec::new();
    let mut rest = word.as_str();
    // "blender-like": a silent e at the end makes the vowel before it long.
    let silent_e = word.len() > 3 && word.ends_with('e') && !word[..word.len() - 1].ends_with(vowel);
    if silent_e {
        rest = &rest[..rest.len() - 1];
    }
    while !rest.is_empty() {
        let (from, to) = match rest.as_bytes() {
            [b'c', b'e' | b'i' | b'y', ..] => ("c", "s"),
            [a, b, ..] if a == b && !b"eo".contains(a) => {
                rest = &rest[1..]; // double letters sound once
                continue;
            }
            [b'y'] => ("y", "i"),
            [b'y', ..] if sounds.is_empty() => ("y", "j"),
            [b'y', ..] => ("y", "ɪ"),
            [b'o'] => ("o", "O"),
            [b'a'] => ("a", "ə"),
            [v, _] if silent_e && vowel(*v as char) => (&rest[..1], match v { b'a' => "A", b'i' => "I", b'o' => "O", b'u' => "u", _ => "i" }),
            _ => RULES.iter().find(|r| rest.starts_with(r.0)).copied().unwrap_or((&rest[..1], "")),
        };
        sounds.push(to);
        rest = &rest[from.len()..];
    }
    // Stress the first vowel.
    if let Some(s) = sounds.iter().position(|s| s.starts_with(|c| VOWELS.contains(c))) {
        sounds.insert(s, "ˈ");
    }
    sounds.concat()
}

/// Lines like the ones Byte says, for the tests.
#[cfg(test)]
pub const SAMPLES: [&str; 15] = [
    "It's 29°C with some clouds in Kandy. Up to 31°C today. Rain is likely, so take an umbrella!",
    "Hi, I'm Byte! Drag me, click me, or right-click me for options.",
    "Boop! CPU is only 12%. Easy day!",
    "RAM 63% used. I'm comfy.",
    "Phew... CPU 91%! msedge is making me sweat!",
    "I'M MELTING! CPU 97%!",
    "Psst... your C: drive has only 12.1 GB free.",
    "*yawn* Hi there.",
    "Five more minutes... zzz",
    "svchost is keeping me busy.",
    "Spotify is cooking me alive!",
    "MisterDownloadManager is the busiest app right now.",
    "rust-analyzer is making me sweat!",
    "I couldn't update. Could not reach GitHub. Check your internet connection.",
    "All updated! I'm version 2.0.0 now.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_like_a_person() {
        for (written, said) in [
            ("*yawn* Hi there.", "Hi there."),
            ("*hums a little tune*", ""),
            ("Five more minutes... zzz", "Five more minutes,"),
            ("Psst... your C: drive has only 12.1 GB free.", "hey, your C drive has only 12.1 gigabytes free."),
            ("Phew... CPU 91%! msedge is making me sweat!", "Phew, CPU 91%! Microsoft Edge is making me sweat!"),
            ("I'M MELTING! CPU 97%!", "I'm melting! CPU 97%!"),
            ("Code is the busiest app right now.", "V S Code is the busiest app right now."),
            ("The code is fine.", "The code is fine."),
            ("It's 29°C and clear in Kandy. Up to -3°C today.", "It's 29 degrees and clear in Kandy. Up to -3 degrees today."),
            ("", ""),
            ("?!", ""),
        ] {
            assert_eq!(speakable(written), said, "{written}");
        }
    }

    #[test]
    fn guesses_names() {
        assert_eq!(guess("vlc"), "vˈi ˈɛl sˈi");
        assert_eq!(guess("blender"), "blˈɛndəɹ");
        assert_eq!(guess("spotify"), "spˈɑtəfI");
        assert_eq!(guess("skype"), "skˈɪp"); // y is short here; close enough
        assert_eq!(guess("krita"), "kɹˈɪtə");
        assert_eq!(guess(""), "");
        assert_eq!(guess("日本"), "");
    }
}
