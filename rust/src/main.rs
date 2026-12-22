#![warn(clippy::all, rust_2018_idioms)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

// When compiling natively:
#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    env_logger::init();

    // CLI mode when arguments are provided (so the same binary works as CLI and GUI).
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        if let Err(e) = run_cli(args) {
            eprintln!("Error: {:#}", e);
            std::process::exit(1);
        }
        return Ok(());
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([860.0, 620.0])
            .with_min_inner_size([720.0, 480.0])
            .with_icon(load_app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "PDFForge",
        native_options,
        Box::new(|cc| Ok(Box::new(pdf_forge::PdfForgeApp::new(cc)))),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn run_cli(args: Vec<String>) -> anyhow::Result<()> {
    use anyhow::{anyhow, Context};
    use std::path::PathBuf;

    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut output = PathBuf::from("merged.pdf");
    let mut verbose = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_cli_help();
                return Ok(());
            }
            "-v" | "--verbose" => {
                verbose = true;
                i += 1;
            }
            "-o" | "--output" => {
                i += 1;
                if i >= args.len() {
                    return Err(anyhow!("Missing value for --output"));
                }
                output = PathBuf::from(&args[i]);
                i += 1;
            }
            other if other.starts_with('-') => {
                return Err(anyhow!("Unknown option: {}", other));
            }
            other => {
                inputs.push(PathBuf::from(other));
                i += 1;
            }
        }
    }

    if inputs.is_empty() {
        print_cli_help();
        return Err(anyhow!("No input files or directories provided"));
    }

    let resolved = resolve_inputs(&inputs)?;
    if resolved.is_empty() {
        return Err(anyhow!("No supported input files found"));
    }

    if verbose {
        println!("Processing {} file(s):", resolved.len());
        for p in &resolved {
            println!("  - {}", p.display());
        }
    }

    let mut items = Vec::new();
    for path in &resolved {
        let bytes =
            std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_owned());
        items.push(pdf_forge::merge::InputItem::from_name_and_bytes(
            name, bytes,
        ));
    }

    let merged = pdf_forge::merge::merge_to_pdf(&items)?;
    std::fs::write(&output, &merged)
        .with_context(|| format!("Failed to write {}", output.display()))?;
    println!(
        "Merged {} file(s) into {}",
        resolved.len(),
        output.display()
    );
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn print_cli_help() {
    println!("PDFForge - merge images and PDFs into a single PDF");
    println!();
    println!("Usage:");
    println!("  pdf_forge [OPTIONS] <INPUTS...>");
    println!("  pdf_forge                 # launch GUI (no args)");
    println!();
    println!("Options:");
    println!("  -o, --output <FILE>   Output PDF path (default: merged.pdf)");
    println!("  -v, --verbose         Show processing details");
    println!("  -h, --help            Show this help");
    println!();
    println!("Examples:");
    println!("  pdf_forge photo.jpg doc.pdf -o merged.pdf");
    println!("  pdf_forge ./images/ -o photos.pdf");
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_inputs(inputs: &[std::path::PathBuf]) -> anyhow::Result<Vec<std::path::PathBuf>> {
    use anyhow::Context;
    let mut out = Vec::new();
    for input in inputs {
        if input.is_dir() {
            let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(input)
                .with_context(|| format!("Failed to read directory {}", input.display()))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.is_file()
                        && pdf_forge::merge::is_supported_name(
                            &p.file_name().unwrap_or_default().to_string_lossy(),
                        )
                })
                .collect();
            entries.sort_by(|a, b| {
                a.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .cmp(
                        &b.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase(),
                    )
            });
            out.extend(entries);
        } else if input.is_file() {
            out.push(input.clone());
        } else {
            // Simple glob expansion for patterns like *.jpg
            let pattern = input.to_string_lossy().to_string();
            let mut matches: Vec<std::path::PathBuf> = glob_simple(&pattern)?;
            matches.sort_by(|a, b| {
                a.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .cmp(
                        &b.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase(),
                    )
            });
            for m in matches {
                if m.is_dir() {
                    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&m)?
                        .filter_map(|e| e.ok().map(|e| e.path()))
                        .filter(|p| {
                            p.is_file()
                                && pdf_forge::merge::is_supported_name(
                                    &p.file_name().unwrap_or_default().to_string_lossy(),
                                )
                        })
                        .collect();
                    entries.sort_by(|a, b| {
                        a.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_lowercase()
                            .cmp(
                                &b.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_lowercase(),
                            )
                    });
                    out.extend(entries);
                } else if m.is_file() {
                    out.push(m);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
fn glob_simple(pattern: &str) -> anyhow::Result<Vec<std::path::PathBuf>> {
    // Minimal glob: supports '*' and '?' in the last path component.
    use std::path::{Path, PathBuf};
    let p = Path::new(pattern);
    let (dir, pat) = match (p.parent(), p.file_name()) {
        (Some(d), Some(f)) => (d.to_path_buf(), f.to_string_lossy().to_string()),
        _ => return Ok(vec![]),
    };
    let dir = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if wildcard_match(&pat.to_lowercase(), &name.to_lowercase()) {
            out.push(entry.path());
        }
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
fn wildcard_match(pattern: &str, text: &str) -> bool {
    // Simple '*'/'?' matcher (greedy).
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(not(target_arch = "wasm32"))]
fn load_app_icon() -> egui::IconData {
    // Simple in-code icon ("P" mark) to avoid platform-default/placeholder "e" icon.
    const W: u32 = 64;
    const H: u32 = 64;
    let mut rgba = vec![0u8; (W * H * 4) as usize];

    let fill_rect = |rgba: &mut [u8], x0: u32, y0: u32, x1: u32, y1: u32, col: [u8; 4]| {
        let x1 = x1.min(W);
        let y1 = y1.min(H);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * W + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&col);
            }
        }
    };

    // Background
    fill_rect(&mut rgba, 0, 0, W, H, [29, 78, 216, 255]); // blue

    // "P" glyph (blocky)
    let fg = [255, 255, 255, 255];
    fill_rect(&mut rgba, 18, 14, 26, 50, fg); // stem
    fill_rect(&mut rgba, 18, 14, 44, 22, fg); // top bar
    fill_rect(&mut rgba, 18, 30, 42, 38, fg); // middle bar
    fill_rect(&mut rgba, 38, 18, 44, 34, fg); // right side
    fill_rect(&mut rgba, 26, 22, 38, 30, [29, 78, 216, 255]); // counter punch-out

    egui::IconData {
        rgba,
        width: W,
        height: H,
    }
}

// When compiling to web using trunk:
#[cfg(target_arch = "wasm32")]
fn show_startup_error(msg: &str) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    if document.get_element_by_id("loading_text").is_none() {
        return;
    }
    if let Some(title) = document.get_element_by_id("loading_title") {
        title.set_text_content(Some("PDFForge failed to start."));
    }
    if let Some(spinner) = document.get_element_by_id("loading_spinner") {
        spinner.set_attribute("hidden", "").ok();
        spinner.set_attribute("style", "display:none").ok();
    }
    if let Some(hint) = document.get_element_by_id("loading_hint") {
        hint.set_attribute(
            "style",
            "font-size:12px;opacity:.85;margin-top:10px;white-space:pre-wrap;word-break:break-word;font-family:inherit;display:block",
        )
        .ok();
        hint.set_text_content(Some(msg));
    }
    if let Some(reset) = document.get_element_by_id("loading_reset") {
        reset.remove_attribute("hidden").ok();
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    // Make panics show up in the browser console and in the loading overlay if startup fails.
    console_error_panic_hook::set_once();
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        show_startup_error(&format!("{info}"));
        prev_hook(info);
    }));

    // Redirect `log` message to `console.log` and friends:
    eframe::WebLogger::init(log::LevelFilter::Debug).ok();

    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let start_result = eframe::WebRunner::new()
            .start(
                "the_canvas_id",
                web_options,
                Box::new(|cc| Ok(Box::new(pdf_forge::PdfForgeApp::new(cc)))),
            )
            .await;

        match start_result {
            Ok(_) => {
                if let Some(loading_text) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.get_element_by_id("loading_text"))
                {
                    loading_text.remove();
                }
            }
            Err(e) => {
                show_startup_error(&format!("{:?}", e));
                log::error!("Failed to start eframe: {e:?}");
            }
        }
    });
}
