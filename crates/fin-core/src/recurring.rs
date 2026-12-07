//! Détection des abonnements et paiements récurrents, sans IA.
//!
//! Règle : même marchand (description normalisée), montants proches (±10 %),
//! intervalle régulier (hebdomadaire, mensuel, annuel). Au moins 3 occurrences,
//! ou 2 pour un paiement annuel.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{Cents, Transaction};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cadence {
    Weekly,
    Monthly,
    Yearly,
}

impl Cadence {
    fn from_days(d: i64) -> Option<Self> {
        match d {
            6..=8 => Some(Self::Weekly),
            27..=33 => Some(Self::Monthly),
            358..=372 => Some(Self::Yearly),
            _ => None,
        }
    }

    /// Coût ramené au mois.
    pub fn monthly(self, amount: Cents) -> Cents {
        match self {
            Self::Weekly => amount * 52 / 12,
            Self::Monthly => amount,
            Self::Yearly => amount / 12,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Recurring {
    pub merchant: String,
    pub cadence: Cadence,
    /// Dernier montant payé, positif.
    pub amount: Cents,
    pub monthly_cost: Cents,
    pub occurrences: usize,
    pub last_date: chrono::NaiveDate,
}

/// « NETFLIX.COM 866-579-7172 CA » → « netflix com »
pub fn merchant_key(desc: &str) -> String {
    let cleaned: String = desc
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphabetic() { c } else { ' ' })
        .collect();
    cleaned
        .split_whitespace()
        .filter(|w| w.len() > 1 && !matches!(*w, "ca" | "qc" | "on" | "us" | "www" | "inc"))
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn detect(txns: &[Transaction]) -> Vec<Recurring> {
    let mut groups: BTreeMap<String, Vec<&Transaction>> = BTreeMap::new();
    for t in txns.iter().filter(|t| t.amount < 0) {
        let k = merchant_key(&t.description);
        if !k.is_empty() {
            groups.entry(k).or_default().push(t);
        }
    }
    let mut out = Vec::new();
    for (merchant, mut ts) in groups {
        ts.sort_by_key(|t| t.date);
        if ts.len() < 2 {
            continue;
        }
        let gaps: Vec<i64> = ts.windows(2).map(|w| (w[1].date - w[0].date).num_days()).collect();
        let cadences: Vec<_> = gaps.iter().map(|&g| Cadence::from_days(g)).collect();
        let Some(Some(cadence)) = cadences.first().copied() else { continue };
        if cadences.iter().any(|c| *c != Some(cadence)) {
            continue;
        }
        let min_count = if cadence == Cadence::Yearly { 2 } else { 3 };
        if ts.len() < min_count {
            continue;
        }
        let last = ts.last().unwrap();
        let ref_amt = -last.amount;
        let similar = ts.iter().all(|t| (-t.amount - ref_amt).abs() * 10 <= ref_amt);
        if !similar {
            continue;
        }
        out.push(Recurring {
            merchant,
            cadence,
            amount: ref_amt,
            monthly_cost: cadence.monthly(ref_amt),
            occurrences: ts.len(),
            last_date: last.date,
        });
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.monthly_cost));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn t(day: (i32, u32, u32), amount: Cents, desc: &str) -> Transaction {
        Transaction {
            id: format!("{desc}{day:?}"),
            account_id: "a".into(),
            date: NaiveDate::from_ymd_opt(day.0, day.1, day.2).unwrap(),
            amount,
            description: desc.into(),
            category: None,
        }
    }

    #[test]
    fn finds_monthly_and_yearly_ignores_noise() {
        let txns = vec![
            t((2026, 9, 3), -1599, "NETFLIX.COM 866-579-7172 CA"),
            t((2026, 10, 3), -1599, "NETFLIX.COM 866-579-7172 CA"),
            t((2026, 11, 3), -1699, "NETFLIX.COM 866-579-7172 CA"),
            t((2025, 11, 20), -13900, "AMAZON PRIME"),
            t((2026, 11, 21), -13900, "AMAZON PRIME"),
            t((2026, 10, 5), -4512, "IGA MONTREAL"),
            t((2026, 10, 19), -8730, "IGA MONTREAL"),
            t((2026, 11, 2), -2311, "IGA MONTREAL"),
            t((2026, 11, 1), 250000, "PAIE EMPLOYEUR"),
        ];
        let r = detect(&txns);
        let names: Vec<_> = r.iter().map(|x| x.merchant.as_str()).collect();
        assert_eq!(names, vec!["netflix com", "amazon prime"]);
        assert_eq!(r[0].cadence, Cadence::Monthly);
        assert_eq!(r[0].monthly_cost, 1699);
        assert_eq!(r[1].cadence, Cadence::Yearly);
        assert_eq!(r[1].monthly_cost, 13900 / 12);
    }
}
