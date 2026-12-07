//! Caviardage local, par règles fixes, sans IA.
//!
//! Tout texte destiné à un cerveau (Ollama, Claude) passe par ici. Chaque donnée
//! sensible est remplacée par une étiquette stable (`[CARTE_1]`, `[PERSONNE_2]`…).
//! La table étiquette → valeur réelle reste en mémoire locale, ce qui permet de
//! remettre les vrais noms dans la réponse affichée.
//!
//! Aucune détection automatique n'est parfaite : l'aperçu « Envoyé à l'IA » et la
//! liste personnelle de termes complètent ces règles.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Kind {
    Email,
    Iban,
    Card,
    Sin,
    Phone,
    PostalCode,
    Number,
    Person,
    Address,
    Other,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Email => "COURRIEL",
            Kind::Iban => "IBAN",
            Kind::Card => "CARTE",
            Kind::Sin => "NAS",
            Kind::Phone => "TELEPHONE",
            Kind::PostalCode => "CODE_POSTAL",
            Kind::Number => "NUMERO",
            Kind::Person => "PERSONNE",
            Kind::Address => "ADRESSE",
            Kind::Other => "PRIVE",
        }
    }
}

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}\b").unwrap());
static IBAN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){2,7}(?: ?[A-Z0-9]{1,4})?\b").unwrap());
static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d(?:[ -]?\d){12,18}\b").unwrap());
static SIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{3}[ -]?\d{3}[ -]?\d{3}\b").unwrap());
static PHONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:\+?1[ .-]?)?(?:\(\d{3}\)|\b\d{3})[ .-]?\d{3}[ .-]\d{4}\b").unwrap()
});
static POSTAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b[ABCEGHJ-NPRSTVXY]\d[A-Z] ?\d[A-Z]\d\b").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d(?:[ -]?\d){6,}\b").unwrap());
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap());

fn digits(s: &str) -> Vec<u32> {
    s.chars().filter_map(|c| c.to_digit(10)).collect()
}

/// Somme de contrôle de Luhn (cartes de crédit, NAS canadien).
pub fn luhn_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() < 2 {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            if i % 2 == 1 {
                let y = x * 2;
                if y > 9 { y - 9 } else { y }
            } else {
                x
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

#[derive(Debug, Clone)]
struct Span {
    start: usize,
    end: usize,
    kind: Kind,
    /// Orthographe de référence (termes personnels), pour `restore`.
    canonical: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub label: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Serialize)]
pub struct Redacted {
    pub text: String,
    pub findings: Vec<Finding>,
}

/// Caviardeur avec table de pseudonymes stable pendant une session.
#[derive(Default)]
pub struct Redactor {
    /// Termes personnels (nom, proches, adresse…) toujours masqués.
    terms: Vec<(String, Kind)>,
    by_value: HashMap<(Kind, String), String>,
    by_label: HashMap<String, String>,
    counters: HashMap<Kind, usize>,
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_term(&mut self, term: impl Into<String>, kind: Kind) {
        let t = term.into();
        if !t.trim().is_empty() {
            self.terms.push((t, kind));
            // Les plus longs d'abord : « 12 rue des Pins » avant « 12 ».
            self.terms.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        }
    }

    fn label_for(&mut self, kind: Kind, value: &str) -> String {
        let key = (kind, normalize(value));
        if let Some(l) = self.by_value.get(&key) {
            return l.clone();
        }
        let n = self.counters.entry(kind).or_insert(0);
        *n += 1;
        let label = format!("[{}_{}]", kind.label(), n);
        self.by_value.insert(key, label.clone());
        self.by_label.insert(label.clone(), value.to_string());
        label
    }

    fn spans(&self, text: &str) -> Vec<Span> {
        let mut out = Vec::new();
        let lower = text.to_lowercase();
        for (term, kind) in &self.terms {
            let t = term.to_lowercase();
            let mut from = 0;
            while let Some(pos) = lower[from..].find(&t) {
                let start = from + pos;
                out.push(Span { start, end: start + t.len(), kind: *kind, canonical: Some(term.clone()) });
                from = start + t.len();
            }
        }
        let mut push = |re: &Regex, kind: Kind, keep: &dyn Fn(&str) -> bool| {
            for m in re.find_iter(text) {
                if keep(m.as_str()) {
                    out.push(Span { start: m.start(), end: m.end(), kind, canonical: None });
                }
            }
        };
        push(&EMAIL, Kind::Email, &|_| true);
        push(&IBAN, Kind::Iban, &|s| digits(s).len() >= 6);
        push(&CARD, Kind::Card, &|s| luhn_ok(s));
        push(&SIN, Kind::Sin, &|s| digits(s).len() == 9 && luhn_ok(s));
        push(&PHONE, Kind::Phone, &|_| true);
        push(&POSTAL, Kind::PostalCode, &|_| true);
        push(&NUMBER, Kind::Number, &|s| !DATE.is_match(s));
        out
    }

    /// Remplace chaque donnée sensible par une étiquette.
    pub fn redact(&mut self, text: &str) -> Redacted {
        let mut spans = self.spans(text);
        // Ordre de priorité : la première règle trouvée gagne en cas de chevauchement.
        spans.sort_by_key(|s| s.start);
        let mut kept: Vec<Span> = Vec::new();
        for s in spans {
            match kept.last() {
                Some(last) if s.start < last.end => {
                    // Chevauchement : on garde le plus large.
                    if s.end - s.start > last.end - last.start {
                        kept.pop();
                        kept.push(s);
                    }
                }
                _ => kept.push(s),
            }
        }
        let mut out = String::with_capacity(text.len());
        let mut findings = Vec::new();
        let mut cursor = 0;
        for s in kept {
            out.push_str(&text[cursor..s.start]);
            let value = s.canonical.as_deref().unwrap_or(&text[s.start..s.end]);
            let label = self.label_for(s.kind, value);
            out.push_str(&label);
            findings.push(Finding { label, kind: s.kind });
            cursor = s.end;
        }
        out.push_str(&text[cursor..]);
        Redacted { text: out, findings }
    }

    /// Remet les vraies valeurs dans une réponse, pour l'affichage local seulement.
    pub fn restore(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (label, value) in &self.by_label {
            out = out.replace(label, value);
        }
        out
    }
}

fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luhn() {
        assert!(luhn_ok("4539 1488 0343 6467"));
        assert!(!luhn_ok("4539 1488 0343 6468"));
        assert!(luhn_ok("046 454 286")); // NAS d'exemple public
    }

    #[test]
    fn masks_structured_data() {
        let mut r = Redactor::new();
        let out = r.redact(
            "Carte 4539 1488 0343 6467, NAS 046-454-286, tel (514) 555-0199, \
             courriel jean.exemple@mail.com, H0H 0H0, compte 81234-5678901.",
        );
        for secret in ["4539", "046-454", "555-0199", "jean.exemple", "H0H", "5678901"] {
            assert!(!out.text.contains(secret), "{secret} visible dans : {}", out.text);
        }
        assert!(out.text.contains("[CARTE_1]"));
        assert!(out.text.contains("[NAS_1]"));
        assert!(out.text.contains("[COURRIEL_1]"));
    }

    #[test]
    fn keeps_amounts_and_dates() {
        let mut r = Redactor::new();
        let out = r.redact("2026-11-03 NETFLIX.COM -16,99 $ solde 1 234,56 $");
        assert_eq!(out.text, "2026-11-03 NETFLIX.COM -16,99 $ solde 1 234,56 $");
    }

    #[test]
    fn invalid_card_is_left_alone_but_long_number_still_masked() {
        let mut r = Redactor::new();
        let out = r.redact("ref 4539148803436468");
        assert!(out.text.contains("[NUMERO_1]"));
    }

    #[test]
    fn personal_terms_are_stable_and_reversible() {
        let mut r = Redactor::new();
        r.add_term("Jean Exemple", Kind::Person);
        r.add_term("12 rue des Pins", Kind::Address);
        let a = r.redact("Virement de JEAN EXEMPLE, 12 rue des Pins");
        let b = r.redact("Remboursement à Jean Exemple");
        assert_eq!(a.text, "Virement de [PERSONNE_1], [ADRESSE_1]");
        assert_eq!(b.text, "Remboursement à [PERSONNE_1]");
        assert_eq!(r.restore("Payer [PERSONNE_1]"), "Payer Jean Exemple");
    }
}
