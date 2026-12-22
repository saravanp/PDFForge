# PDFForge

Merge images and PDFs into a single PDF — directly in your browser, with no installation or compilation required.

## [Launch PDFForge Web App →](https://saravanp.github.io/PDFForge/)

**No setup. No build step. Your files never leave your device.**

The web app runs as a WebAssembly application built with Rust and [egui](https://github.com/emilk/egui), hosted on GitHub Pages. All processing happens locally in your browser — nothing is uploaded to a server.

![PDFForge web and desktop interface](rust/docs/screenshots/PDFForge_rs_screenshot.png)

### Key features

- **No install required** — open [https://saravanp.github.io/PDFForge/](https://saravanp.github.io/PDFForge/) and start merging immediately.
- **Private by default** — files are read, merged, and downloaded entirely client-side.
- **Broad format support** — combine PDFs with JPG, PNG, GIF, BMP, TIFF, and WebP images.
- **Simple workflow** — add files, reorder or remove entries, and export a single merged PDF.

---

## Other ways to use PDFForge

If you prefer a local desktop app or CLI, this repository also provides two source implementations:

| Implementation | Interfaces | Details |
|---|---|---|
| **[`rust/`](rust/)** | Web (WASM), desktop GUI, CLI | Powers the [live web app](https://saravanp.github.io/PDFForge/); uses `egui`, `lopdf`, and `image`. See [`rust/README.md`](rust/README.md). |
| **[`python/`](python/)** | Desktop GUI (Tkinter), CLI | Original Python implementation using `pypdf` and `Pillow`, packaged with PyInstaller. See [`python/README.md`](python/README.md). |

<details>
<summary>Original Python desktop GUI screenshot</summary>

![PDFForge Python desktop GUI](python/docs/screenshots/gui.png)

</details>

## Building and running locally

### Rust (desktop, CLI, and local web)

See [`rust/README.md`](rust/README.md) for prerequisites and full instructions.

```bash
cd rust
cargo run --release              # Desktop GUI (or pass file args for CLI mode)
```

To run the web app locally with [Trunk](https://trunkrs.dev/):

```bash
cd rust
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve --open
```

### Python (desktop and CLI)

See [`python/README.md`](python/README.md) for prerequisites and full instructions.

```bash
cd python
uv sync
uv run pdf-forge-gui             # Desktop GUI
uv run pdf-forge --help          # CLI
uv run pytest                    # Tests
```

## Repository layout

```text
PDFForge/
├── rust/                   # Rust/egui app (powers the web app, plus desktop & CLI)
│   ├── src/                # UI and PDF/image merge logic
│   ├── assets/             # Web/PWA assets
│   ├── index.html          # Trunk web shell
│   └── README.md           # Rust build & usage docs
├── python/                 # Original Python app (CLI + Tkinter GUI)
│   ├── src/pdf_forge/      # App source
│   ├── tests/              # Pytest suite
│   ├── scripts/            # PyInstaller build scripts
│   └── README.md           # Python build & usage docs
├── .github/workflows/      # CI checks, GitHub Pages deploy, and release builds
└── README.md
```

## CI & Deployment

[`.github/workflows/rust-ci-pages.yml`](.github/workflows/rust-ci-pages.yml) automates checks and publishing:

- Pushes to `main`/`master` run checks, compile the WASM bundle with [Trunk](https://trunkrs.dev/), and deploy it to **https://saravanp.github.io/PDFForge/**.
- Tags matching `v*` also build Rust native desktop binaries (Linux, macOS, Windows) and attach them to a GitHub Release.

## License

MIT — see [`LICENSE`](LICENSE).
