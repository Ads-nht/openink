# Openink for Windows

An unofficial Windows 11 version of [Openink](https://github.com/Parth-Kinkar/openink), the free
handwriting and note-taking app for Android by Parth Kinkar. It is written from scratch in Rust and
follows the original's look and behaviour. It was started for a screenless pen tablet (VEIKK S640).

> **Early version.** Back up anything important. The pen has been tested with Windows' synthetic pen;
> testing on a real tablet is still to come.

| ![Library](docs/screenshots/library.png) | ![Notebook editor](docs/screenshots/editor.png) |
|---|---|

## What works

- Pressure-sensitive pens (ballpoint, fountain, calligraphy, brush), highlighter, eraser, lasso
- Notebooks with pages and an infinite canvas, saved automatically
- PDFs as notebooks: open one and write on it, or add its pages to a notebook
- Export to PDF (ink stays vector, the original PDF text stays selectable) and PNG
- Tasks with lists, repeats and a Today view, and a graph of your notebooks
- Library with folders, tags, favourites and search by title
- Notes to and from Openink on an Android tablet with the ink still editable (menu, Send to tablet)
- Pictures from the clipboard (Ctrl+V), moved and sized with the lasso; full screen (F11)
- Tabs, and two notebooks side by side
- The pen of an Android tablet as a wireless pen tablet, over ADB (nothing is installed on it)
- A small hollow ring instead of the mouse arrow

What is still missing: [docs/OZELLIKLER.md](docs/OZELLIKLER.md) (Turkish).

## Download

Get the zip from [Releases](https://github.com/Ads-nht/openink/releases), unpack it and run `Openink.exe`.
Nothing to install. The program isn't signed, so Windows may warn you the first time.

## Build

Needs Windows 11 and [Rust](https://rustup.rs).

```powershell
cargo run --release
```

Notes are kept in `%LOCALAPPDATA%\Openink`.

## Working on it

Start with [AGENTS.md](AGENTS.md) (architecture and rules) and [docs/DURUM.md](docs/DURUM.md) (where
things stand). [docs/GIT.md](docs/GIT.md) says how to pull, branch and send changes, and
[docs/ortak](docs/ortak/README.md) is where people and their agents agree on who does what. All of it is
in Turkish.

In short: work happens on the `windows` branch of this fork, and pull requests go there. `main` only
mirrors the Android app. Please don't open pull requests for this port in the original repository.

## Licence

GPL-3.0, like Openink. Fonts: Inter (SIL OFL 1.1), Material Symbols (Apache 2.0).
