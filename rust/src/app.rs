use crate::merge::{friendly_size, is_supported_name, merge_to_pdf, InputItem};
use eframe::egui;
type PickedFiles = Vec<(String, Vec<u8>)>;

#[derive(Default)]
pub struct PdfForgeApp {
    items: Vec<InputItem>,
    status: String,
    busy: bool,
    last_output_name: String,
    // Channel for async file pick results (native/web)
    #[cfg(not(target_arch = "wasm32"))]
    picked_files_rx: Option<std::sync::mpsc::Receiver<PickedFiles>>,
    #[cfg(target_arch = "wasm32")]
    picked_files_rx: Option<std::sync::mpsc::Receiver<Vec<(String, Vec<u8>)>>>,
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

        Self {
            status: "Add files to get started.".to_owned(),
            last_output_name: "merged.pdf".to_owned(),
            ..Default::default()
        }
    }

    fn add_items(&mut self, mut new_items: Vec<InputItem>) {
        let mut added = 0usize;
        for item in new_items.drain(..) {
            if is_supported_name(&item.name) {
                self.items.push(item);
                added += 1;
            }
        }
        if added > 0 {
            self.status = format!("Added {} file(s). Total: {}.", added, self.items.len());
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

    fn pick_files(&mut self, ctx: &egui::Context) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.picked_files_rx = Some(rx);
        let ctx = ctx.clone();

        #[cfg(not(target_arch = "wasm32"))]
        {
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

        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                let handles = rfd::AsyncFileDialog::new()
                    .add_filter(
                        "PDF and images",
                        &[
                            "pdf", "jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp",
                        ],
                    )
                    .pick_files()
                    .await;
                let mut out = Vec::new();
                if let Some(handles) = handles {
                    for h in handles {
                        let name = h.file_name();
                        let bytes = h.read().await;
                        out.push((name, bytes));
                    }
                }
                let _ = tx.send(out);
                ctx.request_repaint();
            });
        }
    }

    fn poll_picked_files(&mut self) {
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
        // Trigger browser download
        match trigger_download(&self.last_output_name, &bytes) {
            Ok(()) => {
                self.status = format!(
                    "Downloaded {} ({} bytes).",
                    self.last_output_name,
                    bytes.len()
                );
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

        // Header
        egui::TopBottomPanel::top("top_panel")
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(20.0, 12.0))
                    .stroke(egui::Stroke::new(1.0_f32, stroke)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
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
                    let doc = egui::Rect::from_min_size(
                        rect.min + egui::vec2(8.0, 6.0),
                        egui::vec2(12.0, 16.0),
                    );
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

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("PDFForge")
                                .size(26.0)
                                .strong()
                                .color(text),
                        );
                        ui.label(
                            egui::RichText::new("Merge PDFs and images into a single document.")
                                .size(16.0)
                                .color(muted),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} file{}",
                                self.items.len(),
                                if self.items.len() == 1 { "" } else { "s" }
                            ))
                            .size(16.0)
                            .color(muted),
                        );
                    });
                });
            });

        // Output + status
        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(20.0, 10.0))
                    .stroke(egui::Stroke::new(1.0_f32, stroke)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Output filename")
                            .size(16.0)
                            .color(muted),
                    );
                    ui.add_space(8.0);
                    let out_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.last_output_name)
                            .desired_width(260.0)
                            .hint_text("merged.pdf")
                            .font(egui::TextStyle::Body),
                    );
                    let _ = out_resp;

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let merge_label = if self.busy { "Merging..." } else { "Merge PDF" };
                        let enabled = !self.busy && !self.items.is_empty();
                        let merge_btn = egui::Button::new(
                            egui::RichText::new(merge_label).size(16.0).strong().color(
                                if enabled {
                                    egui::Color32::WHITE
                                } else {
                                    egui::Color32::from_rgb(120, 120, 120)
                                },
                            ),
                        )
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
                        .min_size(egui::vec2(120.0, 34.0))
                        .rounding(egui::Rounding::same(7.0));

                        let merge_clicked = ui.add_enabled(enabled, merge_btn).clicked();
                        ui.label(
                            egui::RichText::new(format!(
                                "{} file{}",
                                self.items.len(),
                                if self.items.len() == 1 { "" } else { "s" }
                            ))
                            .size(16.0)
                            .color(muted),
                        );
                        ui.add_space(8.0);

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
                    });
                });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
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
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot);
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(&self.status)
                            .size(16.0)
                            .color(egui::Color32::from_rgb(72, 72, 74)),
                    );
                });
            });

        // Main documents workspace
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin::symmetric(20.0, 14.0)),
            )
            .show(ctx, |ui| {
                let mut remove_index: Option<usize> = None;
                let mut add_clicked = false;
                let mut clear_clicked = false;
                let mut move_up_clicked = false;
                let mut move_down_clicked = false;

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Documents")
                            .size(16.0)
                            .strong()
                            .color(text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                !self.busy,
                                egui::Button::new(egui::RichText::new("Add files...").size(16.0)),
                            )
                            .clicked()
                        {
                            add_clicked = true;
                        }
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Drag files to reorder")
                                .size(16.0)
                                .color(muted),
                        );
                    });
                });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let small = |label: &str| {
                        egui::Button::new(egui::RichText::new(label).size(16.0))
                            .min_size(egui::vec2(0.0, 28.0))
                    };
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small("Remove"))
                        .clicked()
                    {
                        if let Some(i) = selected {
                            remove_index = Some(i);
                        }
                    }
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small("Move up"))
                        .clicked()
                    {
                        move_up_clicked = true;
                    }
                    if ui
                        .add_enabled(!self.busy && selected.is_some(), small("Move down"))
                        .clicked()
                    {
                        move_down_clicked = true;
                    }
                    ui.add_space(4.0);
                    if ui
                        .add_enabled(!self.busy && !self.items.is_empty(), small("Clear all"))
                        .clicked()
                    {
                        clear_clicked = true;
                    }
                });
                ui.add_space(10.0);

                let frame = egui::Frame::none()
                    .fill(egui::Color32::from_rgb(255, 255, 255))
                    .stroke(egui::Stroke::new(1.0_f32, stroke))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(0.0));
                frame.show(ui, |ui| {
                    if self.items.is_empty() {
                        let desired = egui::vec2(
                            ui.available_width(),
                            (ui.available_height() - 8.0).max(220.0),
                        );
                        let (rect, response) =
                            ui.allocate_exact_size(desired, egui::Sense::click());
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
                        let center = rect.center();
                        let icon_rect = egui::Rect::from_center_size(
                            egui::pos2(center.x, center.y - 34.0),
                            egui::vec2(34.0, 34.0),
                        );
                        ui.painter().rect_stroke(
                            icon_rect,
                            egui::Rounding::same(8.0),
                            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(185, 185, 190)),
                        );
                        ui.painter().arrow(
                            egui::pos2(center.x, center.y - 24.0),
                            egui::vec2(0.0, -16.0),
                            egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(120, 120, 125)),
                        );
                        ui.painter().line_segment(
                            [
                                egui::pos2(center.x - 8.0, center.y - 26.0),
                                egui::pos2(center.x + 8.0, center.y - 26.0),
                            ],
                            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(140, 140, 145)),
                        );
                        ui.painter().text(
                            egui::pos2(center.x, center.y + 4.0),
                            egui::Align2::CENTER_CENTER,
                            "Drop files here to get started",
                            egui::FontId::new(17.0, egui::FontFamily::Name("app-sans-bold".into())),
                            egui::Color32::from_rgb(44, 44, 46),
                        );
                        ui.painter().text(
                            egui::pos2(center.x, center.y + 26.0),
                            egui::Align2::CENTER_CENTER,
                            "Click to browse files",
                            egui::FontId::new(14.0, egui::FontFamily::Proportional),
                            muted,
                        );
                        ui.painter().text(
                            egui::pos2(center.x, center.y + 52.0),
                            egui::Align2::CENTER_CENTER,
                            "Supported formats: PDF, JPG, PNG, GIF, BMP, TIFF, WebP",
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            egui::Color32::from_rgb(130, 130, 134),
                        );
                        if response.clicked() && !self.busy {
                            add_clicked = true;
                        }
                    } else {
                        // Shared column layout for header + rows so values line up.
                        let handle_w = 32.0_f32;
                        let num_w = 48.0_f32;
                        let type_w = 92.0_f32;
                        let size_w = 112.0_f32;
                        let col_gap = 12.0_f32;
                        let row_margin_x = 14.0_f32;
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

                        egui::ScrollArea::vertical()
                            .auto_shrink([false; 2])
                            .show(ui, |ui| {
                                let mut to_select: Option<usize> = selected;
                                let mut hover_target: Option<(usize, bool)> = None; // (index, insert_after)
                                let pointer = ui.ctx().pointer_hover_pos();
                                let released = ui.input(|inp| inp.pointer.any_released());

                                for (i, item) in self.items.iter().enumerate() {
                                    let kind_label = match item.kind {
                                        crate::merge::InputKind::Image => "Image",
                                        crate::merge::InputKind::Pdf => "PDF",
                                        crate::merge::InputKind::Unsupported => "File",
                                    };
                                    let is_selected = selected == Some(i);
                                    let is_drag_source = self.drag_row == Some(i);
                                    let row_fill = if is_selected {
                                        egui::Color32::from_rgb(234, 243, 255)
                                    } else if is_drag_source {
                                        egui::Color32::from_rgb(246, 248, 251)
                                    } else {
                                        egui::Color32::from_rgb(255, 255, 255)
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
                                        .inner_margin(egui::Margin::symmetric(row_margin_x, 10.0))
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            ui.horizontal(|ui| {
                                                // Drag handle (drawn, no font glyph dependency)
                                                let (handle_rect, handle_resp) = ui
                                                    .allocate_exact_size(
                                                        egui::vec2(handle_w, 22.0),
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
                                                for dy in [-4.0_f32, 0.0_f32, 4.0_f32] {
                                                    let y = handle_rect.center().y + dy;
                                                    ui.painter().line_segment(
                                                        [
                                                            egui::pos2(handle_rect.left() + 7.0, y),
                                                            egui::pos2(
                                                                handle_rect.right() - 7.0,
                                                                y,
                                                            ),
                                                        ],
                                                        egui::Stroke::new(1.6_f32, handle_color),
                                                    );
                                                }
                                                if handle_resp.hovered() {
                                                    ui.ctx()
                                                        .set_cursor_icon(egui::CursorIcon::Grab);
                                                }
                                                if handle_resp.drag_started() {
                                                    self.drag_row = Some(i);
                                                    to_select = Some(i);
                                                }
                                                if handle_resp.dragged() {
                                                    ui.ctx().set_cursor_icon(
                                                        egui::CursorIcon::Grabbing,
                                                    );
                                                }
                                                handle_resp.on_hover_text("Drag to reorder");

                                                ui.add_sized(
                                                    [num_w, 20.0],
                                                    egui::Label::new(
                                                        egui::RichText::new(format!("{}", i + 1))
                                                            .size(16.0)
                                                            .color(muted),
                                                    ),
                                                );

                                                let name_w = (ui.available_width()
                                                    - (type_w + size_w + col_gap * 2.0))
                                                    .max(120.0);
                                                let max_chars = ((name_w / 7.8) as usize).max(8);
                                                let shown_name =
                                                    display_name(&item.name, max_chars);
                                                let hover_name = sanitize_display_text(&item.name);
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
                                                name_resp.clone().on_hover_text(hover_name);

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
                                        });

                                    let row_rect = frame_resp.response.rect;
                                    if self.drag_row.is_some() {
                                        if let Some(pointer) = pointer {
                                            // allow dropping near rows
                                            let expanded = row_rect.expand2(egui::vec2(0.0, 2.0));
                                            if expanded.contains(pointer) {
                                                let insert_after = pointer.y >= row_rect.center().y;
                                                hover_target = Some((i, insert_after));
                                                let y = if insert_after {
                                                    row_rect.bottom()
                                                } else {
                                                    row_rect.top()
                                                };
                                                ui.painter().line_segment(
                                                    [
                                                        egui::pos2(row_rect.left() + 10.0, y),
                                                        egui::pos2(row_rect.right() - 10.0, y),
                                                    ],
                                                    egui::Stroke::new(2.0_f32, accent),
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
fn trigger_download(filename: &str, bytes: &[u8]) -> Result<(), String> {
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
    web_sys::Url::revoke_object_url(&url).ok();
    Ok(())
}
