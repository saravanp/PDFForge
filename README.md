# PDFForge

PDFForge merges images and PDFs into a single PDF. This repository contains two implementations of the same app:

- **[`python/`](python/)** — the original Python implementation (CLI + Tkinter desktop GUI), packaged with PyInstaller.
- **[`rust/`](rust/)** — a Rust/egui implementation that runs as a native desktop app, as a WebAssembly app in the browser, and as a CLI (same native binary).

## Screenshots

### Python (desktop GUI)

![PDFForge Python desktop GUI](python/docs/screenshots/gui.png)

### Rust (desktop GUI)

![PDFForge Rust desktop GUI](rust/docs/screenshots/PDFForge_rs_screenshot.png)

## Repository layout

```
PDFForge/
├── python/                 # Python (CLI + Tkinter GUI)
│   ├── src/pdf_forge/      # App source
│   ├── tests/              # Pytest tests
│   ├── scripts/            # PyInstaller build scripts
│   └── README.md           # Python-specific setup/build/run docs
├── rust/                   # Rust (egui desktop + WASM web)
│   ├── src/                # App source (app + merge logic)
│   ├── assets/             # Web/PWA assets
│   ├── index.html          # Trunk web shell
│   └── README.md           # Rust-specific build/run/docs
├── .github/workflows/      # CI: rust checks, native release builds, GitHub Pages deploy
└── README.md
```

## Which one should I use?

| | Python | Rust |
|---|---|---|
| Interfaces | CLI + desktop GUI | Desktop GUI + web (WASM) + CLI |
| Desktop packaging | PyInstaller (`pdf-forge`, `PDFForge`) | Native binary (`pdf_forge`) |
| Web | — | Yes (GitHub Pages via Trunk) |
| Merge engine | `pypdf` + `Pillow` | `lopdf` + `image` |

## Python

See [`python/README.md`](python/README.md) for full instructions.

Quick start:

```bash
cd python
uv sync
uv run pdf-forge --help          # CLI
uv run pdf-forge-gui             # Desktop GUI
uv run pytest                    # Tests
```

## Rust

See [`rust/README.md`](rust/README.md) for full instructions.

Quick start (desktop):

```bash
cd rust
cargo run --release
```

Quick start (web, locally):

```bash
cd rust
rustup target add wasm32-unknown-unknown
cargo install trunk
trunk serve --open
```

## Web app (GitHub Pages)

The Rust/WASM app is built with [Trunk](https://trunkrs.dev/) and deployed to GitHub Pages by [`.github/workflows/rust-ci-pages.yml`](.github/workflows/rust-ci-pages.yml).

- Pushes to `main`/`master` run checks, build the WASM bundle, and deploy to GitHub Pages.
- Tags matching `v*` also build native desktop binaries (Linux/macOS/Windows) and attach them to a GitHub Release.

To enable Pages: in the repository settings, go to **Settings → Pages → Source** and select **GitHub Actions**.

## License

MIT — see [`LICENSE`](LICENSE).
