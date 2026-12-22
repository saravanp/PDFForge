# PDFForge (Rust / egui)

Rust version of PDFForge: merge images and PDFs into a single PDF. Built with [egui](https://github.com/emilk/egui) / [eframe](https://github.com/emilk/egui/tree/master/crates/eframe) (based on the [eframe_template](https://github.com/emilk/eframe_template) structure).

## Screenshot

![PDFForge Rust desktop GUI](docs/screenshots/PDFForge_rs_screenshot.png)

It runs as:

- a **native desktop app** (Windows/macOS/Linux)
- a **WebAssembly app** in the browser (deployed to GitHub Pages)

## Features

- Add images (JPG, PNG, GIF, BMP, TIFF, WebP) and PDFs
- Reorder / remove files
- Merge into a single PDF (images become pages at their native pixel dimensions)
- Desktop: drag-and-drop files into the window, native file picker, save dialog
- Web: file picker and browser download of the merged PDF
- CLI mode in the same native binary (pass args to merge; no args launches the GUI)

## Prerequisites

- [Rust](https://rustup.rs/) (stable)

Linux desktop build dependencies (Ubuntu/Debian):

```bash
sudo apt-get install -y libclang-dev libgtk-3-dev libxcb-render0-dev \
  libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
```

## Run desktop (macOS / Linux / Windows)

```bash
cd rust
cargo run --release
```

The release binary is a single executable at `target/release/pdf_forge` (`pdf_forge.exe` on Windows).

### CLI mode (native binary)

The same binary also works as a CLI when you pass arguments:

```bash
cd rust
cargo run --release -- photo.jpg doc.pdf -o merged.pdf
cargo run --release -- ./images/ -o photos.pdf
cargo run --release -- --help
```

No arguments launches the GUI.

## Run web locally

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cd rust
trunk serve --open
```

This serves the app at `http://127.0.0.1:8080` (by default) with hot reload.

## Build web bundle

```bash
cd rust
trunk build --release
```

Output is written to `rust/dist/` (static files ready to host).

## Tests

```bash
cd rust
cargo test
```

## Project structure

```
rust/
├── Cargo.toml
├── index.html          # Trunk web shell
├── Trunk.toml
├── assets/
│   ├── manifest.json   # PWA manifest
│   └── sw.js           # Service worker
└── src/
    ├── main.rs         # Native + web entry points
    ├── lib.rs
    ├── app.rs          # egui UI
    └── merge.rs        # PDF/image merge logic
```

## CI / GitOps

The GitHub Actions workflow at [`.github/workflows/rust-ci-pages.yml`](../.github/workflows/rust-ci-pages.yml):

- **on push/PR**: runs `cargo fmt`, `clippy`, and `test`
- **on push to main/master**: builds the WASM bundle and deploys it to **GitHub Pages**
- **on `v*` tags** (or manual dispatch): builds native release binaries for Linux/macOS/Windows and publishes a GitHub Release with the binaries attached

### GitHub Pages setup

1. In the repo, go to **Settings → Pages**.
2. Set **Source** to **GitHub Actions**.
3. Push to `main` (or `master`) — the workflow will publish the web app.

The web app will be available at `https://<owner>.github.io/<repo>/`.

## Notes / known limitations

- The web build uses browser file pickers and downloads (no direct filesystem access).
- Drag-and-drop file ingestion from the OS works best in the native desktop build; on web, use the “Add files…” button.
- Image pages are embedded as JPEG streams sized to the image’s pixel dimensions (aspect ratio preserved).
- PDF merging is done by copying page objects into a new document via `lopdf`; complex PDFs should be validated after merge.
