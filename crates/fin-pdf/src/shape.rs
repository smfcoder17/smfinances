//! Gabarit anonyme d'un relevé : la mise en page sans les données.
//!
//! Les mots-clés de structure (Date, Retraits, Solde…) restent lisibles ; tout le reste
//! devient `x` (lettres) et `9` (chiffres). Ça suffit pour ajuster le lecteur à une
//! nouvelle banque, sans montrer un seul montant, nom ou numéro.

use crate::layout::Line;
use crate::statement::{month, norm};

const KEEP: &[&str] = &[
    "date", "description", "retraits", "retrait", "depots", "depot", "solde", "withdrawals", "deposits",
    "balance", "opening", "closing", "ouverture", "cloture", "du", "au", "from", "to", "transaction",
    "posting", "inscription", "amount", "montant", "new", "nouveau", "previous", "precedent", "statement",
    "releve", "($)", "$", "rbc", "royal", "bank", "banque", "royale",
];

pub fn shape(pages: &[Vec<Line>]) -> String {
    let mut out = String::new();
    for (p, page) in pages.iter().enumerate() {
        out.push_str(&format!("--- page {} ---\n", p + 1));
        for line in page {
            let mut row = String::new();
            for w in &line.words {
                let col = (w.x0 / 6.0) as usize;
                while row.chars().count() < col {
                    row.push(' ');
                }
                if !row.is_empty() && !row.ends_with(' ') {
                    row.push(' ');
                }
                let n = norm(&w.text);
                if KEEP.contains(&n.as_str()) || month(&w.text).is_some() {
                    row.push_str(&w.text);
                } else {
                    row.extend(w.text.chars().map(|c| match c {
                        c if c.is_ascii_digit() => '9',
                        c if c.is_alphabetic() => 'x',
                        c => c,
                    }));
                }
            }
            out.push_str(row.trim_end());
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_data_keeps_structure() {
        let s = shape(&[vec![
            Line::from_cells(10.0, &[(0.0, "Date"), (60.0, "Description"), (300.0, "Solde ($)")]),
            Line::from_cells(5.0, &[(0.0, "2 janv."), (60.0, "IGA Jean Exemple"), (300.0, "1 162,70")]),
        ]]);
        assert!(s.contains("Date"));
        assert!(s.contains("Solde ($)"));
        assert!(s.contains("janv."));
        assert!(!s.contains("IGA") && !s.contains("Jean") && !s.contains("162"));
        assert!(s.contains("xxx xxxx xxxxxxx"));
        assert!(s.contains("9 999,99"));
    }
}
