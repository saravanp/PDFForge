use anyhow::{anyhow, Context, Result};
use image::GenericImageView;
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

#[derive(Clone, Debug)]
pub struct InputItem {
    pub name: String,
    pub kind: InputKind,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputKind {
    Image,
    Pdf,
    Unsupported,
}

impl InputItem {
    pub fn from_name_and_bytes(name: String, bytes: Vec<u8>) -> Self {
        let kind = kind_from_name(&name);
        Self { name, kind, bytes }
    }
}

pub fn kind_from_name(name: &str) -> InputKind {
    let lower = name.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" | "webp" => InputKind::Image,
        "pdf" => InputKind::Pdf,
        _ => InputKind::Unsupported,
    }
}

pub fn merge_to_pdf(items: &[InputItem]) -> Result<Vec<u8>> {
    let mut doc = Document::with_version("1.7");
    // Pages tree root
    let pages_id: ObjectId = doc.new_object_id();
    let mut page_object_ids: Vec<ObjectId> = Vec::new();

    for item in items {
        match item.kind {
            InputKind::Image => {
                let page_id = add_image_page(&mut doc, item)
                    .with_context(|| format!("Failed to convert image '{}'", item.name))?;
                page_object_ids.push(page_id);
            }
            InputKind::Pdf => {
                let mut new_pages = append_pdf_pages(&mut doc, &item.bytes)
                    .with_context(|| format!("Failed to merge PDF '{}'", item.name))?;
                page_object_ids.append(&mut new_pages);
            }
            InputKind::Unsupported => {
                // skip
            }
        }
    }

    if page_object_ids.is_empty() {
        return Err(anyhow!("No supported input files to merge"));
    }

    // Set Parent on all pages to the pages root.
    for page_id in &page_object_ids {
        if let Some(Object::Dictionary(ref mut dict)) = doc.objects.get_mut(page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }

    let kids: Vec<Object> = page_object_ids
        .iter()
        .map(|id| Object::Reference(*id))
        .collect();
    let pages_dict = dictionary! {
        "Type" => "Pages",
        "Kids" => kids,
        "Count" => page_object_ids.len() as i64,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));
    // Keep max_id consistent with manually inserted pages root.
    if pages_id.0 > doc.max_id {
        doc.max_id = pages_id.0;
    }

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", Object::Reference(catalog_id));

    // Avoid prune/renumber here: imported PDFs can have indirect refs patterns that
    // make aggressive pruning risky. The output is slightly larger but safer.

    let mut out = Vec::new();
    doc.save_to(&mut out)
        .context("Failed to write merged PDF")?;
    Ok(out)
}

fn add_image_page(doc: &mut Document, item: &InputItem) -> Result<ObjectId> {
    let img = image::load_from_memory(&item.bytes).context("Could not decode image")?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return Err(anyhow!("Image has invalid dimensions"));
    }
    // Encode as JPEG for compactness (convert to RGB8)
    let rgb = img.to_rgb8();
    let mut jpeg_buf: Vec<u8> = Vec::new();
    {
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_buf, 90);
        encoder
            .encode(rgb.as_raw(), w, h, image::ExtendedColorType::Rgb8)
            .context("JPEG encode failed")?;
    }

    let image_stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => w as i64,
            "Height" => h as i64,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        jpeg_buf,
    );
    let image_id = doc.add_object(image_stream);

    // Page size in points. Use pixel dimensions as points to preserve native size/aspect.
    let page_width = w as f64;
    let page_height = h as f64;

    let content = format!("q\n{} 0 0 {} 0 0 cm\n/Im0 Do\nQ\n", page_width, page_height);
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));

    let resources = dictionary! {
        "XObject" => dictionary! {
            "Im0" => Object::Reference(image_id),
        },
    };

    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "MediaBox" => vec![0.into(), 0.into(), (page_width as i64).into(), (page_height as i64).into()],
        "Resources" => resources,
        "Contents" => Object::Reference(content_id),
        // Parent is set when the Pages tree is assembled.
    });

    Ok(page_id)
}

/// Append pages from a source PDF into `doc`. Returns the new page object IDs added to `doc`.
fn append_pdf_pages(doc: &mut Document, pdf_bytes: &[u8]) -> Result<Vec<ObjectId>> {
    let mut src = Document::load_mem(pdf_bytes).context("Could not parse PDF")?;
    // Renumber source to avoid collisions with destination.
    src.renumber_objects_with(doc.max_id + 1);

    // Collect source pages in order.
    let src_page_map = src.get_pages(); // BTreeMap<page_num, ObjectId>
    let src_pages: Vec<ObjectId> = src_page_map.values().copied().collect();
    if src_pages.is_empty() {
        return Ok(vec![]);
    }

    // Copy inherited attributes (Resources/MediaBox/CropBox/Rotate) down to leaf pages.
    // Many PDFs store these on ancestor Pages nodes; since we flatten into a new Pages tree,
    // we must materialize them on each page.
    for page_id in &src_pages {
        inherit_page_attrs(&mut src, *page_id);
    }

    // Move all source objects into doc.
    let max_id = src.max_id;
    for (id, object) in src.objects.into_iter() {
        doc.objects.insert(id, object);
    }
    if max_id > doc.max_id {
        doc.max_id = max_id;
    }

    // Ensure page dictionaries are clean for the new parent tree.
    let mut out_pages = Vec::new();
    for page_id in src_pages {
        if let Some(Object::Dictionary(ref mut dict)) = doc.objects.get_mut(&page_id) {
            dict.set("Type", "Page");
            dict.remove(b"Parent");
        }
        out_pages.push(page_id);
    }

    Ok(out_pages)
}

fn inherit_page_attrs(src: &mut Document, page_id: ObjectId) {
    // Inheritable page entries per PDF spec.
    let inheritable: &[&[u8]] = &[b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

    // Gather ancestor chain (parent -> grandparent -> ...).
    let mut chain: Vec<ObjectId> = Vec::new();
    let mut cur = page_id;
    loop {
        let parent = match src.objects.get(&cur) {
            Some(Object::Dictionary(d)) => {
                d.get(b"Parent").ok().and_then(|o| o.as_reference().ok())
            }
            _ => None,
        };
        match parent {
            Some(p) if !chain.contains(&p) => {
                chain.push(p);
                cur = p;
            }
            _ => break,
        }
    }

    for key in inheritable {
        let has = matches!(src.objects.get(&page_id), Some(Object::Dictionary(d)) if d.has(key));
        if has {
            continue;
        }
        let mut found: Option<Object> = None;
        for anc in &chain {
            if let Some(Object::Dictionary(d)) = src.objects.get(anc) {
                if let Ok(v) = d.get(*key) {
                    found = Some(v.clone());
                    break;
                }
            }
        }
        if let Some(val) = found {
            if let Some(Object::Dictionary(ref mut d)) = src.objects.get_mut(&page_id) {
                d.set(*key, val);
            }
        }
    }
}

pub fn is_supported_name(name: &str) -> bool {
    !matches!(kind_from_name(name), InputKind::Unsupported)
}

pub fn friendly_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_image(color: [u8; 3], w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |_, _| image::Rgb(color));
        let mut buf = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut buf);
        img.write_to(&mut cursor, image::ImageFormat::Png).unwrap();
        buf
    }

    fn make_test_pdf() -> Vec<u8> {
        // minimal blank-page PDF via lopdf
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content_id = doc.add_object(Stream::new(dictionary! {}, vec![]));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => Object::Reference(pages_id),
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
            "Contents" => Object::Reference(content_id),
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => 1i64,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        });
        doc.trailer.set("Root", Object::Reference(catalog_id));
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn test_image_to_pdf_single() {
        let img = make_test_image([255, 0, 0], 100, 100);
        let items = vec![InputItem::from_name_and_bytes("a.png".into(), img)];
        let out = merge_to_pdf(&items).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
    }

    #[test]
    fn test_merge_images() {
        let img1 = make_test_image([255, 0, 0], 100, 100);
        let img2 = make_test_image([0, 0, 255], 100, 100);
        let items = vec![
            InputItem::from_name_and_bytes("a.png".into(), img1),
            InputItem::from_name_and_bytes("b.png".into(), img2),
        ];
        let out = merge_to_pdf(&items).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_merge_mixed() {
        let img = make_test_image([0, 255, 0], 100, 100);
        let pdf = make_test_pdf();
        let items = vec![
            InputItem::from_name_and_bytes("a.png".into(), img),
            InputItem::from_name_and_bytes("b.pdf".into(), pdf),
        ];
        let out = merge_to_pdf(&items).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn test_kind_detection() {
        assert_eq!(kind_from_name("photo.JPG"), InputKind::Image);
        assert_eq!(kind_from_name("doc.PDF"), InputKind::Pdf);
        assert_eq!(kind_from_name("notes.txt"), InputKind::Unsupported);
    }
}
