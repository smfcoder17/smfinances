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
    CreditCard,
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

/// (jour, mois) au début des mots, dans un ordre ou l'autre. Renvoie aussi le nombre de mots lus.
fn day_month(words: &[Word]) -> Option<(u32, u32)> {
    let a = words.first()?.text.as_str();
    let b = words.get(1)?.text.as_str();
    if let (Some(d), Some(m)) = (day(a), month(b)) {
        return Some((d, m));
    }
    if let (Some(m), Some(d)) = (month(a), day(b)) {
        return Some((d, m));
    }
    // « JAN05 », « 05JAN » collés
    None
}

static AMOUNT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(?-?\$?-?\d{1,3}(?:[,\u{a0} ]?\d{3})*[.,]\d{2}\)?-?\$?$").unwrap());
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
            if close && (prev.text == "$" || prev.text == "-" || prev.text == "-$") && AMOUNT.is_match(&w.text) {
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
const D_KEYS: &[&str] = &["depot", "deposit", "credits"];
const B_KEYS: &[&str] = &["solde", "balance"];
const OPENING: &[&str] = &["opening balance", "solde d'ouverture", "solde initial", "solde au debut", "previous statement balance", "solde du releve precedent", "solde precedent", "previous balance"];
const CLOSING: &[&str] = &["closing balance", "solde de cloture", "solde final", "solde a la fin", "new balance", "nouveau solde"];

#[derive(Debug, Clone, Copy)]
struct Columns {
    withdraw: f32,
    deposit: f32,
    balance: f32,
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
    Some(Columns {
        withdraw: column_edge(line, W_KEYS)?,
        deposit: column_edge(line, D_KEYS)?,
        balance: column_edge(line, B_KEYS)?,
    })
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
static CARD_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\*{2,}|x{4}|•+)\s?(\d{4})\b").unwrap());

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
    let account_last4 = CARD_NO
        .captures(&all_text)
        .or_else(|| ACCOUNT_NO.captures(&all_text))
        .map(|c| c[1].to_string());

    let is_card = pages.iter().flatten().any(card_header);
    let mut st = Statement {
        bank,
        kind: if is_card { StatementKind::CreditCard } else { StatementKind::Account },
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
            if let Some((d, m)) = day_month(rest) {
                current = dated(d, m, end).or(current);
                rest = &rest[2..];
            }
            let left_limit = c.withdraw.min(c.deposit) - 70.0;
            let (mut w, mut dep, mut bal) = (None, None, None);
            let mut desc = Vec::new();
            for word in rest {
                match amount_of(word) {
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
    found
}

fn parse_card(pages: &[Vec<Line>], end: NaiveDate, st: &mut Statement) -> bool {
    let mut found = false;
    for line in pages.iter().flatten() {
        let words = merge_numbers(&line.words);
        let t = norm(&line.text());
        if card_header(line) {
            found = true;
            continue;
        }
        if let Some(v) = balance_line(&t, CLOSING, &words) {
            st.check.closing.get_or_insert(v);
            continue;
        }
        if let Some(v) = balance_line(&t, OPENING, &words) {
            st.check.opening.get_or_insert(v);
            continue;
        }
        if !found {
            continue;
        }
        let Some((d, m)) = day_month(&words) else { continue };
        let mut rest = &words[2..];
        if day_month(rest).is_some() {
            rest = &rest[2..];
        }
        let Some((last, desc)) = rest.split_last() else { continue };
        let Some(v) = amount_of(last) else { continue };
        let Some(date) = dated(d, m, end) else { continue };
        // Sur une carte : montant positif = achat (sortie), négatif = paiement ou remboursement.
        st.transactions.push(ParsedTxn {
            date,
            description: desc.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
            amount: -v,
        });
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

    #[test]
    fn no_period_is_an_error() {
        assert_eq!(parse_statement(&[vec![l(1.0, &[(1.0, "rien")])]]), Err(StatementError::NoPeriod));
    }
}
