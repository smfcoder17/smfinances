//! Outils du cerveau (Ollama, Claude API, ou Claude Desktop par MCP).
//!
//! Le cerveau **lit toutes les données, mais anonymisées** : marchands caviardés,
//! comptes remplacés par des étiquettes, jamais le libellé brut ni un PDF.
//! Il **peut mettre à jour l'app**, mais seulement ses réglages de classement
//! (catégories, règles). Chaque changement est journalisé et annulable.
//! Aucun outil ne touche à l'argent : pas de virement, de paiement ou d'envoi.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use thiserror::Error;

use crate::categorize::{Categorizer, Rule, Source, CATEGORIES};
use crate::ingest::{split, PublicTxn};
use crate::recurring;
use crate::redact::Redactor;
use crate::vault::{Vault, VaultError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum Tool {
    /// Transactions anonymisées.
    ListTransactions {
        from: NaiveDate,
        to: NaiveDate,
        #[serde(default)]
        uncategorized_only: bool,
    },
    /// Totaux par catégorie sur une période.
    SpendingByCategory { from: NaiveDate, to: NaiveDate },
    /// Abonnements et paiements récurrents détectés.
    ListRecurring,
    /// Catégories permises.
    ListCategories,
    /// Écriture : change la catégorie d'une transaction.
    SetCategory { id: String, category: String },
    /// Écriture : crée une règle « marchand → catégorie » et l'applique aux transactions sans catégorie.
    CreateRule { merchant: String, category: String },
}

impl Tool {
    pub fn is_write(&self) -> bool {
        matches!(self, Tool::SetCategory { .. } | Tool::CreateRule { .. })
    }
}

#[derive(Debug, Error)]
pub enum AgentError {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("refusé : {0}")]
    Refused(String),
}

pub type Result<T> = std::result::Result<T, AgentError>;

/// Description des outils au format JSON Schema (Ollama, API Claude et MCP l'acceptent).
pub fn tool_schemas() -> Value {
    let period = json!({
        "from": {"type": "string", "format": "date"},
        "to": {"type": "string", "format": "date"}
    });
    json!([
        {"name": "list_transactions", "description": "Transactions anonymisées (date, montant en cents, marchand caviardé, catégorie).",
         "input_schema": {"type": "object", "properties": {"from": period["from"], "to": period["to"], "uncategorized_only": {"type": "boolean"}}, "required": ["from", "to"]}},
        {"name": "spending_by_category", "description": "Total des dépenses par catégorie, en cents.",
         "input_schema": {"type": "object", "properties": period, "required": ["from", "to"]}},
        {"name": "list_recurring", "description": "Abonnements et paiements récurrents détectés localement.",
         "input_schema": {"type": "object", "properties": {}}},
        {"name": "list_categories", "description": "Catégories permises.",
         "input_schema": {"type": "object", "properties": {}}},
        {"name": "set_category", "description": "Change la catégorie d'une transaction (annulable).",
         "input_schema": {"type": "object", "properties": {"id": {"type": "string"}, "category": {"type": "string", "enum": CATEGORIES}}, "required": ["id", "category"]}},
        {"name": "create_rule", "description": "Règle marchand → catégorie, appliquée aux transactions sans catégorie (annulable).",
         "input_schema": {"type": "object", "properties": {"merchant": {"type": "string"}, "category": {"type": "string", "enum": CATEGORIES}}, "required": ["merchant", "category"]}}
    ])
}

pub struct Agent<'a> {
    pub vault: &'a Vault,
    pub redactor: &'a mut Redactor,
    /// Qui agit, pour le journal (ex. « ollama:qwen3 »).
    pub actor: String,
    /// Si faux, les outils d'écriture sont refusés (mode lecture seule).
    pub allow_writes: bool,
}

impl Agent<'_> {
    pub fn call(&mut self, tool: Tool) -> Result<Value> {
        if tool.is_write() && !self.allow_writes {
            return Err(AgentError::Refused("mode lecture seule".into()));
        }
        let out = match tool {
            Tool::ListTransactions { from, to, uncategorized_only } => {
                let rows: Vec<PublicTxn> = self
                    .vault
                    .transactions_between(from, to)?
                    .iter()
                    .filter(|t| !uncategorized_only || t.category.is_none())
                    .map(|t| split(t, self.redactor))
                    .collect();
                json!(rows)
            }
            Tool::SpendingByCategory { from, to } => {
                let mut totals: BTreeMap<String, i64> = BTreeMap::new();
                for t in self.vault.transactions_between(from, to)?.iter().filter(|t| t.amount < 0) {
                    *totals.entry(t.category.clone().unwrap_or_else(|| "Non classé".into())).or_default() += -t.amount;
                }
                json!(totals)
            }
            Tool::ListRecurring => {
                let txns = self.vault.all_transactions()?;
                let list: Vec<Value> = recurring::detect(&txns)
                    .into_iter()
                    .map(|r| json!({
                        "merchant": self.redactor.redact(&r.merchant).text,
                        "cadence": r.cadence, "amount": r.amount, "monthly_cost": r.monthly_cost,
                        "occurrences": r.occurrences, "last_date": r.last_date
                    }))
                    .collect();
                json!(list)
            }
            Tool::ListCategories => json!(CATEGORIES),
            Tool::SetCategory { id, category } => {
                check_category(&category)?;
                let prev = self.vault.set_category(&id, Some(&category), "ai")?;
                self.vault.log_action(
                    &self.actor,
                    &json!({"set_category": {"id": id, "category": category}}).to_string(),
                    &json!({"set_category": {"id": id, "category": prev}}).to_string(),
                )?;
                json!({"ok": true})
            }
            Tool::CreateRule { merchant, category } => {
                check_category(&category)?;
                // Le cerveau voit le marchand caviardé : on refuse une étiquette comme motif.
                if merchant.contains('[') {
                    return Err(AgentError::Refused("une étiquette caviardée ne peut pas servir de règle".into()));
                }
                let mut cat = Categorizer::new(self.vault.rules()?);
                let rule: Rule = cat
                    .learn(&merchant, &category)
                    .ok_or_else(|| AgentError::Refused("marchand vide".into()))?;
                self.vault.save_rule(&Rule { source: Source::User, ..rule.clone() })?;
                let mut changed = Vec::new();
                for t in self.vault.all_transactions()?.into_iter().filter(|t| t.category.is_none()) {
                    if let Some((c, Source::User)) = cat.categorize(&t.description, t.amount) {
                        if c == category {
                            self.vault.set_category(&t.id, Some(&c), "rule")?;
                            changed.push(t.id);
                        }
                    }
                }
                self.vault.log_action(
                    &self.actor,
                    &json!({"create_rule": {"pattern": rule.pattern, "category": category}}).to_string(),
                    &json!({"delete_rule": {"pattern": rule.pattern, "reset": changed}}).to_string(),
                )?;
                json!({"ok": true, "pattern": rule.pattern, "applied_to": changed.len()})
            }
        };
        if let Ok(text) = serde_json::to_string(&out) {
            self.vault.log_egress(&self.actor, &text)?;
        }
        Ok(out)
    }

    /// Annule la dernière action journalisée (du cerveau ou de toi).
    pub fn undo_last(&mut self) -> Result<bool> {
        let Some((_, undo)) = self.vault.pop_action()? else { return Ok(false) };
        let v: Value = serde_json::from_str(&undo).map_err(|e| AgentError::Refused(e.to_string()))?;
        if let Some(sc) = v.get("set_category") {
            let id = sc["id"].as_str().unwrap_or_default();
            self.vault.set_category(id, sc["category"].as_str(), "undo")?;
        } else if let Some(dr) = v.get("delete_rule") {
            self.vault.delete_rule(dr["pattern"].as_str().unwrap_or_default())?;
            for id in dr["reset"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                self.vault.set_category(id, None, "undo")?;
            }
        }
        Ok(true)
    }
}

fn check_category(c: &str) -> Result<()> {
    if Categorizer::is_known(c) {
        Ok(())
    } else {
        Err(AgentError::Refused(format!("catégorie inconnue : {c}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::parse_csv;
    use crate::model::{Account, AccountKind};
    use crate::redact::Kind;
    use crate::vault::{FixedKey, VaultKey};

    fn setup(dir: &std::path::Path) -> Vault {
        let mut v = Vault::open(dir.join("c.db"), &FixedKey(test_key())).unwrap();
        v.upsert_account(&Account {
            id: "a".into(), name: "Courant".into(), institution: "B".into(),
            kind: AccountKind::Chequing, currency: "CAD".into(), balance: 0,
        }).unwrap();
        let csv = "Date;Description;Montant\n\
                   2026-11-03;BOUTIQUE ZED 4411;-20,00\n\
                   2026-11-10;BOUTIQUE ZED 4411;-35,00\n\
                   2026-11-12;Virement de Marie Exemple réf. 81234-5678901;450,00\n";
        v.insert_transactions(&parse_csv(csv, "a").unwrap()).unwrap();
        v
    }

    fn test_key() -> VaultKey {
        VaultKey::generate().unwrap()
    }

    fn period() -> (NaiveDate, NaiveDate) {
        (NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(), NaiveDate::from_ymd_opt(2026, 11, 30).unwrap())
    }

    #[test]
    fn reads_are_anonymized() {
        let dir = tempfile::tempdir().unwrap();
        let v = setup(dir.path());
        let mut r = Redactor::new();
        r.add_term("Marie Exemple", Kind::Person);
        let mut a = Agent { vault: &v, redactor: &mut r, actor: "test".into(), allow_writes: false };
        let (from, to) = period();
        let out = a.call(Tool::ListTransactions { from, to, uncategorized_only: false }).unwrap().to_string();
        assert!(!out.contains("Marie"));
        assert!(!out.contains("5678901"));
        assert!(out.contains("[PERSONNE_1]"));
        assert_eq!(v.egress_count().unwrap(), 1, "tout envoi est journalisé");
    }

    #[test]
    fn writes_need_permission_are_logged_and_undoable() {
        let dir = tempfile::tempdir().unwrap();
        let v = setup(dir.path());
        let mut r = Redactor::new();
        let (from, to) = period();
        let mut ro = Agent { vault: &v, redactor: &mut r, actor: "test".into(), allow_writes: false };
        assert!(ro.call(Tool::CreateRule { merchant: "BOUTIQUE ZED".into(), category: "Loisirs".into() }).is_err());

        let mut a = Agent { vault: &v, redactor: &mut r, actor: "test".into(), allow_writes: true };
        let res = a.call(Tool::CreateRule { merchant: "BOUTIQUE ZED".into(), category: "Loisirs".into() }).unwrap();
        assert_eq!(res["applied_to"], 2);
        assert!(a.call(Tool::SetCategory { id: "x".into(), category: "Inventée".into() }).is_err());
        assert!(a.call(Tool::CreateRule { merchant: "[PERSONNE_1]".into(), category: "Loisirs".into() }).is_err());

        let totals = a.call(Tool::SpendingByCategory { from, to }).unwrap();
        assert_eq!(totals["Loisirs"], 5500);

        assert!(a.undo_last().unwrap());
        let totals = a.call(Tool::SpendingByCategory { from, to }).unwrap();
        assert!(totals.get("Loisirs").is_none());
        assert!(v.rules().unwrap().is_empty());
    }

    #[test]
    fn schemas_list_all_tools() {
        assert_eq!(tool_schemas().as_array().unwrap().len(), 6);
    }
}
