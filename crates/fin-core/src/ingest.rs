//! Lecture des relevés déposés dans l'app (glisser-déposer), sans IA.
//!
//! Chaque transaction est séparée en deux :
//! - la partie **confidentielle** (libellé brut avec numéros, noms, références),
//!   qui reste dans le coffre chiffré ;
//! - la partie **anonymisée** (date, montant, marchand caviardé, catégorie),
//!   la seule que le cerveau peut lire.
//!
//! Formats : CSV (en-têtes français ou anglais, `,` ou `;`, virgule décimale)
//! et OFX/QFX. Les PDF passent par un extracteur de texte (étape suivante du projet).

use chrono::NaiveDate;
use serde::Serialize;
use thiserror::Error;

use crate::model::Transaction;
use crate::redact::Redactor;

#[derive(Debug, Error, PartialEq)]
pub enum IngestError {
    #[error("format non reconnu")]
    UnknownFormat,
    #[error("colonnes introuvables (date, description, montant)")]
    MissingColumns,
    #[error("ligne {0} illisible : {1}")]
    BadLine(usize, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Ofx,
}

pub fn detect(name: &str, bytes: &[u8]) -> Option<Format> {
    let lower = name.to_lowercase();
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_uppercase();
    if lower.ends_with(".ofx") || lower.ends_with(".qfx") || head.contains("OFXHEADER") || head.contains("<OFX>") {
        Some(Format::Ofx)
    } else if lower.ends_with(".csv") || lower.ends_with(".txt") {
        Some(Format::Csv)
    } else {
        None
    }
}

/// Identifiant stable (FNV-1a 64 bits) : un relevé importé deux fois ne crée pas de doublons.
pub fn stable_id(account_id: &str, date: NaiveDate, amount: i64, raw: &str, n: usize) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in format!("{account_id}|{date}|{amount}|{raw}|{n}").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("t{h:016x}")
}

/// « 1 234,56 », « -1,234.56 », « (12.00) », « 12,00 $ » → cents.
pub fn parse_amount(s: &str) -> Option<i64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let neg = t.starts_with('-') || (t.starts_with('(') && t.ends_with(')'));
    let cleaned: String = t.chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect();
    let (int, frac) = match cleaned.rfind([',', '.']) {
        Some(i) if cleaned.len() - i - 1 <= 2 => (&cleaned[..i], &cleaned[i + 1..]),
        _ => (cleaned.as_str(), ""),
    };
    let int: String = int.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut frac = frac.to_string();
    while frac.len() < 2 {
        frac.push('0');
    }
    let v: i64 = format!("{}{}", if int.is_empty() { "0" } else { &int }, frac).parse().ok()?;
    Some(if neg { -v } else { v })
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let t = s.trim();
    for f in ["%Y-%m-%d", "%Y/%m/%d", "%d/%m/%Y", "%m/%d/%Y", "%Y%m%d", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(t.get(..10.min(t.len())).unwrap_or(t), f) {
            return Some(d);
        }
        if let Ok(d) = NaiveDate::parse_from_str(t.get(..8.min(t.len())).unwrap_or(t), f) {
            return Some(d);
        }
    }
    None
}

fn split_csv_line(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).collect()
}

fn find(headers: &[String], names: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let h = h.to_lowercase();
        names.iter().any(|n| h == *n || h.contains(n))
    })
}

pub fn parse_csv(text: &str, account_id: &str) -> Result<Vec<Transaction>, IngestError> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or(IngestError::MissingColumns)?;
    let sep = if header.matches(';').count() > header.matches(',').count() { ';' } else { ',' };
    let headers = split_csv_line(header, sep);
    let date_i = find(&headers, &["date"]).ok_or(IngestError::MissingColumns)?;
    let desc_i = find(&headers, &["description", "libellé", "libelle", "détails", "details", "marchand", "payee"])
        .ok_or(IngestError::MissingColumns)?;
    let amount_i = find(&headers, &["montant", "amount"]);
    let debit_i = find(&headers, &["débit", "debit", "retrait", "withdrawal"]);
    let credit_i = find(&headers, &["crédit", "credit", "dépôt", "depot", "deposit"]);
    if amount_i.is_none() && debit_i.is_none() && credit_i.is_none() {
        return Err(IngestError::MissingColumns);
    }
    let mut out = Vec::new();
    for (n, line) in lines.enumerate() {
        let cols = split_csv_line(line, sep);
        let get = |i: Option<usize>| i.and_then(|i| cols.get(i)).map(String::as_str).unwrap_or("");
        let date = parse_date(get(Some(date_i))).ok_or_else(|| IngestError::BadLine(n + 2, "date".into()))?;
        let amount = match amount_i {
            Some(_) => parse_amount(get(amount_i)),
            None => match (parse_amount(get(debit_i)), parse_amount(get(credit_i))) {
                (Some(d), _) if d != 0 => Some(-d.abs()),
                (_, Some(c)) => Some(c.abs()),
                _ => None,
            },
        }
        .ok_or_else(|| IngestError::BadLine(n + 2, "montant".into()))?;
        let raw = get(Some(desc_i)).to_string();
        out.push(Transaction {
            id: stable_id(account_id, date, amount, &raw, n),
            account_id: account_id.into(),
            date,
            amount,
            description: raw,
            category: None,
        });
    }
    Ok(out)
}

fn ofx_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let start = block.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

pub fn parse_ofx(text: &str, account_id: &str) -> Result<Vec<Transaction>, IngestError> {
    let mut out = Vec::new();
    for (n, block) in text.split("<STMTTRN>").skip(1).enumerate() {
        let block = block.split("</STMTTRN>").next().unwrap_or(block);
        let date = ofx_tag(block, "DTPOSTED").and_then(|d| parse_date(&d))
            .ok_or_else(|| IngestError::BadLine(n + 1, "DTPOSTED".into()))?;
        let amount = ofx_tag(block, "TRNAMT").and_then(|a| parse_amount(&a))
            .ok_or_else(|| IngestError::BadLine(n + 1, "TRNAMT".into()))?;
        let name = ofx_tag(block, "NAME").unwrap_or_default();
        let memo = ofx_tag(block, "MEMO").unwrap_or_default();
        let raw = if memo.is_empty() { name } else { format!("{name} {memo}") };
        let fitid = ofx_tag(block, "FITID").unwrap_or_default();
        out.push(Transaction {
            id: if fitid.is_empty() { stable_id(account_id, date, amount, &raw, n) } else { format!("ofx-{account_id}-{fitid}") },
            account_id: account_id.into(),
            date,
            amount,
            description: raw,
            category: None,
        });
    }
    if out.is_empty() { Err(IngestError::UnknownFormat) } else { Ok(out) }
}

/// Partie lisible par le cerveau. Aucune donnée personnelle : marchand caviardé,
/// compte remplacé par une étiquette.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PublicTxn {
    pub id: String,
    pub date: NaiveDate,
    pub amount: i64,
    pub merchant: String,
    pub category: Option<String>,
}

/// Sépare une transaction : la partie publique est caviardée, le libellé brut reste au coffre.
pub fn split(t: &Transaction, redactor: &mut Redactor) -> PublicTxn {
    PublicTxn {
        id: t.id.clone(),
        date: t.date,
        amount: t.amount,
        merchant: redactor.redact(&t.description).text,
        category: t.category.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::redact::Kind;

    #[test]
    fn amounts() {
        assert_eq!(parse_amount("1 234,56"), Some(123456));
        assert_eq!(parse_amount("-1,234.56"), Some(-123456));
        assert_eq!(parse_amount("(12.00)"), Some(-1200));
        assert_eq!(parse_amount("16,99 $"), Some(1699));
        assert_eq!(parse_amount("45"), Some(4500));
        assert_eq!(parse_amount(""), None);
    }

    #[test]
    fn french_csv_with_debit_credit_columns() {
        let csv = "Date;Description;Débit;Crédit\n\
                   2026-11-03;NETFLIX.COM 866-579-7172;16,99;\n\
                   2026-11-05;Virement de Marie Exemple réf. 81234-5678901;;450,00\n";
        let t = parse_csv(csv, "dj-cheq").unwrap();
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].amount, -1699);
        assert_eq!(t[1].amount, 45000);
        // Même fichier, mêmes identifiants : pas de doublons au réimport.
        assert_eq!(parse_csv(csv, "dj-cheq").unwrap()[1].id, t[1].id);
    }

    #[test]
    fn english_csv_with_amount_column() {
        let csv = "Transaction Date,Description,Amount\n11/03/2026,\"SPOTIFY, STOCKHOLM\",-12.99\n";
        let t = parse_csv(csv, "rbc").unwrap();
        assert_eq!(t[0].description, "SPOTIFY, STOCKHOLM");
        assert_eq!(t[0].amount, -1299);
    }

    #[test]
    fn ofx() {
        let ofx = "OFXHEADER:100\n<OFX><BANKTRANLIST><STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261103120000\
                   <TRNAMT>-16.99<FITID>abc1<NAME>NETFLIX.COM</STMTTRN></BANKTRANLIST></OFX>";
        assert_eq!(detect("releve.qfx", ofx.as_bytes()), Some(Format::Ofx));
        let t = parse_ofx(ofx, "visa").unwrap();
        assert_eq!(t[0].amount, -1699);
        assert_eq!(t[0].id, "ofx-visa-abc1");
        assert_eq!(t[0].date, NaiveDate::from_ymd_opt(2026, 11, 3).unwrap());
    }

    #[test]
    fn split_keeps_secrets_out_of_public_part() {
        let csv = "Date;Description;Montant\n2026-11-05;Virement de Marie Exemple réf. 81234-5678901;450,00\n";
        let t = &parse_csv(csv, "a").unwrap()[0];
        let mut r = Redactor::new();
        r.add_term("Marie Exemple", Kind::Person);
        let p = split(t, &mut r);
        assert!(!p.merchant.contains("Marie"));
        assert!(!p.merchant.contains("5678901"));
        assert_eq!(p.amount, 45000);
        assert!(t.description.contains("Marie"), "le brut reste intact pour le coffre");
    }
}
