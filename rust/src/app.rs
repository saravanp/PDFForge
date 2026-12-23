use crate::merge::{friendly_size, is_supported_name, merge_to_pdf, InputItem};
use eframe::egui;
type PickedFiles = Vec<(String, Vec<u8>)>;

#[cfg(target_arch = "wasm32")]
const WEB_FILE_ACCEPT: &str =
    "application/pdf,image/*,.pdf,.jpg,.jpeg,.png,.gif,.bmp,.tiff,.tif,.webp";

#[cfg(target_arch = "wasm32")]
enum WebFileEvent {
    Loading(usize),
    Loaded { files: PickedFiles, failed: usize },
}

#[derive(Default)]
pub struct PdfForgeApp {
    items: Vec<InputItem>,
    status: String,
    busy: bool,
    last_output_name: String,
    // Channel for async file pick results (native)
    #[cfg(not(target_arch = "wasm32"))]
    picked_files_rx: Option<std::sync::mpsc::Receiver<PickedFiles>>,
    // Persistent file-picker overlay & channel (web: direct DOM input preserves mobile user gestures)
    #[cfg(target_arch = "wasm32")]
    web_file_rx: Option<std::sync::mpsc::Receiver<WebFileEvent>>,
    #[cfg(target_arch = "wasm32")]
    web_file_overlay: Option<WebFileOverlay>,
    merged_rx: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
    drag_row: Option<usize>,
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    // Use bundled regular/bold sans fonts for readable text across macOS/web builds.
    // (egui's default Ubuntu-Light is too thin for this UI.)
    fonts.font_data.insert(
        "app-sans".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/DejaVuSans.ttf")),
    );
    fonts.font_data.insert(
        "app-sans-bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf")),
    );

    // Regular as default for readability; bold available for emphasis.
    fonts.families.insert(
        egui::FontFamily::Proportional,
        vec![
            "app-sans".to_owned(),
            "app-sans-bold".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "emoji-icon-font".to_owned(),
        ],
    );
    fonts.families.insert(
        egui::FontFamily::Monospace,
        vec![
            "Hack".to_owned(),
            "app-sans".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "emoji-icon-font".to_owned(),
        ],
    );
    fonts.families.insert(
        egui::FontFamily::Name("app-sans-bold".into()),
        vec![
            "app-sans-bold".to_owned(),
            "app-sans".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "emoji-icon-font".to_owned(),
        ],
    );
    fonts.families.insert(
        egui::FontFamily::Name("app-sans".into()),
        vec![
            "app-sans".to_owned(),
            "app-sans-bold".to_owned(),
            "NotoEmoji-Regular".to_owned(),
            "emoji-icon-font".to_owned(),
        ],
    );

    ctx.set_fonts(fonts);
}

impl PdfForgeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);

        // Polished, native-feeling styling (restrained palette, readable type).
        let mut style = (*cc.egui_ctx.style()).clone();
        let body_family = egui::FontFamily::Proportional;
        let bold_family = egui::FontFamily::Name("app-sans-bold".into());
        // Larger, readable defaults without making everything bold.
        style.override_font_id = Some(egui::FontId::new(16.0, body_family.clone()));
        style.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(26.0, bold_family.clone()),
        );
        style.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(16.0, body_family.clone()),
        );
        style.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(15.0, body_family.clone()),
        );
        style.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::new(13.5, body_family.clone()),
        );
        style.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::new(13.5, egui::FontFamily::Monospace),
        );
        style.text_styles.insert(
            egui::TextStyle::Name("semibold".into()),
            egui::FontId::new(15.0, bold_family.clone()),
        );
        // Make Strong render as true bold (used sparingly).
        style.text_styles.insert(
            egui::TextStyle::Name("strong".into()),
            egui::FontId::new(16.0, bold_family),
        );
        style.spacing.button_padding = egui::vec2(12.0, 7.0);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.indent = 18.0;
        cc.egui_ctx.set_style(style);

        let mut visuals = egui::Visuals::light();
        let accent = egui::Color32::from_rgb(0, 122, 255); // macOS accent blue
        visuals.override_text_color = Some(egui::Color32::from_rgb(20, 20, 22));
        visuals.panel_fill = egui::Color32::from_rgb(246, 246, 247);
        visuals.window_fill = egui::Color32::from_rgb(246, 246, 247);
        visuals.extreme_bg_color = egui::Color32::from_rgb(255, 255, 255);
        visuals.faint_bg_color = egui::Color32::from_rgb(242, 242, 243);
        visuals.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(36, 36, 38));

        visuals.widgets.noninteractive.rounding = egui::Rounding::same(6.0);
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
        visuals.widgets.active.rounding = egui::Rounding::same(6.0);

        visuals.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 44, 46));
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(255, 255, 255);
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(255, 255, 255);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(210, 210, 212));
        visuals.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(28, 28, 30));

        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(245, 245, 246);
        visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(245, 245, 246);
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(170, 170, 175));
        visuals.widgets.hovered.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(20, 20, 20));

        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(232, 232, 235);
        visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(232, 232, 235);
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(150, 150, 155));
        visuals.widgets.active.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0, 0, 0));

        visuals.selection.bg_fill = egui::Color32::from_rgb(214, 232, 255);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent);
        visuals.hyperlink_color = accent;
        cc.egui_ctx.set_visuals(visuals);

        #[cfg(target_arch = "wasm32")]
        let (web_file_rx, web_file_overlay) = {
            let (tx, rx) = std::sync::mpsc::channel();
            let overlay = WebFileOverlay::new(&cc.egui_ctx, tx).ok();
            (Some(rx), overlay)
        };

        Self {
            status: "Add files to get started.".to_owned(),
            last_output_name: "merged.pdf".to_owned(),
            #[cfg(target_arch = "wasm32")]
            web_file_rx,
            #[cfg(target_arch = "wasm32")]
            web_file_overlay,
            ..Default::default()
        }
    }

    fn add_items(&mut self, mut new_items: Vec<InputItem>) {
        let mut added = 0usize;
        let mut skipped = 0usize;
        for item in new_items.drain(..) {
            if is_supported_name(&item.name) {
                self.items.push(item);
                added += 1;
            } else {
                skipped += 1;
            }
        }
        if added > 0 && skipped > 0 {
            self.status = format!(
                "Added {} file(s) (skipped {} unsupported). Total: {}.",
                added,
                skipped,
                self.items.len()
            );
        } else if added > 0 {
            self.status = format!("Added {} file(s). Total: {}.", added, self.items.len());
        } else if skipped > 0 {
            self.status = format!(
                "No supported files were added (skipped {} unsupported).",
                skipped
            );
        } else {
            self.status = "No supported files were added.".to_owned();
        }
    }

    fn remove_selected(&mut self, selected: &mut Option<usize>) {
        if let Some(idx) = *selected {
            if idx < self.items.len() {
                let name = self.items[idx].name.clone();
                self.items.remove(idx);
                self.status = format!("Removed '{}'.", sanitize_display_text(&name));
                *selected = if self.items.is_empty() {
                    None
                } else {
                    Some(idx.min(self.items.len() - 1))
                };
            }
        }
    }

    fn move_item(&mut self, selected: &mut Option<usize>, up: bool) {
        if let Some(idx) = *selected {
            if up && idx > 0 {
                self.items.swap(idx, idx - 1);
                *selected = Some(idx - 1);
            } else if !up && idx + 1 < self.items.len() {
                self.items.swap(idx, idx + 1);
                *selected = Some(idx + 1);
            }
        }
    }

    fn clear(&mut self, selected: &mut Option<usize>) {
        self.items.clear();
        *selected = None;
        self.status = "Cleared file list.".to_owned();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn pick_files(&mut self, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.picked_files_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let handles = rfd::FileDialog::new()
                .add_filter(
                    "PDF and images",
                    &[
                        "pdf", "jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp",
                    ],
                )
                .pick_files();
            let mut out = Vec::new();
            if let Some(handles) = handles {
                for path in handles {
                    if let Ok(bytes) = std::fs::read(&path) {
                        let name = path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "file".to_owned());
                        out.push((name, bytes));
                    }
                }
            }
            let _ = tx.send(out);
            ctx.request_repaint();
        });
    }

    fn poll_picked_files(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(rx) = &self.picked_files_rx {
            match rx.try_recv() {
                Ok(files) => {
                    let items: Vec<InputItem> = files
                        .into_iter()
                        .map(|(name, bytes)| InputItem::from_name_and_bytes(name, bytes))
                        .collect();
                    self.add_items(items);
                    self.picked_files_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.picked_files_rx = None;
                }
            }
        }

        #[cfg(target_arch = "wasm32")]
        if let Some(rx) = &self.web_file_rx {
            let events: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
            for event in events {
                match event {
                    WebFileEvent::Loading(count) => {
                        self.status = format!("Loading {} file(s)...", count);
                    }
                    WebFileEvent::Loaded { files, failed } => {
                        if files.is_empty() && failed > 0 {
                            self.status = format!("Failed to read {} selected file(s).", failed);
                        } else {
                            let items: Vec<InputItem> = files
                                .into_iter()
                                .map(|(name, bytes)| InputItem::from_name_and_bytes(name, bytes))
                                .collect();
                            self.add_items(items);
                            if failed > 0 {
                                self.status
                                    .push_str(&format!(" ({} file(s) could not be read.)", failed));
                            }
                        }
                    }
                }
            }
        }
    }

    fn start_merge(&mut self, _ctx: &egui::Context) {
        if self.items.is_empty() {
            self.status = "Add at least one file before merging.".to_owned();
            return;
        }
        if self.busy {
            return;
        }

        // On web, run synchronously inside the click handler so the browser
        // treats the download as user-initiated (avoids popup/download blocking).
        #[cfg(target_arch = "wasm32")]
        {
            self.busy = true;
            self.status = "Merging...".to_owned();
            let res = merge_to_pdf(&self.items).map_err(|e| format!("{:#}", e));
            self.busy = false;
            match res {
                Ok(bytes) => self.handle_merged_output(bytes),
                Err(err) => self.status = format!("Merge failed: {}", err),
            }
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.busy = true;
            self.status = "Merging...".to_owned();
            let (tx, rx) = std::sync::mpsc::channel();
            self.merged_rx = Some(rx);
            let items = self.items.clone();
            let ctx = _ctx.clone();
            std::thread::spawn(move || {
                let res = merge_to_pdf(&items).map_err(|e| format!("{:#}", e));
                let _ = tx.send(res);
                ctx.request_repaint();
            });
        }
    }

    fn poll_merge_result(&mut self) {
        if let Some(rx) = &self.merged_rx {
            match rx.try_recv() {
                Ok(Ok(bytes)) => {
                    self.busy = false;
                    self.merged_rx = None;
                    self.handle_merged_output(bytes);
                }
                Ok(Err(err)) => {
                    self.busy = false;
                    self.merged_rx = None;
                    self.status = format!("Merge failed: {}", err);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.busy = false;
                    self.merged_rx = None;
                    self.status = "Merge worker disconnected.".to_owned();
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn handle_merged_output(&mut self, bytes: Vec<u8>) {
        let default_name = self.last_output_name.clone();
        let path = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter("PDF", &["pdf"])
            .save_file();
        if let Some(path) = path {
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    self.status = format!("Saved merged PDF to {}", path.display());
                    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                        self.last_output_name = name.to_owned();
                    }
                }
                Err(e) => {
                    self.status = format!("Failed to save file: {}", e);
                }
            }
        } else {
            self.status = "Save cancelled.".to_owned();
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn handle_merged_output(&mut self, bytes: Vec<u8>) {
        // Trigger browser download (or open preview tab on iOS Safari)
        let size = friendly_size(bytes.len());
        match trigger_download(&self.last_output_name, &bytes) {
            Ok(true) => {
                self.status = format!(
                    "Opened {} ({}). Use Share → Save to Files.",
                    self.last_output_name, size
                );
            }
            Ok(false) => {
                self.status = format!("Downloaded {} ({}).", self.last_output_name, size);
            }
            Err(e) => {
                self.status = format!("Failed to download: {}", e);
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        // Native: eframe gives us DroppedFile with path or bytes
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let mut new_items = Vec::new();
        for file in dropped {
            #[cfg(not(target_arch = "wasm32"))]
            let path_opt = file.path.clone();
            #[cfg(target_arch = "wasm32")]
            let path_opt: Option<std::path::PathBuf> = None;

            if let Some(bytes) = file.bytes {
                let name = if !file.name.is_empty() {
                    file.name.clone()
                } else {
                    path_opt
                        .as_ref()
                        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
                        .unwrap_or_else(|| "dropped-file".to_owned())
                };
                new_items.push(InputItem::from_name_and_bytes(name, bytes.to_vec()));
            } else if let Some(path) = path_opt {
                if let Ok(bytes) = std::fs::read(&path) {
                    let name = path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "dropped-file".to_owned());
                    new_items.push(InputItem::from_name_and_bytes(name, bytes));
                }
            }
        }
        if !new_items.is_empty() {
            self.add_items(new_items);
        }
    }
}

impl eframe::App for PdfForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_picked_files();
        self.poll_merge_result();
        self.handle_dropped_files(ctx);

        let selected_id = egui::Id::new("selected_index");
        let mut selected: Option<usize> = ctx.data(|d| d.get_temp(selected_id)).unwrap_or(None);
        if let Some(idx) = selected {
            if idx >= self.items.len() {
                selected = if self.items.is_empty() {
                    None
                } else {
                    Some(self.items.len() - 1)
                };
            }
        }

        let panel_fill = egui::Color32::from_rgb(246, 246, 247);
        let stroke = egui::Color32::from_rgb(220, 220, 222);
        let text = egui::Color32::from_rgb(28, 28, 30);
        let muted = egui::Color32::from_rgb(108, 108, 112);
        let accent = egui::Color32::from_rgb(0, 122, 255);

        let screen = ctx.screen_rect();
        let is_compact = screen.width() < 600.0;
        let is_short = screen.height() < 500.0;
        let margin_x = if is_compact { 12.0 } else { 20.0 };
        let btn_h = if is_compact { 38.0 } else { 28.0 };
        let files_label = format!(
            "{} file{}",
            self.items.len(),
            if self.items.len() == 1 { "" } else { "s" }
        );

        let paint_doc_icon = |ui: &mut egui::Ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                egui::Rounding::same(7.0),
                egui::Color32::from_rgb(235, 242, 255),
            );
            ui.painter().rect_stroke(
                rect,
                egui::Rounding::same(7.0),
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(196, 214, 242)),
            );
            // simple document mark
            let doc =
                egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 6.0), egui::vec2(12.0, 16.0));
            ui.painter().rect_filled(
                doc,
                egui::Rounding::same(2.0),
                egui::Color32::from_rgb(66, 133, 244),
            );
            let fold = egui::pos2(doc.right() - 4.0, doc.top());
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    fold,
                    egui::pos2(doc.right(), doc.top() + 4.0),
                    egui::pos2(doc.right() - 4.0, doc.top() + 4.0),
                ],
                egui::Color32::from_rgb(190, 214, 255),
                egui::Stroke::NONE,
            ));
        };

        // Header
        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(
                        margin_x,
                        if is_compact || is_short { 10.0 } else { 12.0 },
                    ))
                    .stroke(egui::Stroke::new(1.0_f32, stroke)),
            )
            .show(ctx, |ui| {
                if is_compact {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            paint_doc_icon(ui);
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new("PDFForge")
                                    .size(22.0)
                                    .strong()
                                    .color(text),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(&files_label).size(14.0).color(muted),
                                    );
                                },
                            );
                        });
                        if !is_short {
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "Merge PDFs and images into a single document.",
                                    )
                                    .size(13.5)
                                    .color(muted),
                                )
                                .wrap(),
                            );
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        paint_doc_icon(ui);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("PDFForge")
                                    .size(26.0)
                                    .strong()
                                    .color(text),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Merge PDFs and images into a single document.",
                                )
                                .size(16.0)
                                .color(muted),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(&files_label).size(16.0).color(muted));
                        });
                    });
                }
            });

        // Output + status
        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(margin_x, 10.0))
                    .stroke(egui::Stroke::new(1.0_f32, stroke)),
            )
            .show(ctx, |ui| {
                let make_merge_btn = |label: String, enabled: bool, min_size: egui::Vec2| {
                    egui::Button::new(egui::RichText::new(label).size(16.0).strong().color(
                        if enabled {
                            egui::Color32::WHITE
                        } else {
                            egui::Color32::from_rgb(120, 120, 120)
                        },
                    ))
                    .fill(if enabled {
                        accent
                    } else {
                        egui::Color32::from_rgb(226, 226, 228)
                    })
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if enabled {
                            egui::Color32::from_rgb(0, 98, 204)
                        } else {
                            egui::Color32::from_rgb(205, 205, 207)
                        },
                    ))
                    .min_size(min_size)
                    .rounding(egui::Rounding::same(7.0))
                };

                let mut merge_clicked = false;
                let enabled = !self.busy && !self.items.is_empty();

                if is_compact {
                    ui.label(
                        egui::RichText::new("Output filename")
                            .size(13.5)
                            .color(muted),
                    );
                    ui.add_space(4.0);
                    let input_margin = egui::vec2(10.0, 8.0);
                    let input_w = (ui.available_width() - input_margin.x * 2.0).max(80.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.last_output_name)
                            .desired_width(input_w)
                            .margin(input_margin)
                            .hint_text("merged.pdf")
                            .font(egui::TextStyle::Body),
                    );
                    ui.add_space(8.0);
                    let merge_label = if self.busy {
                        "Merging...".to_owned()
                    } else if self.items.is_empty() {
                        "Merge PDF".to_owned()
                    } else {
                        format!("Merge PDF ({})", self.items.len())
                    };
                    let btn_size = egui::vec2(ui.available_width(), 44.0);
                    merge_clicked = ui
                        .add_enabled(enabled, make_merge_btn(merge_label, enabled, btn_size))
                        .clicked();
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Output filename")
                                .size(16.0)
                                .color(muted),
                        );
                        ui.add_space(8.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.last_output_name)
                                .desired_width(260.0)
                                .hint_text("merged.pdf")
                                .font(egui::TextStyle::Body),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let merge_label = if self.busy {
                                "Merging...".to_owned()
                            } else {
                                "Merge PDF".to_owned()
                            };
                            let merge_btn =
                                make_merge_btn(merge_label, enabled, egui::vec2(120.0, 34.0));
                            merge_clicked = ui.add_enabled(enabled, merge_btn).clicked();
                            ui.label(egui::RichText::new(&files_label).size(16.0).color(muted));
                            ui.add_space(8.0);
                        });
                    });
                }

                if merge_clicked {
                    let trimmed = self.last_output_name.trim().to_owned();
                    if trimmed.is_empty() {
                        self.last_output_name = "merged.pdf".to_owned();
                    } else if !trimmed.to_lowercase().ends_with(".pdf") {
                        self.last_output_name = format!("{}.pdf", trimmed);
                    } else {
                        self.last_output_name = trimmed;
                    }
                    self.start_merge(ctx);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    let dot = if self.busy {
                        egui::Color32::from_rgb(245, 159, 10)
                    } else if self.status.to_lowercase().contains("fail")
                        || self.status.to_lowercase().contains("error")
                        || self.status.to_lowercase().contains("cancel")
                    {
                        egui::Color32::from_rgb(220, 53, 69)
                    } else {
                        egui::Color32::from_rgb(52, 199, 89)
                    };
                    let status_size = if is_compact { 13.5 } else { 16.0 };
                    let (r, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, status_size), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.add_space(6.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&self.status)
                                .size(status_size)
                                .color(egui::Color32::from_rgb(72, 72, 74)),
                        )
                        .wrap(),
                    );
                });
            });

        // Main documents workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(
                        margin_x,
                        if is_compact || is_short { 10.0 } else { 14.0 },
                    )),
            )
            .show(ctx, |ui| {
                let mut remove_index: Option<usize> = None;
                let mut add_clicked = false;
                let mut clear_clicked = false;
                let mut move_up_clicked = false;
                let mut move_down_clicked = false;
                let mut add_btn_rect: Option<egui::Rect> = None;
                let mut dropzone_rect: Option<egui::Rect> = None;

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Documents")
                            .size(16.0)
                            .strong()
                            .color(text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add_btn =
                            egui::Button::new(egui::RichText::new("Add files...").size(15.5))
                                .min_size(egui::vec2(0.0, btn_h));
                        let add_resp = ui.add_enabled(!self.busy, add_btn);
                        add_btn_rect = Some(add_resp.rect);
                        if add_resp.clicked() {
                            add_clicked = true;
                        }
                        if !is_compact {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new("Drag files to reorder")
                                    .size(16.0)
                                    .color(muted),
                            );
                        }
                    });
                });
                ui.add_space(8.0);

                ui.horizontal_wrapped(|ui| {
                    let btn_font = if is_compact { 14.5 } else { 16.0 };
                    let small = |label: &str| {
                        egui::Button::new(egui::RichText::new(label).size(btn_font))
                            .min_size(egui::vec2(0.0, btn_h))
                    };
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small("Remove"))
                        .clicked()
                    {
                        if let Some(i) = selected {
                            remove_index = Some(i);
                        }
                    }
                    let up_label = if is_compact { "Up" } else { "Move up" };
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small(up_label))
                        .clicked()
                    {
                        move_up_clicked = true;
                    }
                    let down_label = if is_compact { "Down" } else { "Move down" };
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small(down_label))
                        .clicked()
                    {
                        move_down_clicked = true;
                    }
                    if !is_compact {
                        ui.add_space(4.0);
                    }
                    let clear_label = if is_compact { "Clear" } else { "Clear all" };
                    if ui
                        .add_enabled(!self.busy && !self.items.is_empty(), small(clear_label))
                        .clicked()
                    {
                        clear_clicked = true;
                    }
                });
                if is_compact && self.items.len() > 1 {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Drag the left handle to reorder")
                            .size(12.5)
                            .color(muted),
                    );
                }
                ui.add_space(if is_compact { 8.0 } else { 10.0 });

                let frame = egui::Frame::none()
                    .fill(egui::Color32::from_rgb(255, 255, 255))
                    .stroke(egui::Stroke::new(1.0_f32, stroke))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(0.0));
                frame.show(ui, |ui| {
                    if self.items.is_empty() {
                        let min_h = if is_short { 140.0 } else { 200.0 };
                        let desired = egui::vec2(
                            ui.available_width(),
                            (ui.available_height() - 8.0).max(min_h),
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(desired, egui::Sense::click());
                        dropzone_rect = Some(rect);
                        let bg = if response.hovered() {
                            egui::Color32::from_rgb(250, 252, 255)
                        } else {
                            egui::Color32::from_rgb(252, 252, 253)
                        };
                        ui.painter()
                            .rect_filled(rect, egui::Rounding::same(10.0), bg);
                        ui.painter().rect_stroke(
                            rect,
                            egui::Rounding::same(10.0),
                            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(214, 214, 216)),
                        );

                        let title_text = if is_compact {
                            "Tap to add PDFs or images"
                        } else {
                            "Drop files here to get started"
                        };
                        let subtitle_text = if is_compact {
                            "Files stay on your device"
                        } else {
                            "Click to browse files"
                        };
                        let formats_text = "Supported formats: PDF, JPG, PNG, GIF, BMP, TIFF, WebP";

                        let max_text_w = (rect.width() - 32.0).max(120.0);
                        let title_galley = ui.painter().layout(
                            title_text.to_owned(),
                            egui::FontId::new(
                                if is_compact { 16.0 } else { 17.0 },
                                egui::FontFamily::Name("app-sans-bold".into()),
                            ),
                            egui::Color32::from_rgb(44, 44, 46),
                            max_text_w,
                        );
                        let subtitle_galley = ui.painter().layout(
                            subtitle_text.to_owned(),
                            egui::FontId::new(14.0, egui::FontFamily::Proportional),
                            muted,
                            max_text_w,
                        );
                        let formats_galley = ui.painter().layout(
                            formats_text.to_owned(),
                            egui::FontId::new(
                                if is_compact { 12.5 } else { 13.0 },
                                egui::FontFamily::Proportional,
                            ),
                            egui::Color32::from_rgb(130, 130, 134),
                            max_text_w,
                        );

                        let icon_size = 34.0_f32;
                        let total_h = icon_size
                            + 16.0
                            + title_galley.size().y
                            + 6.0
                            + subtitle_galley.size().y
                            + 12.0
                            + formats_galley.size().y;
                        let mut y = rect.center().y - total_h * 0.5;
                        let cx = rect.center().x;

                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(cx, y + icon_size * 0.5),
                            egui::vec2(icon_size, icon_size),
                        );
                        ui.painter().rect_stroke(
                            icon_rect,
                            egui::Rounding::same(8.0),
                            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(185, 185, 190)),
                        );
                        ui.painter().arrow(
                            egui::pos2(cx, icon_rect.center().y + 10.0),
                            egui::vec2(0.0, -16.0),
                            egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(120, 120, 125)),
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(cx - 8.0, icon_rect.center().y + 8.0),
                                egui::pos2(cx + 8.0, icon_rect.center().y + 8.0),
                            ],
                            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(140, 140, 145)),
                        );
                        y += icon_size + 16.0;

                        let title_size = title_galley.size();
                        ui.painter().galley(
                            egui::pos2(cx - title_size.x * 0.5, y),
                            title_galley,
                            egui::Color32::from_rgb(44, 44, 46),
                        );
                        y += title_size.y + 6.0;

                        let subtitle_size = subtitle_galley.size();
                        ui.painter().galley(
                            egui::pos2(cx - subtitle_size.x * 0.5, y),
                            subtitle_galley,
                            muted,
                        );
                        y += subtitle_size.y + 12.0;

                        let formats_size = formats_galley.size();
                        ui.painter().galley(
                            egui::pos2(cx - formats_size.x * 0.5, y),
                            formats_galley,
                            egui::Color32::from_rgb(130, 130, 134),
                        );

                        if response.clicked() && !self.busy {
                            add_clicked = true;
                        }
                    } else {
                        // Shared desktop column layout for header + rows so values line up.
                        let handle_w = 32.0_f32;
                        let num_w = 48.0_f32;
                        let type_w = 92.0_f32;
                        let size_w = 112.0_f32;
                        let col_gap = 12.0_f32;
                        let row_margin_x = 14.0_f32;

                        if !is_compact {
                            let row_w = (ui.available_width() - 2.0).max(320.0);
                            let name_w = (row_w
                                - (row_margin_x * 2.0)
                                - handle_w
                                - num_w
                                - type_w
                                - size_w
                                - (col_gap * 4.0))
                                .max(160.0);

                            egui::Frame::none()
                                .fill(egui::Color32::from_rgb(250, 250, 251))
                                .inner_margin(egui::Margin::symmetric(row_margin_x, 10.0))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = col_gap;
                                    ui.horizontal(|ui| {
                                        ui.add_sized(
                                            [handle_w, 20.0],
                                            egui::Label::new(egui::RichText::new("").size(11.0)),
                                        );
                                        ui.add_sized(
                                            [num_w, 20.0],
                                            egui::Label::new(
                                                egui::RichText::new("#")
                                                    .size(13.5)
                                                    .color(muted)
                                                    .strong(),
                                            ),
                                        );
                                        ui.add_sized(
                                            [name_w, 20.0],
                                            egui::Label::new(
                                                egui::RichText::new("Name")
                                                    .size(13.5)
                                                    .color(muted)
                                                    .strong(),
                                            ),
                                        );
                                        ui.add_sized(
                                            [type_w, 20.0],
                                            egui::Label::new(
                                                egui::RichText::new("Type")
                                                    .size(13.5)
                                                    .color(muted)
                                                    .strong(),
                                            ),
                                        );
                                        ui.add_sized(
                                            [size_w, 20.0],
                                            egui::Label::new(
                                                egui::RichText::new("Size")
                                                    .size(13.5)
                                                    .color(muted)
                                                    .strong(),
                                            ),
                                        );
                                    });
                                });
                            ui.separator();
                        }

                        egui::ScrollArea::vertical()
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                let mut to_select: Option<usize> = selected;
                                let mut hover_target: Option<(usize, bool)> = None; // (index, insert_after)
                                let pointer = ui
                                    .input(|inp| {
                                        inp.pointer
                                            .interact_pos()
                                            .or_else(|| inp.pointer.latest_pos())
                                    })
                                    .or_else(|| ui.ctx().pointer_hover_pos());
                                let released = ui.input(|inp| inp.pointer.any_released());

                                let draw_drag_handle =
                                    |ui: &mut egui::Ui,
                                     size: egui::Vec2,
                                     is_drag_source: bool,
                                     idx: usize,
                                     drag_row: &mut Option<usize>,
                                     to_select: &mut Option<usize>| {
                                        let (handle_rect, handle_resp) = ui.allocate_exact_size(
                                            size,
                                            egui::Sense::click_and_drag(),
                                        );
                                        let handle_color = if handle_resp.hovered()
                                            || handle_resp.dragged()
                                            || is_drag_source
                                        {
                                            egui::Color32::from_rgb(85, 85, 90)
                                        } else {
                                            egui::Color32::from_rgb(150, 150, 155)
                                        };
                                        for dy in [-4.5_f32, 0.0_f32, 4.5_f32] {
                                            let y = handle_rect.center().y + dy;
                                            let inset = if is_compact { 9.0 } else { 7.0 };
                                            ui.painter().line_segment(
                                                [
                                                    egui::pos2(handle_rect.left() + inset, y),
                                                    egui::pos2(handle_rect.right() - inset, y),
                                                ],
                                                egui::Stroke::new(1.6_f32, handle_color),
                                            );
                                        }
                                        if handle_resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                        }
                                        if handle_resp.drag_started() {
                                            *drag_row = Some(idx);
                                            *to_select = Some(idx);
                                        }
                                        if handle_resp.dragged() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                        }
                                        handle_resp.on_hover_text("Drag to reorder");
                                        handle_rect
                                    };

                                for (i, item) in self.items.iter().enumerate() {
                                    let kind_label = match item.kind {
                                        crate::merge::InputKind::Image => "Image",
                                        crate::merge::InputKind::Pdf => "PDF",
                                        crate::merge::InputKind::Unsupported => "File",
                                    };
                                    let type_color = match item.kind {
                                        crate::merge::InputKind::Pdf => {
                                            egui::Color32::from_rgb(88, 86, 214)
                                        }
                                        crate::merge::InputKind::Image => {
                                            egui::Color32::from_rgb(52, 131, 98)
                                        }
                                        crate::merge::InputKind::Unsupported => {
                                            egui::Color32::from_rgb(180, 80, 80)
                                        }
                                    };
                                    let is_selected = selected == Some(i);
                                    let is_drag_source = self.drag_row == Some(i);
                                    let row_fill = if is_selected {
                                        egui::Color32::from_rgb(234, 243, 255)
                                    } else if is_drag_source {
                                        egui::Color32::from_rgb(240, 244, 250)
                                    } else {
                                        egui::Color32::from_rgb(255, 255, 255)
                                    };

                                    let row_margin = if is_compact {
                                        egui::Margin::symmetric(10.0, 8.0)
                                    } else {
                                        egui::Margin::symmetric(row_margin_x, 10.0)
                                    };

                                    let frame_resp = egui::Frame::none()
                                        .fill(row_fill)
                                        .stroke(if is_selected {
                                            egui::Stroke::new(
                                                1.0_f32,
                                                egui::Color32::from_rgb(175, 206, 245),
                                            )
                                        } else {
                                            egui::Stroke::NONE
                                        })
                                        .inner_margin(row_margin)
                                        .show(ui, |ui| {
                                            if is_compact {
                                                ui.spacing_mut().item_spacing.x = 10.0;
                                                ui.horizontal(|ui| {
                                                    let handle_rect = draw_drag_handle(
                                                        ui,
                                                        egui::vec2(36.0, 44.0),
                                                        is_drag_source,
                                                        i,
                                                        &mut self.drag_row,
                                                        &mut to_select,
                                                    );
                                                    let avail_w = ui.available_width().max(80.0);
                                                    let max_chars =
                                                        ((avail_w / 7.8) as usize).max(12);
                                                    let shown_name =
                                                        display_name(&item.name, max_chars);
                                                    let hover_name =
                                                        sanitize_display_text(&item.name);

                                                    let body_resp = ui
                                                        .vertical(|ui| {
                                                            ui.spacing_mut().item_spacing.y = 3.0;
                                                            let name_resp = ui.add_sized(
                                                                [avail_w, 20.0],
                                                                egui::Label::new(
                                                                    egui::RichText::new(shown_name)
                                                                        .size(15.0)
                                                                        .color(text),
                                                                )
                                                                .truncate()
                                                                .sense(egui::Sense::click()),
                                                            );
                                                            if name_resp.clicked() {
                                                                to_select = Some(i);
                                                            }
                                                            name_resp.on_hover_text(hover_name);

                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x =
                                                                    6.0;
                                                                ui.label(
                                                                    egui::RichText::new(format!(
                                                                        "#{}",
                                                                        i + 1
                                                                    ))
                                                                    .size(13.0)
                                                                    .color(muted),
                                                                );
                                                                ui.label(
                                                                    egui::RichText::new("·")
                                                                        .size(13.0)
                                                                        .color(muted),
                                                                );
                                                                ui.label(
                                                                    egui::RichText::new(kind_label)
                                                                        .size(13.0)
                                                                        .color(type_color),
                                                                );
                                                                ui.label(
                                                                    egui::RichText::new("·")
                                                                        .size(13.0)
                                                                        .color(muted),
                                                                );
                                                                ui.label(
                                                                    egui::RichText::new(
                                                                        friendly_size(
                                                                            item.bytes.len(),
                                                                        ),
                                                                    )
                                                                    .size(13.0)
                                                                    .color(muted),
                                                                );
                                                            });
                                                        })
                                                        .response;

                                                    let tap_rect = egui::Rect::from_min_max(
                                                        egui::pos2(
                                                            handle_rect.right() + 4.0,
                                                            body_resp.rect.top(),
                                                        ),
                                                        body_resp.rect.max,
                                                    );
                                                    if ui
                                                        .interact(
                                                            tap_rect,
                                                            ui.id().with(("row_tap", i)),
                                                            egui::Sense::click(),
                                                        )
                                                        .clicked()
                                                    {
                                                        to_select = Some(i);
                                                    }
                                                });
                                            } else {
                                                ui.spacing_mut().item_spacing.x = col_gap;
                                                ui.horizontal(|ui| {
                                                    draw_drag_handle(
                                                        ui,
                                                        egui::vec2(handle_w, 22.0),
                                                        is_drag_source,
                                                        i,
                                                        &mut self.drag_row,
                                                        &mut to_select,
                                                    );

                                                    ui.add_sized(
                                                        [num_w, 20.0],
                                                        egui::Label::new(
                                                            egui::RichText::new(format!(
                                                                "{}",
                                                                i + 1
                                                            ))
                                                            .size(16.0)
                                                            .color(muted),
                                                        ),
                                                    );

                                                    let name_w = (ui.available_width()
                                                        - (type_w + size_w + col_gap * 2.0))
                                                        .max(120.0);
                                                    let max_chars =
                                                        ((name_w / 7.8) as usize).max(8);
                                                    let shown_name =
                                                        display_name(&item.name, max_chars);
                                                    let hover_name =
                                                        sanitize_display_text(&item.name);
                                                    let name_resp = ui.add_sized(
                                                        [name_w, 20.0],
                                                        egui::Label::new(
                                                            egui::RichText::new(shown_name)
                                                                .size(16.0)
                                                                .color(text),
                                                        )
                                                        .truncate()
                                                        .sense(egui::Sense::click()),
                                                    );
                                                    if name_resp.clicked() {
                                                        to_select = Some(i);
                                                    }
                                                    name_resp.on_hover_text(hover_name);

                                                    ui.add_sized(
                                                        [type_w, 20.0],
                                                        egui::Label::new(
                                                            egui::RichText::new(kind_label)
                                                                .size(16.0)
                                                                .color(type_color),
                                                        ),
                                                    );
                                                    ui.add_sized(
                                                        [size_w, 20.0],
                                                        egui::Label::new(
                                                            egui::RichText::new(friendly_size(
                                                                item.bytes.len(),
                                                            ))
                                                            .size(16.0)
                                                            .color(muted),
                                                        ),
                                                    );
                                                });
                                            }
                                        });

                                    let row_rect = frame_resp.response.rect;
                                    if self.drag_row.is_some() {
                                        if let Some(pointer) = pointer {
                                            // Allow dropping near rows, or above the first / below the last row.
                                            let in_row = row_rect
                                                .expand2(egui::vec2(0.0, 2.0))
                                                .contains(pointer);
                                            let in_list_x = pointer.x >= row_rect.left() - 12.0
                                                && pointer.x <= row_rect.right() + 12.0;
                                            let above_first =
                                                i == 0 && in_list_x && pointer.y < row_rect.top();
                                            let below_last = i + 1 == self.items.len()
                                                && in_list_x
                                                && pointer.y > row_rect.bottom();
                                            if in_row || above_first || below_last {
                                                let insert_after = if above_first {
                                                    false
                                                } else if below_last {
                                                    true
                                                } else {
                                                    pointer.y >= row_rect.center().y
                                                };
                                                hover_target = Some((i, insert_after));
                                                let y = if insert_after {
                                                    row_rect.bottom()
                                                } else {
                                                    row_rect.top()
                                                };
                                                let line_w =
                                                    if is_compact { 2.5_f32 } else { 2.0_f32 };
                                                ui.painter().line_segment(
                                                    [
                                                        egui::pos2(row_rect.left() + 10.0, y),
                                                        egui::pos2(row_rect.right() - 10.0, y),
                                                    ],
                                                    egui::Stroke::new(line_w, accent),
                                                );
                                            }
                                        }
                                    }

                                    let y = ui.min_rect().bottom();
                                    let rect = ui.max_rect();
                                    ui.painter().line_segment(
                                        [
                                            egui::pos2(rect.left() + 12.0, y),
                                            egui::pos2(rect.right() - 12.0, y),
                                        ],
                                        egui::Stroke::new(
                                            1.0_f32,
                                            egui::Color32::from_rgb(238, 238, 240),
                                        ),
                                    );
                                    ui.add_space(1.0);
                                }

                                // Apply drag reorder on release
                                if released {
                                    if let (Some(from), Some((target, insert_after))) =
                                        (self.drag_row, hover_target)
                                    {
                                        if from < self.items.len() && target < self.items.len() {
                                            let mut insert_at =
                                                if insert_after { target + 1 } else { target };
                                            if from < insert_at {
                                                insert_at -= 1;
                                            }
                                            insert_at =
                                                insert_at.min(self.items.len().saturating_sub(1));
                                            if from != insert_at {
                                                let item = self.items.remove(from);
                                                let insert_at = insert_at.min(self.items.len());
                                                self.items.insert(insert_at, item);
                                                selected = Some(insert_at);
                                                to_select = selected;
                                                self.status = "Reordered files.".to_owned();
                                            }
                                        }
                                    }
                                    self.drag_row = None;
                                }

                                selected = to_select;
                            });
                    }
                });

                // Apply control actions after UI
                #[cfg(not(target_arch = "wasm32"))]
                if add_clicked {
                    self.pick_files(ctx);
                }
                if clear_clicked {
                    self.clear(&mut selected);
                }
                if move_up_clicked {
                    self.move_item(&mut selected, true);
                }
                if move_down_clicked {
                    self.move_item(&mut selected, false);
                }
                if let Some(i) = remove_index {
                    selected = Some(i);
                    self.remove_selected(&mut selected);
                }

                #[cfg(target_arch = "wasm32")]
                if let Some(overlay) = &mut self.web_file_overlay {
                    overlay.sync(ctx, add_btn_rect, dropzone_rect, !self.busy);
                }
                #[cfg(not(target_arch = "wasm32"))]
                let _ = (add_btn_rect, dropzone_rect);
            });

        ctx.data_mut(|d| d.insert_temp(selected_id, selected));
    }
}
fn sanitize_display_text(name: &str) -> String {
    name.chars()
        .map(|c| {
            match c {
                // Common macOS locale separators/spaces that may be missing from fonts.
                '\u{202F}' | '\u{00A0}' | '\u{2007}' | '\u{2009}' | '\u{200A}' | '\u{2060}' => ' ',
                // Replace other control/format chars with a visible-safe space.
                _ if c.is_control() || c.is_whitespace() && c != ' ' => ' ',
                _ => c,
            }
        })
        .collect()
}

fn display_name(name: &str, max_chars: usize) -> String {
    let clean = sanitize_display_text(name);
    let count = clean.chars().count();
    if count <= max_chars {
        return clean;
    }
    if max_chars <= 3 {
        return "...".to_string();
    }
    // Keep the end (extension) visible when possible.
    let keep_end = (max_chars / 3)
        .clamp(4, 12)
        .min(max_chars.saturating_sub(4));
    let keep_start = max_chars.saturating_sub(keep_end + 3);
    let start: String = clean.chars().take(keep_start).collect();
    let tail: String = clean.chars().skip(count.saturating_sub(keep_end)).collect();
    format!("{}...{}", start, tail)
}

#[cfg(target_arch = "wasm32")]
fn trigger_download(filename: &str, bytes: &[u8]) -> Result<bool, String> {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;

    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let body = document.body().ok_or("no body")?;

    let uint8 = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::new();
    parts.push(&uint8);

    let props = web_sys::BlobPropertyBag::new();
    props.set_type("application/pdf");
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &props)
        .map_err(|e| format!("blob error: {:?}", e))?;

    let url = web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| format!("url error: {:?}", e))?;

    let navigator = window.navigator();
    let ua = navigator.user_agent().unwrap_or_default();
    let is_ios = ua.contains("iPhone")
        || ua.contains("iPad")
        || ua.contains("iPod")
        || (ua.contains("Macintosh") && navigator.max_touch_points() > 1);

    let opened_ios =
        is_ios && matches!(window.open_with_url_and_target(&url, "_blank"), Ok(Some(_)));

    if !opened_ios {
        let a = document
            .create_element("a")
            .map_err(|e| format!("create_element: {:?}", e))?
            .dyn_into::<web_sys::HtmlAnchorElement>()
            .map_err(|_| "not an anchor".to_string())?;
        a.set_href(&url);
        a.set_download(filename);
        a.style().set_property("display", "none").ok();
        body.append_child(&a)
            .map_err(|e| format!("append: {:?}", e))?;
        a.click();
        a.remove();
    }

    // Delay revoking the object URL so mobile browsers finish reading the blob
    // (longer on iOS where the user previews in a new tab before saving/sharing).
    let revoke_ms = if opened_ios { 60_000 } else { 5_000 };
    let url_to_revoke = url.clone();
    let cb = Closure::once_into_js(move || {
        web_sys::Url::revoke_object_url(&url_to_revoke).ok();
    });
    if let Some(func) = cb.dyn_ref::<js_sys::Function>() {
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(func, revoke_ms)
            .ok();
    }
    Ok(opened_ios)
}

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct OverlayGeom {
    visible: bool,
    left_px10: i32,
    top_px10: i32,
    width_px10: i32,
    height_px10: i32,
}

#[cfg(target_arch = "wasm32")]
struct FileInputTarget {
    label: web_sys::HtmlLabelElement,
    input: web_sys::HtmlInputElement,
    last_geom: OverlayGeom,
}

#[cfg(target_arch = "wasm32")]
struct WebFileOverlay {
    button: FileInputTarget,
    dropzone: FileInputTarget,
    _change_cbs: Vec<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>>,
    stop_drop_cb: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
}

#[cfg(target_arch = "wasm32")]
impl WebFileOverlay {
    fn new(
        ctx: &egui::Context,
        tx: std::sync::mpsc::Sender<WebFileEvent>,
    ) -> Result<Self, wasm_bindgen::JsValue> {
        use wasm_bindgen::closure::Closure;

        let window =
            web_sys::window().ok_or_else(|| wasm_bindgen::JsValue::from_str("no window"))?;
        let document = window
            .document()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("no document"))?;
        let body = document
            .body()
            .ok_or_else(|| wasm_bindgen::JsValue::from_str("no body"))?;

        let stop_drop_cb = Closure::wrap(Box::new(|ev: web_sys::Event| {
            ev.stop_propagation();
        }) as Box<dyn FnMut(web_sys::Event)>);

        let mut change_cbs = Vec::new();

        let button = create_file_input_target(
            &document,
            &body,
            "Add files",
            ctx,
            &tx,
            &stop_drop_cb,
            &mut change_cbs,
        )?;
        let dropzone = create_file_input_target(
            &document,
            &body,
            "Tap to add PDFs or images",
            ctx,
            &tx,
            &stop_drop_cb,
            &mut change_cbs,
        )?;

        Ok(Self {
            button,
            dropzone,
            _change_cbs: change_cbs,
            stop_drop_cb,
        })
    }

    fn sync(
        &mut self,
        ctx: &egui::Context,
        add_btn_rect: Option<egui::Rect>,
        dropzone_rect: Option<egui::Rect>,
        enabled: bool,
    ) {
        let metrics = canvas_metrics(ctx);
        sync_target(&mut self.button, add_btn_rect, enabled, metrics.as_ref());
        sync_target(&mut self.dropzone, dropzone_rect, enabled, metrics.as_ref());
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for WebFileOverlay {
    fn drop(&mut self) {
        use wasm_bindgen::JsCast;

        let stop_fn = self.stop_drop_cb.as_ref().unchecked_ref();
        for target in [&self.button, &self.dropzone] {
            target.input.set_onchange(None);
            target
                .input
                .remove_event_listener_with_callback("drop", stop_fn)
                .ok();
            target.label.remove();
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct CanvasMetrics {
    offset_x: f64,
    offset_y: f64,
    screen_left: f64,
    screen_top: f64,
    scale_x: f64,
    scale_y: f64,
}

#[cfg(target_arch = "wasm32")]
fn canvas_metrics(ctx: &egui::Context) -> Option<CanvasMetrics> {
    let window = web_sys::window()?;
    let document = window.document()?;
    let body = document.body()?;
    let canvas = document.get_element_by_id("the_canvas_id")?;

    let br = body.get_bounding_client_rect();
    let cr = canvas.get_bounding_client_rect();
    let screen = ctx.screen_rect();
    if screen.width() <= 0.0 || screen.height() <= 0.0 || cr.width() <= 0.0 || cr.height() <= 0.0 {
        return None;
    }

    Some(CanvasMetrics {
        offset_x: cr.left() - br.left(),
        offset_y: cr.top() - br.top(),
        screen_left: screen.left() as f64,
        screen_top: screen.top() as f64,
        scale_x: cr.width() / screen.width() as f64,
        scale_y: cr.height() / screen.height() as f64,
    })
}

#[cfg(target_arch = "wasm32")]
fn sync_target(
    target: &mut FileInputTarget,
    rect: Option<egui::Rect>,
    enabled: bool,
    metrics: Option<&CanvasMetrics>,
) {
    let next = match (rect, metrics, enabled) {
        (Some(r), Some(m), true) if r.width() > 0.0 && r.height() > 0.0 => OverlayGeom {
            visible: true,
            left_px10: ((m.offset_x + (r.left() as f64 - m.screen_left) * m.scale_x) * 10.0).round()
                as i32,
            top_px10: ((m.offset_y + (r.top() as f64 - m.screen_top) * m.scale_y) * 10.0).round()
                as i32,
            width_px10: (r.width() as f64 * m.scale_x * 10.0).round() as i32,
            height_px10: (r.height() as f64 * m.scale_y * 10.0).round() as i32,
        },
        _ => OverlayGeom::default(),
    };

    if next == target.last_geom {
        return;
    }
    target.last_geom = next;

    let style = target.label.style();
    if next.visible {
        target.input.set_disabled(false);
        style.set_property("display", "block").ok();
        style.set_property("pointer-events", "auto").ok();
        style
            .set_property("left", &format!("{:.1}px", next.left_px10 as f64 / 10.0))
            .ok();
        style
            .set_property("top", &format!("{:.1}px", next.top_px10 as f64 / 10.0))
            .ok();
        style
            .set_property("width", &format!("{:.1}px", next.width_px10 as f64 / 10.0))
            .ok();
        style
            .set_property(
                "height",
                &format!("{:.1}px", next.height_px10 as f64 / 10.0),
            )
            .ok();
    } else {
        target.input.set_disabled(true);
        style.set_property("display", "none").ok();
        style.set_property("pointer-events", "none").ok();
    }
}

#[cfg(target_arch = "wasm32")]
fn create_file_input_target(
    document: &web_sys::Document,
    body: &web_sys::HtmlElement,
    aria_label: &str,
    ctx: &egui::Context,
    tx: &std::sync::mpsc::Sender<WebFileEvent>,
    stop_drop_cb: &wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
    change_cbs: &mut Vec<wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>>,
) -> Result<FileInputTarget, wasm_bindgen::JsValue> {
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    let label: web_sys::HtmlLabelElement = document.create_element("label")?.dyn_into()?;
    let lstyle = label.style();
    lstyle.set_property("position", "absolute")?;
    lstyle.set_property("z-index", "10")?;
    lstyle.set_property("display", "none")?;
    lstyle.set_property("margin", "0")?;
    lstyle.set_property("padding", "0")?;
    lstyle.set_property("border", "0")?;
    lstyle.set_property("background", "transparent")?;
    lstyle.set_property("cursor", "pointer")?;
    lstyle.set_property("overflow", "hidden")?;
    lstyle.set_property("box-sizing", "border-box")?;
    lstyle.set_property("touch-action", "manipulation")?;
    lstyle.set_property("-webkit-tap-highlight-color", "transparent")?;
    lstyle.set_property("pointer-events", "none")?;

    let input: web_sys::HtmlInputElement = document.create_element("input")?.dyn_into()?;
    input.set_type("file");
    input.set_multiple(true);
    input.set_accept(WEB_FILE_ACCEPT);
    input.set_disabled(true);
    input.set_attribute("aria-label", aria_label)?;
    input.set_attribute("tabindex", "-1")?;

    // Use opacity: 0 (not display: none) so iOS Safari and mobile WebViews open the
    // picker directly from the user's real tap without needing a synthetic .click().
    let istyle = input.style();
    istyle.set_property("position", "absolute")?;
    istyle.set_property("top", "0")?;
    istyle.set_property("left", "0")?;
    istyle.set_property("width", "100%")?;
    istyle.set_property("height", "100%")?;
    istyle.set_property("opacity", "0")?;
    istyle.set_property("margin", "0")?;
    istyle.set_property("padding", "0")?;
    istyle.set_property("border", "0")?;
    istyle.set_property("background", "transparent")?;
    istyle.set_property("font-size", "16px")?;
    istyle.set_property("cursor", "pointer")?;
    istyle.set_property("overflow", "hidden")?;
    istyle.set_property("box-sizing", "border-box")?;
    istyle.set_property("touch-action", "manipulation")?;
    istyle.set_property("-webkit-tap-highlight-color", "transparent")?;
    istyle.set_property("-webkit-appearance", "none")?;
    istyle.set_property("appearance", "none")?;

    input.add_event_listener_with_callback("drop", stop_drop_cb.as_ref().unchecked_ref())?;

    let input_for_cb = input.clone();
    let tx = tx.clone();
    let ctx = ctx.clone();
    let change_cb = Closure::wrap(Box::new(move |_ev: web_sys::Event| {
        let Some(file_list) = input_for_cb.files() else {
            return;
        };
        let mut selected = Vec::with_capacity(file_list.length() as usize);
        for i in 0..file_list.length() {
            if let Some(file) = file_list.get(i) {
                selected.push(file);
            }
        }
        // Reset immediately so the same file can be selected again later.
        input_for_cb.set_value("");
        if selected.is_empty() {
            return;
        }

        let _ = tx.send(WebFileEvent::Loading(selected.len()));
        ctx.request_repaint();

        let tx = tx.clone();
        let ctx = ctx.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let mut files = Vec::with_capacity(selected.len());
            let mut failed = 0usize;
            for file in selected {
                let raw_name = file.name();
                let mime = file.type_();
                let name = file_name_with_mime_fallback(raw_name, &mime);
                match read_web_file_bytes(&file).await {
                    Ok(bytes) => files.push((name, bytes)),
                    Err(_) => failed += 1,
                }
            }
            let _ = tx.send(WebFileEvent::Loaded { files, failed });
            ctx.request_repaint();
        });
    }) as Box<dyn FnMut(web_sys::Event)>);

    input.set_onchange(Some(change_cb.as_ref().unchecked_ref()));
    change_cbs.push(change_cb);

    label.append_child(&input)?;
    body.append_child(&label)?;

    Ok(FileInputTarget {
        label,
        input,
        last_geom: OverlayGeom::default(),
    })
}

#[cfg(target_arch = "wasm32")]
async fn read_web_file_bytes(file: &web_sys::File) -> Result<Vec<u8>, wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;

    let promise = file.array_buffer();
    let js_value = wasm_bindgen_futures::JsFuture::from(promise).await?;
    let buffer: js_sys::ArrayBuffer = js_value.dyn_into()?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

#[cfg(target_arch = "wasm32")]
fn file_name_with_mime_fallback(name: String, mime: &str) -> String {
    if is_supported_name(&name) {
        return name;
    }
    let mime_lower = mime.to_lowercase();
    let ext = match mime_lower.as_str() {
        "application/pdf" => Some("pdf"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/gif" => Some("gif"),
        "image/bmp" | "image/x-ms-bmp" => Some("bmp"),
        "image/tiff" => Some("tiff"),
        "image/webp" => Some("webp"),
        _ => None,
    };
    match ext {
        Some(ext) if name.is_empty() => format!("file.{ext}"),
        Some(ext) => format!("{name}.{ext}"),
        None => name,
    }
}
