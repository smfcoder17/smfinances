//! Catégorisation des transactions, en trois temps :
//! 1. tes règles (apprises quand tu corriges une catégorie) ;
//! 2. des règles intégrées (marchands courants au Canada) ;
//! 3. pour le reste, une suggestion de l'IA à partir du marchand **anonymisé**,
//!    que tu valides ; ta validation devient une règle.

use serde::{Deserialize, Serialize};

use crate::recurring::merchant_key;

pub const CATEGORIES: &[&str] = &[
    "Revenus",
    "Logement",
    "Épicerie",
    "Restaurants",
    "Transport",
    "Services",
    "Abonnements",
    "Santé",
    "Magasinage",
    "Loisirs",
    "Transferts",
    "Frais bancaires",
    "Impôts et taxes",
    "Autres",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    User,
    Builtin,
    /// Suggestion de l'IA, pas encore validée.
    AiSuggested,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    /// Mot ou début de nom de marchand, en minuscules.
    pub pattern: String,
    pub category: String,
    pub source: Source,
}

const BUILTIN: &[(&str, &[&str])] = &[
    ("Revenus", &["paie", "payroll", "salaire", "depot direct", "dépôt direct", "remboursement impot"]),
    ("Logement", &["hypotheque", "hypothèque", "mortgage", "loyer", "rent", "assurance habitation"]),
    ("Épicerie", &["iga", "metro", "maxi", "provigo", "super c", "costco", "loblaws", "sobeys", "adonis"]),
    ("Restaurants", &["tim hortons", "mcdonald", "subway", "starbucks", "restaurant", "resto", "pizza", "a w", "uber eats", "doordash"]),
    ("Transport", &["petro", "esso", "shell", "ultramar", "irving", "stm", "uber", "saaq", "via rail"]),
    ("Services", &["hydro", "videotron", "vidéotron", "bell", "rogers", "telus", "fizz", "koodo", "energir"]),
    ("Abonnements", &["netflix", "spotify", "disney", "prime video", "amazon prime", "adobe", "apple com bill", "google storage", "crave"]),
    ("Santé", &["pharmaprix", "jean coutu", "familiprix", "uniprix", "proxim", "clinique", "dentiste"]),
    ("Magasinage", &["amazon", "walmart", "canadian tire", "dollarama", "ikea", "best buy", "winners"]),
    ("Transferts", &["virement", "transfer", "interac", "e transfer"]),
    ("Frais bancaires", &["frais", "fee", "interets", "intérêts", "interest charge"]),
    ("Impôts et taxes", &["revenu quebec", "revenu québec", "arc cra", "taxe municipale", "taxes scolaires"]),
];

#[derive(Debug, Default, Clone)]
pub struct Categorizer {
    user: Vec<Rule>,
}

impl Categorizer {
    pub fn new(user_rules: Vec<Rule>) -> Self {
        Self { user: user_rules }
    }

    pub fn is_known(category: &str) -> bool {
        CATEGORIES.contains(&category)
    }

    /// Catégorie selon les règles locales, ou `None` s'il faut demander (à toi ou à l'IA).
    pub fn categorize(&self, description: &str, amount: i64) -> Option<(String, Source)> {
        let key = format!(" {} ", merchant_key_full(description));
        for r in &self.user {
            if key.contains(&format!(" {} ", r.pattern)) || key.starts_with(&format!(" {}", r.pattern)) {
                return Some((r.category.clone(), Source::User));
            }
        }
        for (cat, words) in BUILTIN {
            // Un revenu ne peut pas être une dépense et inversement.
            if (*cat == "Revenus") != (amount > 0) && *cat != "Transferts" {
                continue;
            }
            if words.iter().any(|w| key.contains(&format!(" {} ", normalize(w)))) {
                return Some((cat.to_string(), Source::Builtin));
            }
        }
        None
    }

    /// Ta correction (ou ta validation d'une suggestion IA) devient une règle.
    pub fn learn(&mut self, description: &str, category: &str) -> Option<Rule> {
        if !Self::is_known(category) {
            return None;
        }
        let pattern = merchant_key(description);
        if pattern.is_empty() {
            return None;
        }
        self.user.retain(|r| r.pattern != pattern);
        let rule = Rule { pattern, category: category.to_string(), source: Source::User };
        self.user.insert(0, rule.clone());
        Some(rule)
    }

    pub fn user_rules(&self) -> &[Rule] {
        &self.user
    }
}

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Comme `merchant_key`, sans couper à trois mots.
fn merchant_key_full(desc: &str) -> String {
    normalize(&desc.chars().filter(|c| !c.is_ascii_digit()).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_rules() {
        let c = Categorizer::default();
        assert_eq!(c.categorize("IGA EXTRA MONTREAL QC", -8730).unwrap().0, "Épicerie");
        assert_eq!(c.categorize("NETFLIX.COM 866-579-7172", -1699).unwrap().0, "Abonnements");
        assert_eq!(c.categorize("PAIE EMPLOYEUR INC", 250000).unwrap().0, "Revenus");
        assert_eq!(c.categorize("Virement Interac reçu", 45000).unwrap().0, "Transferts");
        assert!(c.categorize("BOUTIQUE INCONNUE 123", -2000).is_none());
    }

    #[test]
    fn user_rules_win_and_are_learned() {
        let mut c = Categorizer::default();
        let r = c.learn("BOUTIQUE INCONNUE 123", "Loisirs").unwrap();
        assert_eq!(r.pattern, "boutique inconnue");
        assert_eq!(c.categorize("BOUTIQUE INCONNUE 456", -900).unwrap(), ("Loisirs".into(), Source::User));
        // Une règle à toi passe avant la règle intégrée.
        c.learn("COSTCO WHOLESALE", "Magasinage");
        assert_eq!(c.categorize("COSTCO WHOLESALE #501", -12000).unwrap().0, "Magasinage");
        assert!(c.learn("X", "Catégorie inventée").is_none());
    }
}
