//! Coffre local : base SQLite chiffrée avec SQLCipher (AES-256).
//!
//! La clé (32 octets aléatoires) est créée au premier lancement et gardée dans
//! le trousseau du système : Gestionnaire d'identifiants (Windows), Trousseau
//! (macOS) ou Secret Service (Linux). Sans cette clé, le fichier est illisible.

use std::path::Path;

use chrono::NaiveDate;
use rusqlite::{params, Connection};
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::model::{Account, AccountKind, Transaction};

const KEYRING_SERVICE: &str = "smfinances";
const KEYRING_USER: &str = "vault-key";

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("base de données : {0}")]
    Db(#[from] rusqlite::Error),
    #[error("trousseau du système : {0}")]
    Keyring(#[from] keyring::Error),
    #[error("clé invalide ou coffre corrompu")]
    BadKey,
    #[error("génération aléatoire impossible")]
    Random,
    #[error("donnée invalide : {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, VaultError>;

/// Clé de 256 bits, effacée de la mémoire quand elle n'est plus utilisée.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct VaultKey([u8; 32]);

impl VaultKey {
    pub fn generate() -> Result<Self> {
        let mut k = [0u8; 32];
        getrandom::fill(&mut k).map_err(|_| VaultError::Random)?;
        Ok(Self(k))
    }

    fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    fn from_hex(s: &str) -> Result<Self> {
        let bytes = hex::decode(s.trim()).map_err(|_| VaultError::BadKey)?;
        let arr: [u8; 32] = bytes.try_into().map_err(|_| VaultError::BadKey)?;
        Ok(Self(arr))
    }
}

/// D'où vient la clé du coffre.
pub trait KeyProvider {
    fn get_or_create(&self) -> Result<VaultKey>;
}

/// Trousseau du système d'exploitation.
pub struct SystemKeychain;

impl KeyProvider for SystemKeychain {
    fn get_or_create(&self) -> Result<VaultKey> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)?;
        match entry.get_password() {
            Ok(hex) => VaultKey::from_hex(&hex),
            Err(keyring::Error::NoEntry) => {
                let key = VaultKey::generate()?;
                let mut hex = key.to_hex();
                entry.set_password(&hex)?;
                hex.zeroize();
                Ok(key)
            }
            Err(e) => Err(e.into()),
        }
    }
}

/// Clé fixe, pour les tests.
pub struct FixedKey(pub VaultKey);

impl KeyProvider for FixedKey {
    fn get_or_create(&self) -> Result<VaultKey> {
        Ok(self.0.clone())
    }
}

pub struct Vault {
    conn: Connection,
}

const MIGRATIONS: &[&str] = &[
    // v1
    "CREATE TABLE account (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        institution TEXT NOT NULL,
        kind TEXT NOT NULL,
        currency TEXT NOT NULL DEFAULT 'CAD',
        balance INTEGER NOT NULL DEFAULT 0
     );
     CREATE TABLE txn (
        id TEXT PRIMARY KEY,
        account_id TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
        date TEXT NOT NULL,
        amount INTEGER NOT NULL,
        description TEXT NOT NULL,
        category TEXT
     );
     CREATE INDEX txn_account_date ON txn(account_id, date);
     CREATE TABLE egress_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at TEXT NOT NULL,
        brain TEXT NOT NULL,
        payload TEXT NOT NULL
     );",
    // v2 : catégorisation et journal des changements faits par le cerveau (annulables).
    "ALTER TABLE txn ADD COLUMN category_source TEXT;
     CREATE TABLE rule (
        pattern TEXT PRIMARY KEY,
        category TEXT NOT NULL,
        source TEXT NOT NULL
     );
     CREATE TABLE action_log (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at TEXT NOT NULL,
        actor TEXT NOT NULL,
        action TEXT NOT NULL,
        undo TEXT NOT NULL
     );",
    // v3 : réglages (profil de la personne, préférences)
    "CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
];

impl Vault {
    /// Ouvre (ou crée) le coffre chiffré.
    pub fn open(path: impl AsRef<Path>, keys: &dyn KeyProvider) -> Result<Self> {
        let conn = Connection::open(path)?;
        let key = keys.get_or_create()?;
        // Clé brute (x'…') : pas de dérivation par mot de passe, la clé est déjà aléatoire.
        let mut pragma = format!("PRAGMA key = \"x'{}'\";", key.to_hex());
        let applied = conn.execute_batch(&pragma);
        pragma.zeroize();
        applied?;
        // Une mauvaise clé ne se voit qu'à la première lecture.
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
            .map_err(|_| VaultError::BadKey)?;
        conn.execute_batch(
            "PRAGMA cipher_memory_security = ON;
             PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;",
        )?;
        let mut v = Self { conn };
        v.migrate()?;
        Ok(v)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tx = self.conn.transaction()?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            tx.execute_batch(sql)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn upsert_account(&self, a: &Account) -> Result<()> {
        self.conn.execute(
            "INSERT INTO account (id, name, institution, kind, currency, balance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = ?2, institution = ?3, kind = ?4,
                currency = ?5, balance = ?6",
            params![a.id, a.name, a.institution, a.kind.as_str(), a.currency, a.balance],
        )?;
        Ok(())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut st = self.conn.prepare(
            "SELECT id, name, institution, kind, currency, balance FROM account ORDER BY institution, name",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        rows.map(|row| {
            let (id, name, institution, kind, currency, balance) = row?;
            let kind = AccountKind::parse(&kind).ok_or_else(|| VaultError::Invalid(kind))?;
            Ok(Account { id, name, institution, kind, currency, balance })
        })
        .collect()
    }

    /// Ajoute des transactions ; un identifiant déjà connu est ignoré (réimport sans doublons).
    pub fn insert_transactions(&mut self, txns: &[Transaction]) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let mut n = 0;
        {
            let mut st = tx.prepare(
                "INSERT OR IGNORE INTO txn (id, account_id, date, amount, description, category)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for t in txns {
                n += st.execute(params![
                    t.id,
                    t.account_id,
                    t.date.to_string(),
                    t.amount,
                    t.description,
                    t.category
                ])?;
            }
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn transactions_between(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<Transaction>> {
        let mut st = self.conn.prepare(
            "SELECT id, account_id, date, amount, description, category FROM txn
             WHERE date >= ?1 AND date <= ?2 ORDER BY date",
        )?;
        let rows = st.query_map(params![from.to_string(), to.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?;
        rows.map(|row| {
            let (id, account_id, date, amount, description, category) = row?;
            let date = date.parse().map_err(|_| VaultError::Invalid(date))?;
            Ok(Transaction { id, account_id, date, amount, description, category })
        })
        .collect()
    }

    /// Journal de tout ce qui part vers un cerveau externe (texte déjà caviardé).
    pub fn log_egress(&self, brain: &str, payload: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO egress_log (at, brain, payload) VALUES (datetime('now'), ?1, ?2)",
            params![brain, payload],
        )?;
        Ok(())
    }

    pub fn transaction(&self, id: &str) -> Result<Option<Transaction>> {
        let mut st = self.conn.prepare(
            "SELECT id, account_id, date, amount, description, category FROM txn WHERE id = ?1",
        )?;
        let mut rows = st.query(params![id])?;
        let Some(r) = rows.next()? else { return Ok(None) };
        let date: String = r.get(2)?;
        Ok(Some(Transaction {
            id: r.get(0)?,
            account_id: r.get(1)?,
            date: date.parse().map_err(|_| VaultError::Invalid(date))?,
            amount: r.get(3)?,
            description: r.get(4)?,
            category: r.get(5)?,
        }))
    }

    /// Change la catégorie ; renvoie l'ancienne (pour pouvoir annuler).
    pub fn set_category(&self, id: &str, category: Option<&str>, source: &str) -> Result<Option<String>> {
        let prev = self
            .transaction(id)?
            .ok_or_else(|| VaultError::Invalid(format!("transaction inconnue : {id}")))?
            .category;
        self.conn.execute(
            "UPDATE txn SET category = ?2, category_source = ?3 WHERE id = ?1",
            params![id, category, source],
        )?;
        Ok(prev)
    }

    pub fn all_transactions(&self) -> Result<Vec<Transaction>> {
        let lo = NaiveDate::from_ymd_opt(1900, 1, 1).expect("date");
        let hi = NaiveDate::from_ymd_opt(9999, 12, 31).expect("date");
        self.transactions_between(lo, hi)
    }

    pub fn save_rule(&self, rule: &crate::categorize::Rule) -> Result<()> {
        let src = match rule.source {
            crate::categorize::Source::User => "user",
            crate::categorize::Source::Builtin => "builtin",
            crate::categorize::Source::AiSuggested => "ai",
        };
        self.conn.execute(
            "INSERT INTO rule (pattern, category, source) VALUES (?1, ?2, ?3)
             ON CONFLICT(pattern) DO UPDATE SET category = ?2, source = ?3",
            params![rule.pattern, rule.category, src],
        )?;
        Ok(())
    }

    pub fn delete_rule(&self, pattern: &str) -> Result<()> {
        self.conn.execute("DELETE FROM rule WHERE pattern = ?1", params![pattern])?;
        Ok(())
    }

    pub fn rules(&self) -> Result<Vec<crate::categorize::Rule>> {
        let mut st = self.conn.prepare("SELECT pattern, category FROM rule ORDER BY rowid DESC")?;
        let rows = st.query_map([], |r| {
            Ok(crate::categorize::Rule {
                pattern: r.get(0)?,
                category: r.get(1)?,
                source: crate::categorize::Source::User,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Journalise une action (avec de quoi l'annuler).
    pub fn log_action(&self, actor: &str, action: &str, undo: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO action_log (at, actor, action, undo) VALUES (datetime('now'), ?1, ?2, ?3)",
            params![actor, action, undo],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Retire la dernière action du journal et renvoie son « undo ».
    pub fn pop_action(&self) -> Result<Option<(i64, String)>> {
        let row = self
            .conn
            .query_row("SELECT id, undo FROM action_log ORDER BY id DESC LIMIT 1", [], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            });
        match row {
            Ok((id, undo)) => {
                self.conn.execute("DELETE FROM action_log WHERE id = ?1", params![id])?;
                Ok(Some((id, undo)))
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        match self.conn.query_row("SELECT value FROM setting WHERE key = ?1", params![key], |r| r.get(0)) {
            Ok(v) => Ok(Some(v)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn egress_count(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT count(*) FROM egress_log", [], |r| r.get(0))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(b: u8) -> FixedKey {
        FixedKey(VaultKey([b; 32]))
    }

    fn sample_account() -> Account {
        Account {
            id: "a1".into(),
            name: "Compte courant".into(),
            institution: "Banque".into(),
            kind: AccountKind::Chequing,
            currency: "CAD".into(),
            balance: 123_456,
        }
    }

    #[test]
    fn round_trip_with_right_key() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("coffre.db");
        {
            let mut v = Vault::open(&path, &key(7)).unwrap();
            v.upsert_account(&sample_account()).unwrap();
            let t = Transaction {
                id: "t1".into(),
                account_id: "a1".into(),
                date: NaiveDate::from_ymd_opt(2026, 11, 3).unwrap(),
                amount: -1599,
                description: "NETFLIX.COM".into(),
                category: Some("Abonnements".into()),
            };
            assert_eq!(v.insert_transactions(&[t.clone(), t]).unwrap(), 1, "doublon ignoré");
        }
        let v = Vault::open(&path, &key(7)).unwrap();
        assert_eq!(v.accounts().unwrap(), vec![sample_account()]);
        let from = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        let to = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        assert_eq!(v.transactions_between(from, to).unwrap().len(), 1);
    }

    #[test]
    fn wrong_key_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("coffre.db");
        Vault::open(&path, &key(1)).unwrap().upsert_account(&sample_account()).unwrap();
        assert!(matches!(Vault::open(&path, &key(2)), Err(VaultError::BadKey)));
    }

    #[test]
    fn file_on_disk_is_not_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("coffre.db");
        let v = Vault::open(&path, &key(3)).unwrap();
        v.upsert_account(&sample_account()).unwrap();
        v.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        drop(v);
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"));
        let needle = b"Compte courant";
        assert!(!bytes.windows(needle.len()).any(|w| w == needle));
    }

    #[test]
    fn egress_is_logged() {
        let dir = tempfile::tempdir().unwrap();
        let v = Vault::open(dir.path().join("c.db"), &key(4)).unwrap();
        v.log_egress("ollama:qwen3", "Total abonnements : 214 $").unwrap();
        assert_eq!(v.egress_count().unwrap(), 1);
    }
}
