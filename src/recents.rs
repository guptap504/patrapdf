//! Recently edited documents, shown in the start-up gallery.
//!
//! An entry is recorded every time a document is saved. It remembers the
//! original PDF, the saved (flattened) copy, a thumbnail of the saved first
//! page, and the placed fields, so reopening the entry resumes editing with
//! every field still movable and editable.
//!
//! Layout on disk (inside the app data dir):
//! ```text
//! recents/index.json        list of entries, most recent first
//! recents/thumbs/*.png      first-page thumbnails
//! recents/assets/*.png      copies of the signature images used by entries
//! ```

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::forms::FieldValue;
use crate::model::{Item, ItemKind, PageImport, RedactFill, Signature, Watermark};
use crate::scan::Fix;
use crate::{pdf, signatures};

/// The oldest entries are dropped beyond this many.
const MAX_ENTRIES: usize = 100;
/// Thumbnail width in pixels (displayed at roughly half that on Retina screens).
const THUMB_WIDTH_PX: f32 = 360.;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecentEntry {
    /// Stable id derived from the original's path.
    pub id: String,
    pub original: PathBuf,
    pub output: PathBuf,
    /// Unix timestamp (seconds) of the last save.
    pub saved_at: i64,
    pub page_count: usize,
    pub thumbnail: Option<PathBuf>,
    pub thumb_width: u32,
    pub thumb_height: u32,
    pub items: Vec<SavedItem>,
    #[serde(default)]
    pub watermark: Option<Watermark>,
    /// Page order after deleting/reordering (indices into the original's pages);
    /// `None` when unchanged.
    #[serde(default)]
    pub order: Option<Vec<usize>>,
    /// The quarter turns clockwise each page was given (by original index, as
    /// far as any was turned).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<u8>,
    /// What was done to each page (by original index, as far as anything was
    /// done to one): cropped, or its colours cleaned up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixes: Vec<Fix>,
    /// Values typed into the document's own form fields, by field name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<(String, FieldValue)>,
    /// Pages added from other PDFs, in the order they were added. They come
    /// after the original's own pages, and `order` counts them too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<PageImport>,
}

impl RecentEntry {
    /// The copy last saved to a file, if one was: a copy can go to the
    /// clipboard instead, and then `output` is just the original.
    pub fn saved_copy(&self) -> Option<&Path> {
        Some(self.output.as_path()).filter(|output| *output != self.original)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedItem {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: SavedKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SavedKind {
    Text { text: String, font_size: f32 },
    Image { path: PathBuf },
    Check,
    SignatureField {
        #[serde(default)]
        label: String,
    },
    Redact {
        /// Absent in entries saved before there was a choice (they were black).
        #[serde(default)]
        fill: RedactFill,
    },
    Highlight { color: u32 },
    Outline { oval: bool, color: u32, width: f32 },
    Stroke { points: Vec<[f32; 2]>, color: u32, width: f32, arrow: bool },
}

/// A rendered first-page thumbnail, ready to be written to disk.
pub struct Thumbnail {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

fn dir() -> PathBuf {
    signatures::app_data_dir().join("recents")
}

fn index_path() -> PathBuf {
    dir().join("index.json")
}

fn hash_hex(data: impl Hash) -> String {
    let mut h = DefaultHasher::new();
    data.hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn load() -> Vec<RecentEntry> {
    std::fs::read(index_path())
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_index(entries: &[RecentEntry]) -> Result<()> {
    std::fs::create_dir_all(dir())?;
    let json = serde_json::to_vec_pretty(entries)?;
    // Write atomically so a crash can't leave a truncated index behind.
    let tmp = dir().join("index.json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, index_path())?;
    Ok(())
}

/// Render the first page of a PDF as a PNG thumbnail.
pub fn make_thumbnail(pdf_bytes: Vec<u8>) -> Option<Thumbnail> {
    let page = pdf::render_first_page(pdf_bytes, THUMB_WIDTH_PX)?;
    let mut rgba = page.bgra;
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(page.width, page.height, rgba)?;
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(Thumbnail {
        png,
        width: page.width,
        height: page.height,
    })
}

/// Copy a signature image into the recents asset store (content-addressed, so
/// identical images are stored once). Returns the stored path.
fn store_asset(source: &Path) -> Result<PathBuf> {
    let assets = dir().join("assets");
    if source.starts_with(&assets) && source.exists() {
        return Ok(source.to_path_buf());
    }
    let bytes = std::fs::read(source).with_context(|| format!("could not read {}", source.display()))?;
    std::fs::create_dir_all(&assets)?;
    let dest = assets.join(format!("{}.png", hash_hex(&bytes)));
    if !dest.exists() {
        std::fs::write(&dest, &bytes)?;
    }
    Ok(dest)
}

/// What an entry remembers of a saved document, to reopen it with its edits.
#[derive(Default)]
pub struct Contents<'a> {
    pub items: &'a [Item],
    pub watermark: Option<&'a Watermark>,
    /// Values typed into the document's own form fields, by field name.
    pub fields: Vec<(String, FieldValue)>,
    pub thumbnail: Option<Thumbnail>,
}

/// Record (or update) the entry for `original` after a successful save.
/// Without `contents` the entry only remembers where the document is.
/// Returns the updated list, most recent first.
pub fn record(
    mut entries: Vec<RecentEntry>,
    original: &Path,
    output: &Path,
    page_count: usize,
    order: Option<&[usize]>,
    turns: &[u8],
    fixes: &[Fix],
    imports: &[PageImport],
    contents: Option<Contents>,
) -> Result<Vec<RecentEntry>> {
    let Contents { items, watermark, fields, thumbnail } = contents.unwrap_or_default();
    let id = hash_hex(original);
    let saved_at = chrono::Utc::now().timestamp();

    // The same signature is often on many pages: it is stored once.
    let mut stored: HashMap<&Path, Option<PathBuf>> = HashMap::new();
    let saved_items = items
        .iter()
        .filter_map(|item| {
            let kind = match &item.kind {
                ItemKind::Text { text, font_size } => SavedKind::Text {
                    text: text.clone(),
                    font_size: *font_size,
                },
                ItemKind::Image { sig } => SavedKind::Image {
                    path: stored.entry(sig.path.as_path()).or_insert_with(|| store_asset(&sig.path).ok()).clone()?,
                },
                ItemKind::Check => SavedKind::Check,
                ItemKind::SignatureField { label } => SavedKind::SignatureField { label: label.clone() },
                ItemKind::Redact { fill } => SavedKind::Redact { fill: *fill },
                ItemKind::Highlight { color } => SavedKind::Highlight { color: *color },
                ItemKind::Outline { oval, color, width } => SavedKind::Outline { oval: *oval, color: *color, width: *width },
                ItemKind::Stroke { points, color, width, arrow } => {
                    SavedKind::Stroke { points: points.to_vec(), color: *color, width: *width, arrow: *arrow }
                }
            };
            Some(SavedItem {
                page: item.page,
                x: item.x,
                y: item.y,
                w: item.w,
                h: item.h,
                kind,
            })
        })
        .collect();

    // A fresh file name per save, so GPUI's image cache never shows a stale thumbnail.
    let (thumb_path, thumb_width, thumb_height) = match thumbnail {
        Some(t) => {
            let thumbs = dir().join("thumbs");
            std::fs::create_dir_all(&thumbs)?;
            let path = thumbs.join(format!("{id}-{saved_at}.png"));
            std::fs::write(&path, &t.png)?;
            (Some(path), t.width, t.height)
        }
        None => (None, 0, 0),
    };

    if let Some(old) = entries.iter().position(|e| e.id == id) {
        let old = entries.remove(old);
        if old.thumbnail != thumb_path {
            remove_file_quietly(old.thumbnail.as_deref());
        }
    }
    entries.insert(
        0,
        RecentEntry {
            id,
            original: original.to_path_buf(),
            output: output.to_path_buf(),
            saved_at,
            page_count,
            thumbnail: thumb_path,
            thumb_width,
            thumb_height,
            items: saved_items,
            watermark: watermark.cloned(),
            order: order.map(<[usize]>::to_vec),
            // (Nothing, for a document with no page turned.)
            turns: turns[..turns.iter().rposition(|&turns| turns % 4 != 0).map_or(0, |last| last + 1)].to_vec(),
            fixes: fixes[..fixes.iter().rposition(|fix| !fix.is_none()).map_or(0, |last| last + 1)].to_vec(),
            fields,
            imports: imports.to_vec(),
        },
    );
    for dropped in entries.split_off(entries.len().min(MAX_ENTRIES)) {
        remove_file_quietly(dropped.thumbnail.as_deref());
    }

    write_index(&entries)?;
    collect_garbage(&entries);
    Ok(entries)
}

/// Remove an entry from the gallery (the PDFs themselves are untouched).
pub fn remove(mut entries: Vec<RecentEntry>, id: &str) -> Result<Vec<RecentEntry>> {
    if let Some(i) = entries.iter().position(|e| e.id == id) {
        let entry = entries.remove(i);
        remove_file_quietly(entry.thumbnail.as_deref());
    }
    write_index(&entries)?;
    collect_garbage(&entries);
    Ok(entries)
}

/// Empty the gallery (the PDFs themselves are untouched).
pub fn clear(entries: &[RecentEntry]) -> Result<()> {
    for entry in entries {
        remove_file_quietly(entry.thumbnail.as_deref());
    }
    write_index(&[])?;
    collect_garbage(&[]);
    Ok(())
}

/// Whether an entry matches a search: every word of `query` appears in the
/// original's or the saved copy's path (ignoring case).
pub fn matches(entry: &RecentEntry, query: &str) -> bool {
    let haystack = format!("{}\n{}", entry.original.display(), entry.output.display()).to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| haystack.contains(word))
}

/// Turn a saved entry back into editor items. Images whose stored copy has
/// gone missing, or items on pages that no longer exist, are skipped.
pub fn restore_items(entry: &RecentEntry, page_count: usize, mut next_id: impl FnMut() -> u64) -> Vec<Item> {
    entry
        .items
        .iter()
        .filter(|i| i.page < page_count)
        .filter_map(|i| {
            let kind = match &i.kind {
                SavedKind::Text { text, font_size } => ItemKind::Text {
                    text: text.clone(),
                    font_size: *font_size,
                },
                SavedKind::Image { path } => {
                    let sig: Arc<Signature> = signatures::open_signature(path).ok()?;
                    ItemKind::Image { sig }
                }
                SavedKind::Check => ItemKind::Check,
                SavedKind::SignatureField { label } => ItemKind::SignatureField { label: label.clone() },
                SavedKind::Redact { fill } => ItemKind::Redact { fill: *fill },
                SavedKind::Highlight { color } => ItemKind::Highlight { color: *color },
                SavedKind::Outline { oval, color, width } => ItemKind::Outline { oval: *oval, color: *color, width: *width },
                SavedKind::Stroke { points, color, width, arrow } => {
                    ItemKind::Stroke { points: points.as_slice().into(), color: *color, width: *width, arrow: *arrow }
                }
            };
            Some(Item {
                id: next_id(),
                page: i.page,
                x: i.x,
                y: i.y,
                w: i.w,
                h: i.h,
                kind,
            })
        })
        .collect()
}

fn remove_file_quietly(path: Option<&Path>) {
    if let Some(p) = path {
        let _ = std::fs::remove_file(p);
    }
}

/// Delete stored signature copies that no entry references any more.
fn collect_garbage(entries: &[RecentEntry]) {
    let used: HashSet<&Path> = entries
        .iter()
        .flat_map(|e| &e.items)
        .filter_map(|i| match &i.kind {
            SavedKind::Image { path } => Some(path.as_path()),
            _ => None,
        })
        .collect();
    let Ok(read) = std::fs::read_dir(dir().join("assets")) else { return };
    for file in read.flatten() {
        let path = file.path();
        if !used.contains(path.as_path()) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_restore_and_remove() {
        let tmp = signatures::app_data_dir().join("recents-test-src");
        std::fs::create_dir_all(&tmp).unwrap();
        let sig_path = tmp.join("sig.png");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([0, 0, 0, 255])).save(&sig_path).unwrap();
        let sig = signatures::open_signature(&sig_path).unwrap();

        let original = tmp.join("form.pdf");
        let output = tmp.join("form-signed.pdf");
        let items = vec![
            Item { id: 1, page: 0, x: 10., y: 20., w: 50., h: 14., kind: ItemKind::Text { text: "Hi".into(), font_size: 12. } },
            Item { id: 2, page: 1, x: 30., y: 40., w: 80., h: 40., kind: ItemKind::Image { sig } },
            Item { id: 3, page: 5, x: 1., y: 1., w: 9., h: 9., kind: ItemKind::Check },
            Item { id: 4, page: 0, x: 5., y: 5., w: 90., h: 12., kind: ItemKind::Redact { fill: RedactFill::White } },
            Item { id: 5, page: 0, x: 5., y: 30., w: 90., h: 12., kind: ItemKind::Highlight { color: 0x8ce99a } },
            Item { id: 6, page: 0, x: 5., y: 50., w: 90., h: 40., kind: ItemKind::Outline { oval: true, color: 0xe5484d, width: 3. } },
            Item {
                id: 7,
                page: 1,
                x: 5.,
                y: 5.,
                w: 60.,
                h: 20.,
                kind: ItemKind::Stroke { points: [[0., 1.], [0.5, 0.], [1., 1.]].as_slice().into(), color: 0x1e4fd6, width: 1.5, arrow: true },
            },
            Item { id: 8, page: 0, x: 20., y: 80., w: 180., h: 50., kind: ItemKind::SignatureField { label: "Authorised Signatory".into() } },
        ];
        let watermark = Watermark { text: "COPY".into(), ..Watermark::default() };
        let thumb = make_thumbnail(pdf::tests::sample_pdf()).expect("thumbnail");
        assert!(thumb.width > 0 && thumb.height > thumb.width);

        let contents = Contents {
            items: &items,
            watermark: Some(&watermark),
            fields: vec![("name".into(), FieldValue::Text("Jo".into()))],
            thumbnail: Some(thumb),
        };
        let entries = record(Vec::new(), &original, &output, 2, Some(&[1, 0]), &[0, 3], &[], &[], Some(contents)).unwrap();
        assert_eq!(entries.len(), 1);
        // The signature was copied into the store, so deleting the library file is harmless.
        std::fs::remove_file(&sig_path).unwrap();

        let loaded = load();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].turns, [0, 3]);
        assert!(loaded[0].thumbnail.as_ref().is_some_and(|p| p.exists()));
        let mut n = 100;
        let restored = restore_items(&loaded[0], 2, || {
            n += 1;
            n
        });
        // The item on page 5 no longer fits a 2-page document.
        assert_eq!(restored.len(), 7);
        assert!(matches!(restored[3].kind, ItemKind::Highlight { color: 0x8ce99a }));
        assert!(matches!(restored[4].kind, ItemKind::Outline { oval: true, color: 0xe5484d, width } if width == 3.));
        assert!(matches!(&restored[5].kind, ItemKind::Stroke { points, arrow: true, .. } if **points == [[0., 1.], [0.5, 0.], [1., 1.]]));
        assert!(matches!(&restored[6].kind, ItemKind::SignatureField { label } if label == "Authorised Signatory"));
        assert!(matches!(&restored[0].kind, ItemKind::Text { text, .. } if text == "Hi"));
        assert!(matches!(&restored[1].kind, ItemKind::Image { .. }));
        assert!(matches!(restored[2].kind, ItemKind::Redact { fill: RedactFill::White }));
        // Entries from before redactions had a colour are black.
        let old: SavedKind = serde_json::from_str(r#"{"type":"redact"}"#).unwrap();
        assert!(matches!(old, SavedKind::Redact { fill: RedactFill::Black }));
        assert_eq!(restored[1].id, 102);
        assert_eq!(loaded[0].watermark.as_ref(), Some(&watermark));
        assert_eq!(loaded[0].order.as_deref(), Some(&[1, 0][..]));
        assert_eq!(loaded[0].fields, [("name".to_string(), FieldValue::Text("Jo".into()))]);

        // Saving the same original again updates the entry instead of adding one.
        let contents = Contents { items: &restored, ..Contents::default() };
        let entries = record(loaded, &original, &output, 2, None, &[], &[], &[], Some(contents)).unwrap();
        assert_eq!(entries[0].watermark, None);
        assert_eq!(entries.len(), 1);

        let id = entries[0].id.clone();
        let entries = remove(entries, &id).unwrap();
        assert!(entries.is_empty());
        assert!(load().is_empty());
        let assets_left = std::fs::read_dir(dir().join("assets")).map(|r| r.count()).unwrap_or(0);
        assert_eq!(assets_left, 0, "unused signature copies should be cleaned up");
    }
}
