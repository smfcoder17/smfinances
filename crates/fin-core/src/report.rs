//! Chiffres du tableau de bord, calculés localement à partir des transactions.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use serde::Serialize;

use crate::model::{Account, Cents, Transaction};
use crate::recurring::{self, Recurring};

/// Catégories exclues des revenus et dépenses : de l'argent qui change de poche.
const NEUTRAL: &[&str] = &["Transferts"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Month {
    /// « 2026-11 »
    pub month: String,
    pub income: Cents,
    pub spending: Cents,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CategoryRow {
    pub name: String,
    /// Dépenses du dernier mois.
    pub amount: Cents,
    /// Dépenses des 6 derniers mois, du plus ancien au plus récent.
    pub history: Vec<Cents>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Dashboard {
    pub accounts: Vec<Account>,
    pub months: Vec<Month>,
    pub categories: Vec<CategoryRow>,
    pub recurring: Vec<Recurring>,
    pub uncategorized: usize,
    pub transactions: usize,
    pub last_date: Option<NaiveDate>,
}

fn key(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn shift(m: &str, back: i32) -> String {
    let y: i32 = m[..4].parse().unwrap_or(2000);
    let mo: i32 = m[5..].parse().unwrap_or(1);
    let total = y * 12 + (mo - 1) - back;
    format!("{:04}-{:02}", total / 12, total % 12 + 1)
}

pub fn dashboard(accounts: Vec<Account>, txns: &[Transaction]) -> Dashboard {
    let last_date = txns.iter().map(|t| t.date).max();
    let last = last_date.map(key).unwrap_or_else(|| "2000-01".into());
    let window: Vec<String> = (0..12).rev().map(|i| shift(&last, i)).collect();
    let mut months: BTreeMap<String, (Cents, Cents)> = window.iter().map(|m| (m.clone(), (0, 0))).collect();
    let mut cats: BTreeMap<String, BTreeMap<String, Cents>> = BTreeMap::new();
    for t in txns {
        let cat = t.category.clone().unwrap_or_else(|| "Non classé".into());
        if NEUTRAL.contains(&cat.as_str()) {
            continue;
        }
        let m = key(t.date);
        if let Some(e) = months.get_mut(&m) {
            if t.amount > 0 { e.0 += t.amount } else { e.1 += -t.amount }
        }
        if t.amount < 0 {
            *cats.entry(cat).or_default().entry(m).or_default() += -t.amount;
        }
    }
    let six: Vec<String> = window[6..].to_vec();
    let mut categories: Vec<CategoryRow> = cats
        .into_iter()
        .map(|(name, by)| CategoryRow {
            amount: by.get(&last).copied().unwrap_or(0),
            history: six.iter().map(|m| by.get(m).copied().unwrap_or(0)).collect(),
            name,
        })
        .filter(|c| c.history.iter().any(|v| *v > 0))
        .collect();
    categories.sort_by_key(|c| std::cmp::Reverse(c.amount));
    Dashboard {
        accounts,
        months: months.into_iter().map(|(month, (income, spending))| Month { month, income, spending }).collect(),
        categories,
        recurring: recurring::detect(txns),
        uncategorized: txns.iter().filter(|t| t.category.is_none()).count(),
        transactions: txns.len(),
        last_date,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(m: u32, d: u32, amount: Cents, cat: &str) -> Transaction {
        Transaction {
            id: format!("{m}-{d}-{amount}"),
            account_id: "a".into(),
            date: NaiveDate::from_ymd_opt(2026, m, d).unwrap(),
            amount,
            description: "x".into(),
            category: Some(cat.into()),
        }
    }

    #[test]
    fn months_and_categories() {
        let txns = vec![
            t(10, 1, 260000, "Revenus"),
            t(10, 2, -8000, "Épicerie"),
            t(11, 1, 260000, "Revenus"),
            t(11, 3, -9000, "Épicerie"),
            t(11, 4, -50000, "Transferts"),
        ];
        let d = dashboard(vec![], &txns);
        assert_eq!(d.months.len(), 12);
        let nov = d.months.last().unwrap();
        assert_eq!((nov.month.as_str(), nov.income, nov.spending), ("2026-11", 260000, 9000));
        assert_eq!(d.categories[0].name, "Épicerie");
        assert_eq!(d.categories[0].amount, 9000);
        assert_eq!(d.categories[0].history[4..], [8000, 9000]);
        assert!(d.categories.iter().all(|c| c.name != "Transferts"));
    }

    #[test]
    fn shift_months() {
        assert_eq!(shift("2026-01", 1), "2025-12");
        assert_eq!(shift("2026-03", 14), "2025-01");
    }
}
