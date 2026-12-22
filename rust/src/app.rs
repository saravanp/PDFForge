use crate::merge::{friendly_size, is_supported_name, merge_to_pdf, InputItem};
use eframe::egui;

#[derive(Default)]
pub struct PdfForgeApp {
    items: Vec<InputItem>,
    status: String,
    busy: bool,
    last_output_name: String,
    // Channel for async file pick results (native/web)
    #[cfg(not(target_arch = "wasm32"))]
    picked_files_rx: Option<std::sync::mpsc::Receiver<Vec<(String, Vec<u8>)>>>,
    #[cfg(target_arch = "wasm32")]
    picked_files_rx: Option<std::sync::mpsc::Receiver<Vec<(String, Vec<u8>)>>>,
    merged_rx: Option<std::sync::mpsc::Receiver<Result<Vec<u8>, String>>>,
}

impl PdfForgeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Customize fonts/visuals lightly
        let mut visuals = egui::Visuals::light();
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0);
        visuals.widgets.active.rounding = egui::Rounding::same(6.0);
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0);
        cc.egui_ctx.set_visuals(visuals);

        Self {
            status: "Ready. Add images or PDFs to merge.".to_owned(),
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
                self.status = format!("Removed '{}'.", name);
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
                    .add_filter("PDF and images", &["pdf", "jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp"])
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
                    .add_filter("PDF and images", &["pdf", "jpg", "jpeg", "png", "gif", "bmp", "tiff", "tif", "webp"])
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

    fn start_merge(&mut self, ctx: &egui::Context) {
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
            let ctx = ctx.clone();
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
                self.status = format!("Downloaded {} ({} bytes).", self.last_output_name, bytes.len());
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

        // Track selected index in egui memory
        let selected_id = egui::Id::new("selected_index");
        let mut selected: Option<usize> = ctx.data(|d| d.get_temp(selected_id)).unwrap_or(None);
        if let Some(idx) = selected {
            if idx >= self.items.len() {
                selected = if self.items.is_empty() { None } else { Some(self.items.len() - 1) };
            }
        }

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.heading("PDFForge");
            ui.label("Merge images and PDFs into a single PDF. Works on desktop and in the browser.");
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("bottom_panel").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.busy, egui::Button::new("Add files...")).clicked() {
                    self.pick_files(ctx);
                }
                if ui.add_enabled(!self.busy && selected.is_some(), egui::Button::new("Remove selected")).clicked() {
                    self.remove_selected(&mut selected);
                }
                if ui.add_enabled(!self.busy && selected.is_some(), egui::Button::new("Move up")).clicked() {
                    self.move_item(&mut selected, true);
                }
                if ui.add_enabled(!self.busy && selected.is_some(), egui::Button::new("Move down")).clicked() {
                    self.move_item(&mut selected, false);
                }
                if ui.add_enabled(!self.busy && !self.items.is_empty(), egui::Button::new("Clear")).clicked() {
                    self.clear(&mut selected);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let merge_btn = egui::Button::new(egui::RichText::new("Merge to PDF").strong());
                    if ui.add_enabled(!self.busy && !self.items.is_empty(), merge_btn).clicked() {
                        self.start_merge(ctx);
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Output name:");
                ui.text_edit_singleline(&mut self.last_output_name);
            });
            ui.add_space(4.0);
            ui.separator();
            ui.label(&self.status);
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label("Files to merge (in order):");
            ui.add_space(4.0);

            let frame = egui::Frame::none()
                .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                .inner_margin(egui::Margin::same(6.0));
            frame.show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                    if self.items.is_empty() {
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new("Drop files here or click “Add files...”").weak());
                            ui.label(egui::RichText::new("Supported: PDF, JPG, PNG, GIF, BMP, TIFF, WebP").weak());
                        });
                        ui.add_space(20.0);
                    } else {
                        let mut to_select: Option<usize> = selected;
                        for (i, item) in self.items.iter().enumerate() {
                            let kind_label = match item.kind {
                                crate::merge::InputKind::Image => "image",
                                crate::merge::InputKind::Pdf => "pdf",
                                crate::merge::InputKind::Unsupported => "unsupported",
                            };
                            let label = format!("{}. {}  ({}, {})", i + 1, item.name, kind_label, friendly_size(item.bytes.len()));
                            let is_selected = selected == Some(i);
                            let response = ui.selectable_label(is_selected, label);
                            if response.clicked() {
                                to_select = Some(i);
                            }
                        }
                        selected = to_select;
                    }
                });
            });

            ui.add_space(6.0);
            ui.small("Tip: on desktop you can also drag and drop files into this window. On web, use “Add files...”.");
        });

        ctx.data_mut(|d| d.insert_temp(selected_id, selected));
    }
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
    body.append_child(&a).map_err(|e| format!("append: {:?}", e))?;
    a.click();
    a.remove();
    web_sys::Url::revoke_object_url(&url).ok();
    Ok(())
}

