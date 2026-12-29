<div align="center">

<img src="assets/icon-256.png" width="120" alt="Byte logo: a green furry creature with an antenna">

# Byte

**A furry little desktop pet for Windows that shows how your PC is feeling, and tells you out loud.**

[![Latest version](https://img.shields.io/github/v/release/mohamedafsir/byte?label=version&color=3ecf8e)](https://github.com/mohamedafsir/byte/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/mohamedafsir/byte/total?color=3ecf8e)](https://github.com/mohamedafsir/byte/releases)
![Platform: Windows 10 and 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[Moods](#-moods) · [Voice](#-voice-sounds-and-weather) · [Features](#-features) · [Download](#-download) · [Settings](#-settings) · [Privacy](#-privacy) · [Build](#-build-from-source)

<img src="docs/images/byte.gif" width="800" alt="Byte walks in, says hello, gets stressed and overheats as the CPU climbs, cools down, tells the weather and falls asleep">

</div>

Byte sits above your taskbar and lives off your PC's workload. When things are quiet, it's green and happy. When an app hogs the processor, it frowns, sweats and finally steams. You can see how your PC is doing without opening Task Manager.

It's written in Rust, comes as one small `.exe`, and needs no admin rights. New in version 2: Byte can talk, make little sounds and tell you the weather.

![Byte saying hello, next to its Settings window](docs/images/hero.png)

## 🎬 Meet Byte in 32 seconds

<table>
<tr>
<td width="300"><a href="https://mohamedafsir.github.io/byte/#video"><img src="docs/images/video.png" width="280" alt="Play the video: Byte says hello from a computer screen"></a></td>
<td>
<b>A furry little pet that lives on your PC, and it can talk!</b>
<ul>
<li>Shows how your PC feels: calm, busy, or melting at 97%</li>
<li>Tells you the weather</li>
<li>Reminds you to drink water</li>
<li>Changes its color, size and fur</li>
<li>Takes a nap when you're away</li>
</ul>
<a href="https://mohamedafsir.github.io/byte/#video"><b>Watch the video with sound</b></a>
</td>
</tr>
</table>

## 🌡️ Moods

![Byte's five moods: calm, busy, stressed, overheating and asleep](docs/images/moods.png)

| Mood | When | What you see |
| --- | --- | --- |
| **Calm** | Light work | Green and smiling |
| **Busy** | CPU above 35% | Yellow, with focused eyebrows |
| **Stressed** | CPU above 70% | Orange, worried and sweating |
| **Overheating** | CPU above 90% for 3 seconds | Red and steaming |
| **Asleep** | You've been away for 2 minutes | Blue, eyes closed, "Zzz" |

You can change every one of these limits in Settings.

## 🔊 Voice, sounds and weather

![The voice and sound settings, and Byte telling the weather](docs/images/voice.png)

- **A real voice.** After installing, Byte gets its voice by itself (15 MB, once) and says hello. After that it speaks without internet: nothing you hear is made online. Want it quiet? Right-click Byte and untick **Speak out loud**.
- **Only what matters.** Byte says warnings, reminders, the weather and answers to your clicks out loud, and keeps small talk to its speech bubble. Prefer everything out loud? That's one click.
- **Little sound effects.** Boops, pops and chimes, with their own switch and volume. Use the voice, the sounds, both or neither.
- **The weather for your city.** Search your city on the Alerts page, and Byte tells you the weather every six hours, or as often as you like.

Byte stays quiet while a full-screen app or game is open.

## ✨ Features

<table>
<tr>
<td width="50%"><img src="docs/images/alert.png" alt="Byte warning that the C: drive has little free space"><br><b>Friendly warnings</b><br>Byte speaks up when a drive or your memory is nearly full. It can also remind you to drink water or take a break.</td>
<td width="50%"><img src="docs/images/menu.png" alt="Byte's right-click menu with live CPU, RAM and disk numbers"><br><b>Quick menu</b><br>Right-click Byte for live CPU, memory and disk numbers, your busiest app, and the most used options.</td>
</tr>
<tr>
<td><img src="docs/images/colors.png" alt="Byte in pink, violet, blue and gold with different fur"><br><b>Make it yours</b><br>Let the color follow Byte's mood, pick your own, or go rainbow. Fur length, thickness and amount are up to you.</td>
<td><img src="docs/images/sizes.png" alt="Byte at 50, 100 and 175 percent size"><br><b>Any size</b><br>From a tiny 50% to a huge 250%. Clicks go straight through the empty space around Byte.</td>
</tr>
<tr>
<td><img src="docs/images/details.png" alt="The Details page with processor and memory use"><br><b>Live details</b><br>Processor, memory, network speed, drives and your busiest apps on one page.</td>
<td><img src="docs/images/update.png" alt="Byte announcing a new version, and the Update now button"><br><b>Easy updates</b><br>Byte tells you when a new version is out. One click installs it, and only when you say so.</td>
</tr>
</table>

Byte is also a pet: click it and it hops, drag it and it enjoys the ride, leave it alone and it wanders along the taskbar.

## 📦 Download

1. Get **`Byte.exe`** from the [latest release](https://github.com/mohamedafsir/byte/releases/latest).
2. Open it. Byte installs itself for your user account and appears on your desktop.
3. A moment later Byte gets its voice and starts talking, about important things only. To turn that off, right-click Byte and untick **Speak out loud**.

You don't need the `Byte-voice` files yourself: Byte gets them for you.

Byte isn't code-signed, so Windows SmartScreen may warn you the first time. If you trust the download, choose **More info**, then **Run anyway**.

Byte starts with Windows. You can turn that off in the right-click menu. To remove Byte, go to **Windows Settings > Apps > Installed apps**.

## 🎛️ Settings

Right-click Byte and choose **Settings...**, or open Byte again from the Start menu.

![The Look, Fur, Behavior and Moods pages in Settings](docs/images/settings.png)

| Page | What you can change |
| --- | --- |
| **Look** | Size, see-through level, color, antenna, cheeks, shadow, eyes |
| **Fur** | Presets, amount, length, thickness, sway |
| **Behavior** | Staying on top, walking, bouncing, sleeping |
| **Talking** | How chatty Byte is, the voice, sound effects, bubble time, text size |
| **Moods** | The CPU and memory limits for each mood |
| **Alerts** | Low disk space, high memory use, water and break reminders, the weather |
| **App** | Updates, starting with Windows, shortcuts, uninstalling |
| **About** | Contact links, updates, details for a bug report, the license. Byte lives here too: click it! |

![The About page, with Byte, the Sri Lankan flag and contact links](docs/images/about.png)

## 🔒 Privacy

Everything Byte reads about your PC stays on your PC. There are no ads, no tracking and no accounts.

Byte goes online for these things only:

| What | When | What is sent |
| --- | --- | --- |
| **Updates** from GitHub | When it starts, every hour and when you open Settings. Turn it off on the App page. | Nothing about you |
| **The voice** from GitHub | Once, after installing. Untick Speak out loud first if you don't want it. | Nothing about you |
| **The weather** from [Open-Meteo](https://open-meteo.com) | Off until you pick a city | The city you type and where it is |

Updates and the voice are only installed if they exactly match the checksum GitHub lists for them. The voice itself is made on your PC.

Settings are saved in `%APPDATA%\Byte\settings.ini`.

## 💻 Requirements

- Windows 10 or 11, 64-bit (tested on Windows 11)
- Graphics with OpenGL support

## 🔧 Build from source

You need [Rust](https://rustup.rs) with the MSVC toolchain, and the Visual Studio Build Tools with the C++ workload.

```powershell
git clone https://github.com/mohamedafsir/byte
cd byte
cargo build --release
```

The app is written to `target\release\byte-pet.exe`. Opening it installs Byte. To try it without installing:

```powershell
.\target\release\byte-pet.exe --no-install
```

The voice is a separate program in the `voice` folder. Put it next to Byte's `.exe` as `Byte-voice.exe`:

```powershell
cd voice
cargo build --release
```

<details>
<summary><b>Publishing a new version</b></summary>

1. Raise `version` in `Cargo.toml` and build Byte without extra features. Build the voice too.
2. Rename `target\release\byte-pet.exe` to `Byte.exe`.
3. Create a GitHub release tagged with the same version, such as `v2.0.0`, and attach `Byte.exe` and the two `Byte-voice` files that `python voice\tools\split.py voice\target\release\Byte-voice.exe .` makes. Each version of Byte gets its voice from its own release.

Everyone who already has Byte will be told about it.

</details>

## 🙏 Thanks

| Project | Used for |
| --- | --- |
| [egui](https://github.com/emilk/egui) | Windows, drawing and the Settings pages |
| [sysinfo](https://github.com/GuillaumeGomez/sysinfo) | CPU, memory, network and drive numbers |
| [Kitten TTS 2 Nano](https://huggingface.co/KittenML/kitten-tts-2-nano) | Byte's voice, Serena (Apache 2.0) |
| [rten](https://github.com/robertknight/rten) | Running the voice on your PC |
| [misaki-rs](https://crates.io/crates/misaki-rs) | Turning words into sounds (MIT) |
| [Open-Meteo](https://open-meteo.com) | The weather (CC BY 4.0) |
| [Sculta](https://github.com/wrong-nebula/sculta) | Modeling Byte's 3D body |
| [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Flag_of_Sri_Lanka.svg) | The Sri Lankan flag (public domain) |

## 📄 License

Byte is free software under the [MIT License](LICENSE). The voice model in `voice/model` is under the [Apache License 2.0](voice/model/LICENSE).

<div align="center">

Made with ❤️ in Sri Lanka 🇱🇰 by <a href="https://github.com/mohamedafsir">Mohamed Afsir</a>

<a href="https://www.linkedin.com/in/mohamedafsir/">LinkedIn</a> · <a href="https://t.me/stardust0403">Telegram</a> · <a href="https://www.instagram.com/afsir/">Instagram</a>

</div>
