//! Görüntüleyiciler. Öncelikler QuickLook'unkiler: Resim 0, Video −3, Arşiv −5, Metin −5,
//! Bilgi kartı en son. Eşit öncelikte kayıt sırası geçerli (arşiv metinden önce).

pub mod archive;
/// (not in `all`: made for two files, see `LookManager::compare`)
pub mod compare;
pub mod csv;
pub mod document;
pub mod email;
pub mod font;
pub mod hex;
pub mod image;
pub mod info;
pub mod markdown;
pub mod pdf;
#[cfg(windows)]
pub mod rd_video;
pub(crate) mod rtl_markdown;
pub mod text;
mod text_select;
#[cfg(windows)]
pub mod video;
/// Video playback leans on Windows' decoders and windows; on Linux there is no video viewer yet, only the probe the thumbnails use.
#[cfg(not(windows))]
pub mod video {
    /// MPEG-TS: 0x47 at the start of each 188-byte (or 192-byte, with a 4-byte timestamp) packet.
    pub(crate) fn is_transport_stream(head: &[u8]) -> bool {
        let synced = |start: usize, step: usize| (0..3).all(|k| head.get(start + k * step) == Some(&0x47));
        synced(0, 188) || synced(4, 192)
    }
}
pub mod zoom;

use super::viewer::Viewer;

pub fn all() -> Vec<Box<dyn Viewer>> {
    vec![
        Box::new(image::ImageViewer::default()),
        #[cfg(windows)]
        Box::new(video::VideoViewer::default()),
        Box::new(pdf::PdfViewer::default()),
        // (before the archive viewer: a docx is a zip, and equal priorities go in this order)
        Box::new(document::DocumentViewer::default()),
        Box::new(archive::ArchiveViewer::default()),
        Box::new(markdown::MarkdownViewer::default()),
        Box::new(csv::CsvViewer::default()),
        Box::new(email::EmailViewer::default()),
        Box::new(font::FontViewer::default()),
        Box::new(hex::HexViewer::default()),
        Box::new(text::TextViewer::default()),
    ]
}

pub(crate) fn file_name(p: &std::path::Path) -> String {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned());
    crate::rtl::display_text(&name)
}
