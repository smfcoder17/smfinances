//! Extraction du texte positionné avec PDFium (bibliothèque livrée avec l'app).

use std::path::Path;

use pdfium_render::prelude::*;

use crate::layout::{group, Glyph, Line};

pub struct PdfEngine {
    pdfium: Pdfium,
}

impl PdfEngine {
    /// Charge PDFium depuis un dossier (celui de l'app), sinon depuis le système.
    pub fn load(dir: Option<&Path>) -> Result<Self, PdfiumError> {
        let bindings = match dir {
            Some(d) => Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(d))
                .or_else(|_| Pdfium::bind_to_system_library())?,
            None => Pdfium::bind_to_system_library()?,
        };
        Ok(Self { pdfium: Pdfium::new(bindings) })
    }
}

/// Lignes de chaque page, de haut en bas.
pub fn extract_lines(engine: &PdfEngine, path: &Path) -> Result<Vec<Vec<Line>>, PdfiumError> {
    let doc = engine.pdfium.load_pdf_from_file(path, None)?;
    let mut pages = Vec::new();
    for page in doc.pages().iter() {
        let text = page.text()?;
        let mut glyphs = Vec::new();
        for c in text.chars().iter() {
            let Some(ch) = c.unicode_char() else { continue };
            let Ok(b) = c.loose_bounds() else { continue };
            glyphs.push(Glyph {
                ch,
                left: b.left().value,
                right: b.right().value,
                y: (b.top().value + b.bottom().value) / 2.0,
                height: (b.top().value - b.bottom().value).abs().max(1.0),
            });
        }
        pages.push(group(glyphs));
    }
    Ok(pages)
}
