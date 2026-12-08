//! Lecture d'un relevé à partir des lignes positionnées. Français et anglais.
//!
//! Deux gabarits, ceux des grandes banques canadiennes (dont RBC) :
//! - **compte** : Date | Description | Retraits | Dépôts | Solde ;
//! - **carte de crédit** : date de transaction, date d'inscription, description, montant.
//!
//! Chaque relevé est contrôlé : solde d'ouverture + mouvements = solde de clôture.

use std::sync::LazyLock;

use chrono::{Datelike, NaiveDate};
use fin_core::ingest::parse_amount;
use regex::Regex;
use serde::Serialize;

use crate::layout::{Line, Word};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StatementKind {
    Account,
    Savings,
    CreditCard,
    /// Marge de crédit : soldes négatifs (montant dû).
    LineOfCredit,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParsedTxn {
    pub date: NaiveDate,
    pub description: String,
    /// Négatif = sortie d'argent (ou achat sur la carte), positif = entrée (ou paiement de la carte).
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BalanceCheck {
    pub opening: Option<i64>,
    pub closing: Option<i64>,
    pub computed_closing: Option<i64>,
    /// `None` = soldes absents, contrôle impossible.
    pub ok: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Statement {
    pub bank: String,
    pub kind: StatementKind,
    /// Quatre derniers chiffres du compte ou de la carte (« 1234 »), jamais le numéro complet.
    pub account_last4: Option<String>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub transactions: Vec<ParsedTxn>,
    pub check: BalanceCheck,
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum StatementError {
    #[error("aucun tableau de transactions reconnu dans ce PDF")]
    NoTable,
    #[error("période du relevé introuvable (année inconnue)")]
    NoPeriod,
}

/// Minuscules, sans accents, apostrophes droites.
pub fn norm(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' | '`' => '\'',
            '\u{a0}' => ' ',
            c => c,
        })
        .collect()
}

pub fn month(word: &str) -> Option<u32> {
    let w = norm(word);
    let w = w.trim_end_matches(['.', ',']);
    const M: &[(&[&str], u32)] = &[
        (&["jan", "janv", "january", "janvier"], 1),
        (&["feb", "fev", "fevr", "february", "fevrier"], 2),
        (&["mar", "mars", "march"], 3),
        (&["apr", "avr", "april", "avril"], 4),
        (&["may", "mai"], 5),
        (&["jun", "juin", "june"], 6),
        (&["jul", "juil", "july", "juillet"], 7),
        (&["aug", "aou", "aout", "august"], 8),
        (&["sep", "sept", "september", "septembre"], 9),
        (&["oct", "october", "octobre"], 10),
        (&["nov", "november", "novembre"], 11),
        (&["dec", "december", "decembre"], 12),
    ];
    M.iter().find(|(names, _)| names.contains(&w)).map(|(_, m)| *m)
}

fn day(word: &str) -> Option<u32> {
    let d: u32 = word.trim_end_matches([',', '.']).parse().ok()?;
    (1..=31).contains(&d).then_some(d)
}

/// (jour, mois) au début des mots, dans un ordre ou l'autre, et le nombre de mots lus.
/// Tolère un jour coupé en deux (« 1 1 DEC » pour « 11 DEC »).
fn date_at(words: &[Word]) -> Option<(u32, u32, usize)> {
    let t = |i: usize| words.get(i).map(|w| w.text.as_str());
    let (a, b) = (t(0)?, t(1)?);
    if let (Some(d), Some(m)) = (day(a), month(b)) {
        return Some((d, m, 2));
    }
    if let (Some(m), Some(d)) = (month(a), day(b)) {
        return Some((d, m, 2));
    }
    if a.len() == 1 && b.len() == 1 && a.chars().chain(b.chars()).all(|c| c.is_ascii_digit()) {
        if let (Some(d), Some(m)) = (day(&format!("{a}{b}")), t(2).and_then(month)) {
            return Some((d, m, 3));
        }
    }
    None
}


static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\(?-?\$?-?\d{1,3}(?:[,\u{a0} ]?\d{3})*[.,]\d{2} ?\$?\)?-?\$?$").unwrap()
});
static THOUSANDS_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\$?\d{1,3}$").unwrap());
static THOUSANDS_TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{3}(?:[ ,]\d{3})*[.,]\d{2}\$?$").unwrap());

/// Fusionne « 1 » + « 234,56 » (format français) en un seul mot.
fn merge_numbers(words: &[Word]) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    for w in words {
        if let Some(prev) = out.last_mut() {
            let close = w.x0 - prev.x1 < 8.0;
            if close && THOUSANDS_HEAD.is_match(&prev.text) && THOUSANDS_TAIL.is_match(&w.text) {
                prev.text = format!("{} {}", prev.text, w.text);
                prev.x1 = w.x1;
                continue;
            }
            // « $ » ou « - » séparés du nombre
            if close && (prev.text == "$" || prev.text == "-" || prev.text == "-$" || prev.text == "(") && AMOUNT.is_match(&w.text) {
                prev.text = format!("{}{}", prev.text, w.text);
                prev.x1 = w.x1;
                continue;
            }
            // « 12,34 $ » et « (12,34 $) » : le symbole après le nombre
            if close && (w.text == "$" || w.text == "$)") && AMOUNT.is_match(&format!("{}{}", prev.text, w.text)) {
                prev.text = format!("{}{}", prev.text, w.text);
                prev.x1 = w.x1;
                continue;
            }
        }
        out.push(w.clone());
    }
    out
}

fn amount_of(w: &Word) -> Option<i64> {
    if !AMOUNT.is_match(&w.text) {
        return None;
    }
    let neg = w.text.contains('-') || w.text.starts_with('(');
    parse_amount(&w.text.replace(['$', '-', '(', ')'], "")).map(|v| if neg { -v.abs() } else { v })
}

fn contains_any(s: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| s.contains(k))
}

const W_KEYS: &[&str] = &["retrait", "withdrawal", "cheques & debits", "debits"];
const D_KEYS: &[&str] = &["depot", "deposit", "credits", "paiements", "payments"];
const B_KEYS: &[&str] = &["solde", "balance"];
const OPENING: &[&str] = &["opening balance", "solde d'ouverture", "solde initial", "solde au debut", "previous statement balance", "solde du releve precedent", "solde precedent", "previous balance"];
const CLOSING: &[&str] = &["closing balance", "solde de cloture", "solde final", "solde a la fin", "new balance", "nouveau solde"];
// Cartes : par ordre de priorité. « Nouveau solde » peut désigner un solde de remises : en dernier.
const CARD_OPENING: &[&str] = &["solde de compte precedent", "previous account balance", "previous statement balance", "solde du releve precedent", "solde precedent", "previous balance"];
const CARD_CLOSING: &[&str] = &["solde de compte total", "total account balance", "new balance", "nouveau solde du compte", "nouveau solde"];

#[derive(Debug, Clone, Copy)]
struct Columns {
    withdraw: f32,
    deposit: f32,
    balance: f32,
    /// Colonne d'information à ignorer (ex. marge de crédit : « …/…/… ($) » avant Retraits).
    other: Option<f32>,
}

/// Bord droit de la colonne dont l'en-tête contient l'un des mots (avec « ($) » qui suit).
fn column_edge(line: &Line, keys: &[&str]) -> Option<f32> {
    let i = line.words.iter().position(|w| contains_any(&norm(&w.text), keys))?;
    let mut x1 = line.words[i].x1;
    if let Some(next) = line.words.get(i + 1) {
        if next.text.starts_with('(') && next.x0 - x1 < 12.0 {
            x1 = next.x1;
        }
    }
    Some(x1)
}

fn account_header(line: &Line) -> Option<Columns> {
    let t = norm(&line.text());
    if !(t.contains("date") && contains_any(&t, W_KEYS) && contains_any(&t, D_KEYS) && contains_any(&t, B_KEYS)) {
        return None;
    }
    let withdraw = column_edge(line, W_KEYS)?;
    let other = line
        .words
        .iter()
        .position(|w| w.text.contains('/') && w.x1 < withdraw)
        .map(|i| line.words.get(i + 1).filter(|n| n.text.starts_with('(')).map_or(line.words[i].x1, |n| n.x1));
    Some(Columns { withdraw, deposit: column_edge(line, D_KEYS)?, balance: column_edge(line, B_KEYS)?, other })
}

fn card_header(line: &Line) -> bool {
    let t = norm(&line.text());
    (t.contains("transaction") && (t.contains("posting") || t.contains("inscription")))
        || (t.contains("date de l'operation") && t.contains("date"))
}

static PERIOD_EN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"from\s*([a-z]+)\.?\s*(\d{1,2}),?\s*(\d{4})?\s*to\s*([a-z]+)\.?\s*(\d{1,2}),?\s*(\d{4})").unwrap()
});
static PERIOD_FR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"du\s*(\d{1,2})\s*([a-z]+)\.?\s*(\d{4})?\s*au\s*(\d{1,2})\s*([a-z]+)\.?\s*(\d{4})").unwrap()
});
static ACCOUNT_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{5}[- ]\d{3}[- ]?(\d{4})\b").unwrap());
static ACCOUNT_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:numero de compte|account number)[^0-9\n]{0,15}([0-9][0-9 -]{4,}[0-9])").unwrap()
});
static CARD_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\*{2,}|x{4}|•+)\s?(\d{4})\b").unwrap());
static MASKED_CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4} ?\d{2}\*{2} ?\*{4} ?\d{4}").unwrap());

fn last_digits(s: &str) -> String {
    let d: Vec<char> = s.chars().filter(char::is_ascii_digit).collect();
    d[d.len().saturating_sub(4)..].iter().collect()
}

fn period(text: &str) -> Option<(NaiveDate, NaiveDate)> {
    let mk = |y: i32, m: Option<u32>, d: &str| NaiveDate::from_ymd_opt(y, m?, d.parse().ok()?);
    if let Some(c) = PERIOD_EN.captures(text) {
        let y2: i32 = c[6].parse().ok()?;
        let end = mk(y2, month(&c[4]), &c[5])?;
        let m1 = month(&c[1]);
        let y1 = c.get(3).and_then(|y| y.as_str().parse().ok()).unwrap_or(if m1? > end.month() { y2 - 1 } else { y2 });
        return Some((mk(y1, m1, &c[2])?, end));
    }
    if let Some(c) = PERIOD_FR.captures(text) {
        let y2: i32 = c[6].parse().ok()?;
        let end = mk(y2, month(&c[5]), &c[4])?;
        let m1 = month(&c[2]);
        let y1 = c.get(3).and_then(|y| y.as_str().parse().ok()).unwrap_or(if m1? > end.month() { y2 - 1 } else { y2 });
        return Some((mk(y1, m1, &c[1])?, end));
    }
    None
}

/// Année d'une date « jour mois » selon la fin de période (relevé à cheval sur décembre-janvier).
fn dated(d: u32, m: u32, end: NaiveDate) -> Option<NaiveDate> {
    let y = if m > end.month() { end.year() - 1 } else { end.year() };
    NaiveDate::from_ymd_opt(y, m, d)
}

pub fn parse_statement(pages: &[Vec<Line>]) -> Result<Statement, StatementError> {
    let all_text = norm(&pages.iter().flatten().map(Line::text).collect::<Vec<_>>().join("\n"));
    let bank = if contains_any(&all_text, &["rbc", "royal bank", "banque royale"]) { "RBC" } else { "Inconnue" }.to_string();
    let (start, end) = period(&all_text).ok_or(StatementError::NoPeriod)?;

    let is_card = MASKED_CARD.is_match(&all_text) || pages.iter().flatten().any(card_header);
    let kind = if is_card {
        StatementKind::CreditCard
    } else if contains_any(&all_text, &["marge de credit", "line of credit"]) {
        StatementKind::LineOfCredit
    } else if contains_any(&all_text, &["epargne", "savings"]) && !contains_any(&all_text, &["compte-cheques", "compte cheques", "chequing"]) {
        StatementKind::Savings
    } else {
        StatementKind::Account
    };
    let account_last4 = if is_card {
        CARD_NO.captures(&all_text).map(|c| c[1].to_string())
    } else {
        ACCOUNT_LABEL
            .captures(&all_text)
            .map(|c| last_digits(&c[1]))
            .or_else(|| ACCOUNT_NO.captures(&all_text).map(|c| c[1].to_string()))
    };
    let mut st = Statement {
        bank,
        kind,
        account_last4,
        period_start: Some(start),
        period_end: Some(end),
        transactions: Vec::new(),
        check: BalanceCheck { opening: None, closing: None, computed_closing: None, ok: None },
        warnings: Vec::new(),
    };
    let found = if is_card { parse_card(pages, end, &mut st) } else { parse_account(pages, end, &mut st) };
    if !found {
        return Err(StatementError::NoTable);
    }
    let sum: i64 = st.transactions.iter().map(|t| t.amount).sum();
    if let (Some(o), Some(c)) = (st.check.opening, st.check.closing) {
        // Compte : ouverture + mouvements. Carte : dette précédente − mouvements (achats négatifs).
        let computed = if is_card { o - sum } else { o + sum };
        st.check.computed_closing = Some(computed);
        st.check.ok = Some(computed == c);
    }
    Ok(st)
}

/// Premier montant qui suit l'une des expressions (dans l'ordre de priorité).
fn amount_after(words: &[Word], keys: &[&str]) -> Option<(usize, i64)> {
    let texts: Vec<String> = words.iter().map(|w| norm(&w.text)).collect();
    for (k, key) in keys.iter().enumerate() {
        for i in 0..words.len() {
            if texts[i..].join(" ").starts_with(key) {
                let n = key.split_whitespace().count();
                if let Some(v) = words.iter().skip(i + n).find_map(amount_of) {
                    return Some((k, v));
                }
            }
        }
    }
    None
}

fn balance_line(t: &str, keys: &[&str], words: &[Word]) -> Option<i64> {
    if contains_any(t, keys) {
        words.iter().rev().find_map(amount_of)
    } else {
        None
    }
}

fn parse_account(pages: &[Vec<Line>], end: NaiveDate, st: &mut Statement) -> bool {
    let mut found = false;
    let mut current: Option<NaiveDate> = None;
    let mut running: Option<i64> = None;
    let mut derived_opening: Option<i64> = None;
    let mut fixes = 0;
    for page in pages {
        let mut cols: Option<Columns> = None;
        let mut pending: Vec<String> = Vec::new();
        for line in page {
            if cols.is_none() {
                cols = account_header(line);
                found |= cols.is_some();
                continue;
            }
            let c = cols.unwrap();
            let words = merge_numbers(&line.words);
            let t = norm(&line.text());
            if let Some(v) = balance_line(&t, CLOSING, &words) {
                st.check.closing = Some(v);
                cols = None;
                continue;
            }
            if let Some(v) = balance_line(&t, OPENING, &words) {
                st.check.opening.get_or_insert(v);
                running = Some(v);
                pending.clear();
                continue;
            }
            let mut rest: &[Word] = &words;
            if let Some((d, m, n)) = date_at(rest) {
                current = dated(d, m, end).or(current);
                rest = &rest[n..];
            }
            let left_limit = c.withdraw.min(c.deposit) - 70.0;
            let (mut w, mut dep, mut bal) = (None, None, None);
            let mut desc = Vec::new();
            for word in rest {
                match amount_of(word) {
                    // Colonne d'information (pas un mouvement) : on la laisse de côté.
                    Some(_) if c.other.is_some_and(|o| (word.x1 - o).abs() < (word.x1 - c.withdraw).abs()) => {}
                    Some(v) if word.x1 > left_limit => {
                        let dist = |e: f32| (word.x1 - e).abs();
                        let (dw, dd, db) = (dist(c.withdraw), dist(c.deposit), dist(c.balance));
                        if db <= dw && db <= dd {
                            bal = Some(v);
                        } else if dw <= dd {
                            w = Some(v.abs());
                        } else {
                            dep = Some(v.abs());
                        }
                    }
                    _ => desc.push(word.text.clone()),
                }
            }
            if w.is_none() && dep.is_none() {
                if let Some(b) = bal {
                    running = Some(b);
                } else if !desc.is_empty() {
                    pending.push(desc.join(" "));
                }
                continue;
            }
            if st.transactions.is_empty() && running.is_none() {
                // Pas de ligne « solde d'ouverture » : on le déduit du premier solde affiché.
                if let Some(b) = bal {
                    let a = dep.unwrap_or(0) - w.unwrap_or(0);
                    derived_opening = Some(b - a);
                }
            }
            let mut amount = dep.unwrap_or(0) - w.unwrap_or(0);
            // Le solde courant tranche quand la colonne est ambiguë.
            if let (Some(b), Some(r)) = (bal, running) {
                if b - r == -amount && amount != 0 {
                    amount = -amount;
                    fixes += 1;
                }
            }
            if let Some(b) = bal {
                running = Some(b);
            } else if let Some(r) = running {
                running = Some(r + amount);
            }
            let Some(date) = current else {
                st.warnings.push(format!("transaction sans date ignorée : {}", desc.join(" ")));
                continue;
            };
            pending.extend(desc);
            st.transactions.push(ParsedTxn { date, description: pending.join(" "), amount });
            pending.clear();
        }
    }
    if fixes > 0 {
        st.warnings.push(format!("{fixes} sens de montant corrigé(s) grâce au solde courant"));
    }
    if st.check.opening.is_none() {
        st.check.opening = derived_opening;
    }
    if st.check.closing.is_none() && st.check.opening.is_some() {
        st.check.closing = running;
    }
    found
}

fn parse_card(pages: &[Vec<Line>], end: NaiveDate, st: &mut Statement) -> bool {
    let mut found = false;
    let (mut open_rank, mut close_rank) = (usize::MAX, usize::MAX);
    for page in pages {
        // Bord droit de la colonne « Montant » : au-delà, c'est la colonne de droite (sommaire).
        let mut cut: Option<f32> = None;
        for line in page {
            let words = merge_numbers(&line.words);
            if card_header(line) || words.iter().any(|w| matches!(norm(&w.text).as_str(), "montant" | "amount")) {
                found = true;
                if let Some(i) = words.iter().position(|w| matches!(norm(&w.text).as_str(), "montant" | "amount")) {
                    let x1 = words.get(i + 1).filter(|n| n.text.starts_with('(')).map_or(words[i].x1, |n| n.x1);
                    cut = Some(x1 + 30.0);
                }
            }
            let (left, right): (Vec<Word>, Vec<Word>) = match cut {
                Some(c) => words.iter().cloned().partition(|w| w.x0 < c),
                None => (words.clone(), Vec::new()),
            };
            for part in [&left, &right] {
                if let Some((rank, v)) = amount_after(part, CARD_OPENING) {
                    if rank < open_rank {
                        open_rank = rank;
                        st.check.opening = Some(v);
                    }
                }
                if let Some((rank, v)) = amount_after(part, CARD_CLOSING) {
                    if rank < close_rank {
                        close_rank = rank;
                        st.check.closing = Some(v);
                    }
                }
            }
            // Ligne de transaction : deux dates (opération, inscription), description, montant.
            let Some((d, m, n)) = date_at(&left) else { continue };
            let mut rest = &left[n..];
            match date_at(rest) {
                Some((_, _, n2)) => rest = &rest[n2..],
                None if !found => continue,
                None => {}
            }
            let Some((last, desc)) = rest.split_last() else { continue };
            let Some(v) = amount_of(last) else { continue };
            let Some(date) = dated(d, m, end) else { continue };
            found = true;
            // Sur une carte : montant positif = achat (sortie), entre parenthèses ou négatif = paiement.
            st.transactions.push(ParsedTxn {
                date,
                description: desc.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
                amount: -v,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(y: f32, cells: &[(f32, &str)]) -> Line {
        Line::from_cells(y, cells)
    }

    /// Relevé de compte en français, colonnes alignées à droite comme chez RBC.
    fn right(x: f32, s: &str) -> (f32, &str) {
        (x - s.chars().count() as f32 * 6.0, s)
    }

    fn account_fr() -> Vec<Vec<Line>> {
        vec![
            vec![
                l(800.0, &[(40.0, "RBC Banque Royale")]),
                l(780.0, &[(40.0, "Compte-chèques personnel 01234-567-8901")]),
                l(760.0, &[(40.0, "Du 1 janvier 2026 au 31 janvier 2026")]),
                l(700.0, &[(40.0, "Date"), (90.0, "Description"), (330.0, "Retraits ($)"), (420.0, "Dépôts ($)"), (500.0, "Solde ($)")]),
                l(680.0, &[(40.0, "1 janv."), (90.0, "Solde d'ouverture"), right(560.0, "1 250,00")]),
                l(660.0, &[(40.0, "2 janv."), (90.0, "Achat Interac IGA EXTRA"), right(408.0, "87,30"), right(560.0, "1 162,70")]),
                l(640.0, &[(90.0, "Dépôt direct")]),
                l(625.0, &[(90.0, "PAIE EMPLOYEUR"), right(486.0, "2 600,00"), right(560.0, "3 762,70")]),
                l(600.0, &[(40.0, "15 janv."), (90.0, "Paiement hypothécaire"), right(408.0, "1 450,32")]),
                l(580.0, &[(90.0, "Virement Interac reçu"), right(486.0, "450,00"), right(560.0, "2 762,38")]),
                l(560.0, &[(40.0, "31 janv."), (90.0, "Solde de clôture"), right(560.0, "2 762,38")]),
            ],
        ]
    }

    #[test]
    fn french_account_statement() {
        let st = parse_statement(&account_fr()).unwrap();
        assert_eq!(st.bank, "RBC");
        assert_eq!(st.kind, StatementKind::Account);
        assert_eq!(st.account_last4.as_deref(), Some("8901"));
        assert_eq!(st.period_end, NaiveDate::from_ymd_opt(2026, 1, 31));
        let amounts: Vec<i64> = st.transactions.iter().map(|t| t.amount).collect();
        assert_eq!(amounts, vec![-8730, 260000, -145032, 45000]);
        assert_eq!(st.transactions[1].description, "Dépôt direct PAIE EMPLOYEUR");
        assert_eq!(st.transactions[1].date, NaiveDate::from_ymd_opt(2026, 1, 2).unwrap());
        assert_eq!(st.transactions[3].date, NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
        assert_eq!(st.check.ok, Some(true), "{:?}", st.check);
    }

    #[test]
    fn wrong_total_is_flagged() {
        let mut pages = account_fr();
        let last = pages[0].len() - 1;
        pages[0][last] = l(560.0, &[(40.0, "31 janv."), (90.0, "Solde de clôture"), (500.0, "9 999,99")]);
        assert_eq!(parse_statement(&pages).unwrap().check.ok, Some(false));
    }

    #[test]
    fn english_credit_card_statement() {
        let pages = vec![vec![
            l(800.0, &[(40.0, "RBC ROYAL BANK VISA")]),
            l(790.0, &[(40.0, "4516 07** **** 4321")]),
            l(780.0, &[(40.0, "STATEMENT FROM DEC 10, 2025 TO JAN 09, 2026")]),
            l(760.0, &[(40.0, "PREVIOUS STATEMENT BALANCE"), (450.0, "$1,000.00")]),
            l(740.0, &[(40.0, "TRANSACTION POSTING"), (200.0, "ACTIVITY DESCRIPTION"), (450.0, "AMOUNT ($)")]),
            l(720.0, &[(40.0, "DEC 28"), (100.0, "DEC 29"), (200.0, "NETFLIX.COM"), (450.0, "$16.99")]),
            l(700.0, &[(40.0, "JAN 03"), (100.0, "JAN 04"), (200.0, "PAYMENT - THANK YOU"), (450.0, "-$500.00")]),
            l(680.0, &[(40.0, "JAN 05"), (100.0, "JAN 06"), (200.0, "PETRO-CANADA 98012"), (450.0, "$62.10")]),
            l(660.0, &[(40.0, "NEW BALANCE"), (450.0, "$579.09")]),
        ]];
        let st = parse_statement(&pages).unwrap();
        assert_eq!(st.kind, StatementKind::CreditCard);
        assert_eq!(st.account_last4.as_deref(), Some("4321"));
        assert_eq!(st.transactions.len(), 3);
        assert_eq!(st.transactions[0].date, NaiveDate::from_ymd_opt(2025, 12, 28).unwrap());
        assert_eq!(st.transactions[0].amount, -1699);
        assert_eq!(st.transactions[1].amount, 50000);
        assert_eq!(st.check.ok, Some(true), "{:?}", st.check);
    }

    /// Compte-chèques RBC en français, d'après la mise en page réelle (données inventées) :
    /// dates en minuscules sans point, une date par jour, descriptions sur plusieurs lignes,
    /// soldes négatifs entre parenthèses, tableau continué en page 2.
    #[test]
    fn rbc_chequing_two_pages() {
        let hdr = |y| l(y, &[(66.0, "Date"), (114.0, "Description"), (354.0, "Retraits ($)"), (450.0, "Depots ($)"), (582.0, "Solde ($)")]);
        let pages = vec![
            vec![
                l(800.0, &[(120.0, "Banque Royale du Canada")]),
                l(770.0, &[(330.0, "Du 12 decembre 2025 au 13 janvier 2026")]),
                l(740.0, &[(330.0, "Votre numéro de compte : 01234-5678901")]),
                l(700.0, &[(66.0, "Votre solde d'ouverture le 12 decembre 2025"), right(400.0, "500,00 $")]),
                l(690.0, &[(66.0, "Total des dépôts à votre compte"), right(400.0, "+ 1 300,00")]),
                hdr(650.0),
                l(640.0, &[(114.0, "Solde d'ouverture"), right(636.0, "500,00")]),
                l(630.0, &[(66.0, "15 dec"), (114.0, "Interets payes"), right(426.0, "10,00"), right(636.0, "490,00")]),
                l(620.0, &[(66.0, "19 dec"), (114.0, "Depot direct Exemple inc")]),
                l(612.0, &[(120.0, "Paie"), right(510.0, "1 300,00"), right(636.0, "1 790,00")]),
                l(600.0, &[(114.0, "Virement Banque en direct - 1234"), right(426.0, "800,00"), right(636.0, "990,00")]),
                l(590.0, &[(66.0, "2 janv"), (114.0, "Paiement de facture Exemple"), right(426.0, "1 200,00")]),
                l(582.0, &[(120.0, "Hydro Exemple"), right(426.0, "40,00"), right(636.0, "(250,00)")]),
                l(575.0, &[(114.0, "Frais de service"), right(426.0, "")]),
                l(568.0, &[(120.0, "1 @ $ 1.00"), right(426.0, "1,00"), right(636.0, "(251,00)")]),
                l(540.0, &[(560.0, "1 de 2")]),
            ],
            vec![
                l(770.0, &[(330.0, "Du 12 decembre 2025 au 13 janvier 2026")]),
                hdr(740.0),
                l(730.0, &[(66.0, "9 janv"), (114.0, "Credit salaire"), right(510.0, "300,00"), right(636.0, "49,00")]),
                l(720.0, &[(66.0, "13 janv"), (114.0, "Frais mensuels"), right(426.0, "4,00"), right(636.0, "45,00")]),
                l(710.0, &[(114.0, "Solde de clôture"), right(636.0, "45,00")]),
                l(690.0, &[(66.0, "Texte légal 2026 avec 12,00 $ de frais possibles")]),
            ],
        ];
        let st = parse_statement(&pages).unwrap();
        assert_eq!(st.kind, StatementKind::Account);
        assert_eq!(st.account_last4.as_deref(), Some("8901"));
        let got: Vec<(String, i64)> = st.transactions.iter().map(|t| (t.date.to_string(), t.amount)).collect();
        assert_eq!(
            got,
            vec![
                ("2025-12-15".into(), -1000),
                ("2025-12-19".into(), 130000),
                ("2025-12-19".into(), -80000),
                ("2026-01-02".into(), -120000),
                ("2026-01-02".into(), -4000),
                ("2026-01-02".into(), -100),
                ("2026-01-09".into(), 30000),
                ("2026-01-13".into(), -400),
            ]
        );
        assert_eq!(st.transactions[1].description, "Depot direct Exemple inc Paie");
        assert_eq!(st.check.ok, Some(true), "{:?}", st.check);
    }

    /// Carte RBC en français : deux dates en majuscules, « 1 1 DEC », montant suivi de « $ »,
    /// crédits entre parenthèses, numéro de référence sous chaque ligne, sommaire à droite
    /// sur les mêmes lignes, et un « nouveau solde » de remises qui n'est pas le solde de la carte.
    #[test]
    fn rbc_card_with_right_column() {
        let pages = vec![vec![
            l(800.0, &[(60.0, "4516 07** **** 4321")]),
            l(790.0, &[(60.0, "PERIODE DU 12 DEC 2025 AU 12 JAN 2026")]),
            l(780.0, &[(60.0, "SOLDE DE COMPTE PRECEDENT"), right(300.0, "100,00 $"), (396.0, "Nouveau solde de la remise"), right(580.0, "5,00 $")]),
            l(760.0, &[(60.0, "DATE DE"), (120.0, "DATE")]),
            l(752.0, &[(150.0, "DESCRIPTION DE L'OPERATION"), (300.0, "MONTANT ($)")]),
            l(744.0, &[(60.0, "L'OPERATION"), (110.0, "L'INSCRIPTION")]),
            l(730.0, &[(60.0, "1 1 DEC"), (100.0, "12 DEC"), (150.0, "EPICERIE EXEMPLE"), right(330.0, "45,10 $"), (396.0, "Remise gagnee"), right(580.0, "(1,00 $)")]),
            l(722.0, &[(130.0, "12345678901234567890123")]),
            l(714.0, &[(60.0, "20 DEC"), (100.0, "2 1 DEC"), (150.0, "PAYMENT - THANK YOU / PAIEMENT - MERCI"), right(330.0, "(100,00 $)")]),
            l(706.0, &[(130.0, "12345678901234567890123"), (396.0, "Solde de compte precedent"), right(580.0, "100,00 $")]),
            l(698.0, &[(60.0, "3 JAN"), (100.0, "4 JAN"), (150.0, "LIBRAIRIE EXEMPLE"), right(330.0, "1 234,56 $")]),
            l(690.0, &[(130.0, "12345678901234567890123")]),
            l(670.0, &[(150.0, "SOLDE DE COMPTE TOTAL"), right(330.0, "1 279,66 $")]),
        ]];
        let st = parse_statement(&pages).unwrap();
        assert_eq!(st.kind, StatementKind::CreditCard);
        assert_eq!(st.account_last4.as_deref(), Some("4321"));
        let got: Vec<(String, i64)> = st.transactions.iter().map(|t| (t.date.to_string(), t.amount)).collect();
        assert_eq!(got, vec![("2025-12-11".into(), -4510), ("2025-12-20".into(), 10000), ("2026-01-03".into(), -123456)]);
        assert_eq!(st.transactions[0].description, "EPICERIE EXEMPLE");
        assert_eq!((st.check.opening, st.check.closing), (Some(10000), Some(127966)));
        assert_eq!(st.check.ok, Some(true), "{:?}", st.check);
    }

    /// Marge de crédit RBC : montants à l'anglaise, solde dû négatif, colonne d'information
    /// avant Retraits, pas de ligne de solde d'ouverture dans le tableau.
    #[test]
    fn rbc_line_of_credit() {
        let pages = vec![vec![
            l(800.0, &[(120.0, "BANQUE ROYALE DU CANADA")]),
            l(790.0, &[(400.0, "Marge de credit Royale")]),
            l(780.0, &[(330.0, "Du 12 decembre 2025 au 12 janvier 2026")]),
            l(770.0, &[(330.0, "Votre numero de compte de : 12345678-001")]),
            l(700.0, &[(66.0, "Date"), (100.0, "Description"), (250.0, "Montant/Taux/Reference ($)"), (420.0, "Retraits ($)"), (500.0, "Paiements ($)"), (590.0, "Solde du ($)")]),
            l(690.0, &[(66.0, "15 Dec"), (100.0, "Avance de fonds"), right(400.0, "(200.00)"), right(492.0, "200.00"), right(668.0, "-1,200.00")]),
            l(680.0, &[(66.0, "20 Dec"), (100.0, "Paiement recu"), right(578.0, "300.00"), right(668.0, "-900.00")]),
            l(670.0, &[(66.0, "12 Jan"), (100.0, "Imputation des interets"), right(492.0, "12.34")]),
            l(660.0, &[(66.0, "12 Jan"), (100.0, "Frais d'administration"), right(492.0, "5.00"), right(668.0, "-917.34")]),
        ]];
        let st = parse_statement(&pages).unwrap();
        assert_eq!(st.kind, StatementKind::LineOfCredit);
        assert_eq!(st.account_last4.as_deref(), Some("8001"));
        let amounts: Vec<i64> = st.transactions.iter().map(|t| t.amount).collect();
        assert_eq!(amounts, vec![-20000, 30000, -1234, -500]);
        assert_eq!((st.check.opening, st.check.closing), (Some(-100000), Some(-91734)));
        assert_eq!(st.check.ok, Some(true), "{:?}", st.check);
    }

    #[test]
    fn no_period_is_an_error() {
        assert_eq!(parse_statement(&[vec![l(1.0, &[(1.0, "rien")])]]), Err(StatementError::NoPeriod));
    }
}
