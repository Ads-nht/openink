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
- Library with folders, tags, favourites and search by title
- A small hollow ring instead of the mouse arrow

What is still missing: [docs/OZELLIKLER.md](docs/OZELLIKLER.md) (Turkish).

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
