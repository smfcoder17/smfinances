//! Mots et lignes à partir de caractères positionnés.

use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub ch: char,
    pub left: f32,
    pub right: f32,
    /// Coordonnée verticale du centre ; plus grand = plus haut sur la page (repère PDF).
    pub y: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Word {
    pub text: String,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub y: f32,
    pub words: Vec<Word>,
}

impl Line {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    /// Construit une ligne de test : chaque mot avec sa position de départ (largeur 6 par caractère).
    pub fn from_cells(y: f32, cells: &[(f32, &str)]) -> Self {
        let mut words = Vec::new();
        for (x, cell) in cells {
            let mut cx = *x;
            for w in cell.split_whitespace() {
                let width = w.chars().count() as f32 * 6.0;
                words.push(Word { text: w.to_string(), x0: cx, x1: cx + width });
                cx += width + 6.0;
            }
        }
        Self { y, words }
    }
}

/// Regroupe les caractères en lignes (même hauteur) puis en mots (écart horizontal).
pub fn group(mut glyphs: Vec<Glyph>) -> Vec<Line> {
    glyphs.retain(|g| g.right > g.left || g.ch.is_whitespace());
    glyphs.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.left.total_cmp(&b.left)));
    let mut lines: Vec<(f32, Vec<Glyph>)> = Vec::new();
    for g in glyphs {
        let tol = (g.height * 0.45).max(1.5);
        match lines.last_mut() {
            Some((y, gs)) if (*y - g.y).abs() <= tol => gs.push(g),
            _ => lines.push((g.y, vec![g])),
        }
    }
    lines
        .into_iter()
        .map(|(y, mut gs)| {
            gs.sort_by(|a, b| a.left.total_cmp(&b.left));
            let mut words: Vec<Word> = Vec::new();
            let mut prev_right = f32::MIN;
            for g in gs {
                if g.ch.is_whitespace() {
                    prev_right = f32::MIN;
                    continue;
                }
                let gap = g.left - prev_right;
                let join = prev_right != f32::MIN && gap < g.height * 0.25;
                match words.last_mut() {
                    Some(w) if join => {
                        w.text.push(g.ch);
                        w.x1 = g.right;
                    }
                    _ => words.push(Word { text: g.ch.to_string(), x0: g.left, x1: g.right }),
                }
                prev_right = g.right;
            }
            Line { y, words }
        })
        .filter(|l| !l.words.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyphs(y: f32, x: f32, s: &str) -> Vec<Glyph> {
        s.chars()
            .enumerate()
            .map(|(i, ch)| Glyph { ch, left: x + i as f32 * 5.0, right: x + i as f32 * 5.0 + 4.5, y, height: 10.0 })
            .collect()
    }

    #[test]
    fn words_and_lines() {
        let mut g = glyphs(700.0, 50.0, "IGA EXTRA");
        g.extend(glyphs(700.4, 400.0, "45.67"));
        g.extend(glyphs(680.0, 50.0, "Suite"));
        let lines = group(g);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text(), "IGA EXTRA 45.67");
        assert_eq!(lines[0].words[2].x0, 400.0);
        assert_eq!(lines[1].text(), "Suite");
    }
}
