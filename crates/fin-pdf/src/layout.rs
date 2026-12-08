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

/// Marge gauche ignorée : certains relevés (RBC) y impriment une bande verticale de codes
/// qui se collerait au début des lignes.
pub const LEFT_MARGIN: f32 = 25.0;

fn is_low_punct(c: char) -> bool {
    matches!(c, ',' | '.' | '\'' | '’')
}

/// Regroupe les caractères en lignes (même hauteur) puis en mots (écart horizontal).
pub fn group(mut glyphs: Vec<Glyph>) -> Vec<Line> {
    glyphs.retain(|g| (g.right > g.left || g.ch.is_whitespace()) && g.left >= LEFT_MARGIN);
    glyphs.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.left.total_cmp(&b.left)));
    let mut lines: Vec<(f32, Vec<Glyph>)> = Vec::new();
    // La ponctuation basse (virgule décimale) a un centre plus bas que les chiffres :
    // elle rejoint la ligne la plus proche à 6 pt près.
    let (punct, rest): (Vec<Glyph>, Vec<Glyph>) = glyphs.into_iter().partition(|g| is_low_punct(g.ch));
    for g in rest {
        let tol = (g.height * 0.45).max(1.5);
        match lines.last_mut() {
            Some((y, gs)) if (*y - g.y).abs() <= tol => gs.push(g),
            _ => lines.push((g.y, vec![g])),
        }
    }
    for g in punct {
        let best = lines
            .iter_mut()
            .map(|l| ((l.0 - g.y).abs(), l))
            .filter(|(d, _)| *d <= 6.0_f32.max(g.height * 0.6))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((_, l)) => l.1.push(g),
            None => lines.push((g.y, vec![g])),
        }
    }
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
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
                // Le « 1 » est étroit : entre deux chiffres, un écart un peu plus grand reste un seul nombre.
                let digits = g.ch.is_ascii_digit()
                    && words.last().and_then(|w| w.text.chars().last()).is_some_and(|c| c.is_ascii_digit());
                let limit = if digits { g.height * 0.45 } else { g.height * 0.25 };
                let join = prev_right != f32::MIN && gap < limit;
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

    #[test]
    fn margin_band_and_low_comma() {
        // Bande de codes en marge gauche, virgule décimale plus basse que les chiffres.
        let mut g = glyphs(700.0, 8.0, "9");
        g.extend(glyphs(700.0, 50.0, "Frais"));
        g.extend(glyphs(700.0, 300.0, "12"));
        g.push(Glyph { ch: ',', left: 310.0, right: 312.0, y: 696.5, height: 4.0 });
        g.extend(glyphs(700.0, 312.5, "50"));
        let lines = group(g);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text(), "Frais 12,50");
    }

    #[test]
    fn narrow_one_stays_in_number() {
        let g = vec![
            Glyph { ch: '1', left: 100.0, right: 102.0, y: 700.0, height: 10.0 },
            Glyph { ch: '1', left: 105.5, right: 107.5, y: 700.0, height: 10.0 },
        ];
        assert_eq!(group(g)[0].text(), "11");
    }
}
