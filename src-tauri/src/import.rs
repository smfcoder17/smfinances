//! Import en un coup d'un dossier (ou de fichiers) de relevés : CSV, OFX/QFX, PDF.
//!
//! Tout se passe sur le PC, sans IA. Les doublons sont ignorés (identifiants stables),
//! les transactions sont classées par les règles locales, et chaque relevé PDF est
//! contrôlé (solde d'ouverture + mouvements = solde de clôture).

use std::path::{Path, PathBuf};

use fin_core::categorize::Categorizer;
use fin_core::ingest::{self, stable_id, Format};
use fin_core::model::{Account, AccountKind, Transaction};
use fin_core::vault::Vault;
use fin_pdf::{extract_lines, parse_statement, PdfEngine, StatementKind};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    /// Lu, et soldes vérifiés.
    Ok,
    /// Lu, mais pas de soldes pour vérifier.
    Unchecked,
    /// Lu, mais la somme ne tombe pas juste : à vérifier.
    Mismatch,
    /// Illisible ou format inconnu.
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileReport {
    pub file: String,
    /// Chemin complet, gardé sur le PC : sert à produire le gabarit masqué.
    pub path: String,
    pub status: FileStatus,
    pub account: Option<String>,
    pub transactions: usize,
    pub new: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub files: Vec<FileReport>,
    pub new_transactions: usize,
    pub categorized: usize,
}

const EXTENSIONS: &[&str] = &["pdf", "csv", "ofx", "qfx"];

/// Fichiers de relevés d'un dossier, sous-dossiers compris, triés par nom.
pub fn collect(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = paths.to_vec();
    while let Some(p) = stack.pop() {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
        {
            out.push(p);
        }
    }
    out.sort();
    out
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn import(vault: &mut Vault, pdf: Option<&PdfEngine>, paths: &[PathBuf]) -> ImportReport {
    let mut files = Vec::new();
    let mut new_total = 0;
    let mut known: Vec<Account> = vault.accounts().unwrap_or_default();
    for path in collect(paths) {
        let report = match import_one(vault, pdf, &path, &mut known) {
            Ok(r) => r,
            Err(message) => FileReport {
                file: name(&path),
                path: String::new(),
                status: FileStatus::Failed,
                account: None,
                transactions: 0,
                new: 0,
                message,
            },
        };
        new_total += report.new;
        let mut report = report;
        report.path = path.to_string_lossy().into_owned();
        files.push(report);
    }
    let categorized = categorize_all(vault).unwrap_or(0);
    ImportReport { files, new_transactions: new_total, categorized }
}

/// Classe par règles toutes les transactions sans catégorie.
pub fn categorize_all(vault: &Vault) -> Result<usize, String> {
    let cat = Categorizer::new(vault.rules().map_err(|e| e.to_string())?);
    let mut n = 0;
    for t in vault.all_transactions().map_err(|e| e.to_string())?.into_iter().filter(|t| t.category.is_none()) {
        if let Some((c, _)) = cat.categorize(&t.description, t.amount) {
            vault.set_category(&t.id, Some(&c), "rule").map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

fn import_one(vault: &mut Vault, pdf: Option<&PdfEngine>, path: &Path, known: &mut Vec<Account>) -> Result<FileReport, String> {
    let file = name(path);
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ext == "pdf" {
        let engine = pdf.ok_or("lecteur PDF indisponible (PDFium manquant)")?;
        let pages = extract_lines(engine, path).map_err(|e| format!("PDF illisible : {e}"))?;
        let st = parse_statement(&pages).map_err(|e| e.to_string())?;
        let (kind, label) = match st.kind {
            StatementKind::Account => (AccountKind::Chequing, "Compte"),
            StatementKind::Savings => (AccountKind::Savings, "Épargne"),
            StatementKind::CreditCard => (AccountKind::CreditCard, "Carte de crédit"),
            StatementKind::LineOfCredit => (AccountKind::Loan, "Marge de crédit"),
        };
        let last4 = st.account_last4.clone().unwrap_or_else(|| "????".into());
        let id = format!("{}-{}-{}", st.bank.to_lowercase(), kind.as_str(), last4);
        // Solde du compte : celui du relevé le plus récent.
        let closing = st.check.closing.unwrap_or(0);
        let account = Account {
            id: id.clone(),
            name: format!("{label} •••{last4}"),
            institution: st.bank.clone(),
            kind,
            currency: "CAD".into(),
            balance: closing.abs(),
        };
        upsert_latest(vault, known, account, st.period_end)?;
        let txns: Vec<Transaction> = st
            .transactions
            .iter()
            .enumerate()
            .map(|(n, t)| Transaction {
                id: stable_id(&id, t.date, t.amount, &t.description, n),
                account_id: id.clone(),
                date: t.date,
                amount: t.amount,
                description: t.description.clone(),
                category: None,
            })
            .collect();
        let new = vault.insert_transactions(&txns).map_err(|e| e.to_string())?;
        let (status, mut message) = match st.check.ok {
            Some(true) => (FileStatus::Ok, "soldes vérifiés".to_string()),
            Some(false) => (
                FileStatus::Mismatch,
                format!(
                    "la somme ne tombe pas juste (calculé {} $, relevé {} $) : à vérifier",
                    money(st.check.computed_closing.unwrap_or(0)),
                    money(st.check.closing.unwrap_or(0))
                ),
            ),
            None => (FileStatus::Unchecked, "soldes absents, contrôle impossible".to_string()),
        };
        if new == 0 && !txns.is_empty() {
            message.push_str(" · déjà importé (doublon ignoré)");
        } else if txns.is_empty() {
            message.push_str(" · aucune opération pendant la période");
        }
        return Ok(FileReport { file, path: String::new(), status, account: Some(format!("{} {}", st.bank, account_name(known, &id))), transactions: txns.len(), new, message });
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let id = format!("fichier-{}", stem.chars().filter(|c| c.is_alphanumeric()).take(24).collect::<String>());
    let txns = match ingest::detect(&file, &bytes) {
        Some(Format::Ofx) => ingest::parse_ofx(&text, &id),
        Some(Format::Csv) => ingest::parse_csv(&text, &id),
        None => return Err("format non reconnu".into()),
    }
    .map_err(|e| e.to_string())?;
    if !known.iter().any(|a| a.id == id) {
        let a = Account { id: id.clone(), name: stem.clone(), institution: "Import".into(), kind: AccountKind::Chequing, currency: "CAD".into(), balance: 0 };
        vault.upsert_account(&a).map_err(|e| e.to_string())?;
        known.push(a);
    }
    let new = vault.insert_transactions(&txns).map_err(|e| e.to_string())?;
    Ok(FileReport { file, path: String::new(), status: FileStatus::Unchecked, account: Some(stem), transactions: txns.len(), new, message: "importé (pas de soldes dans ce format)".into() })
}

fn account_name(known: &[Account], id: &str) -> String {
    known.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_default()
}

/// Garde le solde du relevé le plus récent pour chaque compte.
fn upsert_latest(vault: &Vault, known: &mut Vec<Account>, account: Account, end: Option<chrono::NaiveDate>) -> Result<(), String> {
    let key = format!("periode:{}", account.id);
    let prev = vault.setting(&key).map_err(|e| e.to_string())?;
    let end_s = end.map(|d| d.to_string()).unwrap_or_default();
    if prev.as_deref().is_none_or(|p| end_s.as_str() >= p) {
        vault.upsert_account(&account).map_err(|e| e.to_string())?;
        vault.set_setting(&key, &end_s).map_err(|e| e.to_string())?;
        known.retain(|a| a.id != account.id);
        known.push(account);
    }
    Ok(())
}

fn money(c: i64) -> String {
    format!("{:.2}", c as f64 / 100.0).replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use fin_core::vault::{FixedKey, VaultKey};

    #[test]
    fn imports_folder_once_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("RBC 2026");
        std::fs::create_dir_all(folder.join("janvier")).unwrap();
        std::fs::write(
            folder.join("janvier/compte.csv"),
            "Date;Description;Montant\n2026-01-02;IGA EXTRA;-87,30\n2026-01-03;NETFLIX.COM;-16,99\n2026-01-03;BOUTIQUE ZED;-5,00\n",
        )
        .unwrap();
        std::fs::write(folder.join("notes.txt.bak"), "ignoré").unwrap();
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../crates/fin-pdf/tests/fixtures/rbc-compte-fr-synthetique.pdf");
        std::fs::copy(fixture, folder.join("releve-janvier.pdf")).unwrap();

        let mut vault = Vault::open(dir.path().join("c.db"), &FixedKey(VaultKey::generate().unwrap())).unwrap();
        let pdf = std::env::var_os("PDFIUM_DIR").and_then(|d| PdfEngine::load(Some(Path::new(&d))).ok());

        let r = import(&mut vault, pdf.as_ref(), std::slice::from_ref(&folder));
        assert_eq!(r.files.len(), 2, "{:#?}", r.files);
        let csv = r.files.iter().find(|f| f.file == "compte.csv").unwrap();
        assert_eq!(csv.new, 3);
        assert_eq!(r.categorized, if pdf.is_some() { 5 } else { 2 }, "{r:#?}");
        let pdf_report = r.files.iter().find(|f| f.file == "releve-janvier.pdf").unwrap();
        if pdf.is_some() {
            assert_eq!(pdf_report.status, FileStatus::Ok, "{pdf_report:#?}");
            assert_eq!(pdf_report.new, 4);
            let acc = vault.accounts().unwrap();
            let rbc = acc.iter().find(|a| a.institution == "RBC").unwrap();
            assert_eq!(rbc.name, "Compte •••8901");
            assert_eq!(rbc.balance, 276238);
        } else {
            assert_eq!(pdf_report.status, FileStatus::Failed);
        }

        // Deuxième import du même dossier : rien de nouveau.
        let again = import(&mut vault, pdf.as_ref(), &[folder]);
        assert_eq!(again.new_transactions, 0);
    }
}
