<div align="center">

<img src="web/favicon.svg" alt="SFXCraft" width="96" height="96" />

# SFXCraft

**Find it. Shape it. Make it yours.**

Free, open-source creative software for sound effect discovery, management and creation.

![Rust](https://img.shields.io/badge/100%25-Rust-ff7849?style=flat-square&logo=rust&logoColor=white)
![Licence](https://img.shields.io/badge/licence-AGPL--3.0-333?style=flat-square)
![Status](https://img.shields.io/badge/status-early%20development-aa3a14?style=flat-square)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Web-333?style=flat-square)

[Website](https://sfxcraft.co.uk) | [Releases](https://github.com/Juris-S/SFXCraft/releases/latest) | [Screenshots](#screenshots) | [Features](#features) | [Workflow](#from-search-to-export) | [Get started](#get-started) | [Contributing](#contributing)

</div>

> [!IMPORTANT]
> SFXCraft is in early development, and features and file formats may change. Prebuilt binaries for Windows, macOS and Linux are available on the [Releases](https://github.com/Juris-S/SFXCraft/releases/latest) page.

---

## Screenshots

<table>
<tr><td align="center" width="50%"><img src="docs/screenshots/home.png" alt="Home" width="100%"><br><sub><b>Home</b></sub></td><td align="center" width="50%"><img src="docs/screenshots/player.png" alt="Library" width="100%"><br><sub><b>Library</b></sub></td></tr>
<tr><td align="center" width="50%"><img src="docs/screenshots/collections.png" alt="Collections" width="100%"><br><sub><b>Collections</b></sub></td><td align="center" width="50%"><img src="docs/screenshots/appearance-blue.png" alt="Settings" width="100%"><br><sub><b>Settings</b></sub></td></tr>
</table>

## Why SFXCraft

Sound libraries grow fast and rarely stay tidy. SFXCraft is one focused workstation for the whole loop: search your library, audition a sound, shape it, and export it with its licence details attached.

- **Yours, on your machine.** Files stay where they are. SFXCraft indexes them in place and never asks you to move your library.
- **Native and fast.** Written in Rust, with parallel indexing and a GPU-rendered interface.
- **Precise.** Exact numeric values, honest meters and clear state. What you see is what you get.
- **Open.** Free to use and open to read, fork and improve. No accounts, no subscriptions.

## Features

### Find sounds fast

Search the whole library by name, tag and technical metadata instead of digging through folders. Results land in a sortable table with a live waveform and spectrogram for the selected sound.

### Keep it organised

Add local folders and let SFXCraft watch them, so new files appear without a manual import. Browse by library tree, tabs and tags.

### Shape the sound

Select a region on the waveform, then adjust volume, pitch and speed with exact numeric values, not guesswork. Watch levels so nothing clips.

### Know the licence

Format, sample rate, bit depth and licence notes such as CC0 or attribution required sit right beside the waveform, and travel with the sound when you export.

### Create from scratch

Built-in synthesis generates game-ready effects such as UI clicks, coin pickups, level-ups, sword swings, shield blocks, plasma pulses and potion drinks, each with variants.

### Scriptable

A control layer exposes JSON search and a JSON control channel, plus device and plugin listing, so tools and agents can drive SFXCraft headlessly.

### Formats and plugins

Decodes WAV, FLAC, Ogg Vorbis and MP3. Plugin discovery covers CLAP, VST3 and Audio Unit.

## From search to export

| Step | What happens |
| --- | --- |
| **01 Find it** | Point SFXCraft at your sound folders. Search, filter and audition results instantly. |
| **02 Shape it** | Select a region, set pitch and speed, and watch levels. |
| **03 Make it yours** | Export in the format you need, with licence and metadata kept together. |

## Get started

You need a recent stable Rust toolchain (1.85 or newer).

```sh
git clone https://github.com/Juris-S/SFXCraft.git
cd SFXCraft
cargo run --release
```

Run the checks:

```sh
cargo test --workspace
cargo clippy --workspace
```

### Web build

The `web/` folder holds a [Trunk](https://trunkrs.dev) setup.

```sh
cd web
trunk serve
```

## Project layout

SFXCraft is a Cargo workspace. The app crate wires the interface to four focused libraries.

| Crate | Role |
| --- | --- |
| `sfxcraft-core` | Shared types: sounds, channel modes, synthesis kinds. |
| `sfxcraft-dsp` | Decoding, waveform and spectrogram data, and processing. |
| `sfxcraft-audio` | Playback, device handling, library scanning and plugin discovery. |
| `sfxcraft-control` | Command line modes and the JSON control channel. |
| `src/` | The desktop interface, built with egui and eframe. |

## Design

SFXCraft follows the shared SFXCraft design system, also used by the [website](https://sfxcraft.co.uk). Four ideas shape every decision:

- **Precise:** exact values, honest meters, clear state.
- **Accessible:** keyboard-first, readable contrast, status shown in words and not only colour.
- **Independent:** built in the open by independent developers, with no lock-in.
- **Purposeful:** every control earns its place. Compact where you work, calm where you read.

## Contributing

Contributions are welcome: code, documentation, sounds, tests and translations. Before your first pull request, read the [Contributor Licence Agreement](CLA.md). You keep copyright in your contributions, and you sign once by commenting on your pull request.

Found a bug or have an idea? [Open an issue](https://github.com/Juris-S/SFXCraft/issues/new/choose). See [CONTRIBUTING.md](CONTRIBUTING.md).

Questions about the project or licensing: [hello@sfxcraft.co.uk](mailto:hello@sfxcraft.co.uk). Help using SFXCraft: [support@sfxcraft.co.uk](mailto:support@sfxcraft.co.uk).

## Licence

SFXCraft is licensed under the [GNU Affero General Public License v3.0](LICENSE) (`AGPL-3.0-only`).

Contributions are accepted under the [Contributor Licence Agreement](CLA.md). You keep your copyright, and the agreement lets Paradigm Shifters also release SFXCraft under other terms.

The "SFXCraft" name and logos are trademarks of Paradigm Shifters (<https://paradigmshifters.uk>) and are not covered by the AGPL. Forks must use a different name and remove the logos.

## Links

- Website: [sfxcraft.co.uk](https://sfxcraft.co.uk)
- Contact: [hello@sfxcraft.co.uk](mailto:hello@sfxcraft.co.uk)
- Support: [support@sfxcraft.co.uk](mailto:support@sfxcraft.co.uk)
