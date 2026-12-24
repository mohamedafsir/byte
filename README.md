<div align="center">

<img src="assets/icon-256.png" width="120" alt="Byte logo: a green furry creature with an antenna">

# Byte

**A furry little desktop pet for Windows that shows how your PC is feeling.**

[![Latest version](https://img.shields.io/github/v/release/mohamedafsir/byte?label=version&color=3ecf8e)](https://github.com/mohamedafsir/byte/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/mohamedafsir/byte/total?color=3ecf8e)](https://github.com/mohamedafsir/byte/releases)
![Platform: Windows 10 and 11](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[Moods](#-moods) · [Features](#-features) · [Download](#-download) · [Settings](#-settings) · [Privacy](#-privacy) · [Build](#-build-from-source)

</div>

![Byte saying hello, next to its Settings window](docs/images/hero.png)

Byte sits above your taskbar and lives off your PC's workload. When things are quiet, it's green and happy. When an app hogs the processor, it frowns, sweats and finally steams. You can see how your PC is doing without opening Task Manager.

It's written in Rust, comes as one small `.exe`, and needs no admin rights.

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
| **Talking** | How chatty Byte is, bubble time, text size |
| **Moods** | The CPU and memory limits for each mood |
| **Alerts** | Low disk space, high memory use, water and break reminders |
| **App** | Updates, starting with Windows, shortcuts, uninstalling |
| **About** | Contact links, updates, details for a bug report, the license. Byte lives here too: click it! |

![The About page, with Byte, the Sri Lankan flag and contact links](docs/images/about.png)

## 🔒 Privacy

Everything Byte reads about your PC stays on your PC. There are no ads, no tracking and no accounts.

Byte goes online for one thing: it asks GitHub whether a newer version is out, when it starts and twice a day. Turn off **Check for updates automatically** on the App page and it won't. An update is only installed if it exactly matches the checksum GitHub lists for it.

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

<details>
<summary><b>Publishing a new version</b></summary>

1. Raise `version` in `Cargo.toml` and build without extra features.
2. Rename `target\release\byte-pet.exe` to `Byte.exe`.
3. Create a GitHub release tagged with the same version, such as `v1.1.0`, and attach `Byte.exe`.

Everyone who already has Byte will be told about it.

</details>

## 🙏 Thanks

| Project | Used for |
| --- | --- |
| [egui](https://github.com/emilk/egui) | Windows, drawing and the Settings pages |
| [sysinfo](https://github.com/GuillaumeGomez/sysinfo) | CPU, memory, network and drive numbers |
| [Sculta](https://github.com/wrong-nebula/sculta) | Modeling Byte's 3D body |
| [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Flag_of_Sri_Lanka.svg) | The Sri Lankan flag (public domain) |

## 📄 License

Byte is free software under the [MIT License](LICENSE).

<div align="center">

Made with ❤️ in Sri Lanka 🇱🇰 by <a href="https://github.com/mohamedafsir">Mohamed Afsir</a>

<a href="https://www.linkedin.com/in/mohamedafsir/">LinkedIn</a> · <a href="https://t.me/stardust0403">Telegram</a> · <a href="https://www.instagram.com/afsir/">Instagram</a>

</div>
