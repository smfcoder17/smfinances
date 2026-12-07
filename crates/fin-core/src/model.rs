use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Montants en cents pour éviter les erreurs d'arrondi des nombres à virgule.
pub type Cents = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Chequing,
    Savings,
    CreditCard,
    Mortgage,
    Loan,
    Investment,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chequing => "chequing",
            Self::Savings => "savings",
            Self::CreditCard => "credit_card",
            Self::Mortgage => "mortgage",
            Self::Loan => "loan",
            Self::Investment => "investment",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "chequing" => Self::Chequing,
            "savings" => Self::Savings,
            "credit_card" => Self::CreditCard,
            "mortgage" => Self::Mortgage,
            "loan" => Self::Loan,
            "investment" => Self::Investment,
            _ => return None,
        })
    }

    /// Une dette réduit la valeur nette.
    pub fn is_liability(self) -> bool {
        matches!(self, Self::CreditCard | Self::Mortgage | Self::Loan)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub institution: String,
    pub kind: AccountKind,
    pub currency: String,
    /// Solde positif ; le sens (actif ou dette) vient de `kind`.
    pub balance: Cents,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub account_id: String,
    pub date: NaiveDate,
    /// Négatif = sortie d'argent, positif = entrée.
    pub amount: Cents,
    pub description: String,
    pub category: Option<String>,
}

/// Valeur nette = actifs − dettes.
pub fn net_worth(accounts: &[Account]) -> Cents {
    accounts
        .iter()
        .map(|a| if a.kind.is_liability() { -a.balance } else { a.balance })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(kind: AccountKind, balance: Cents) -> Account {
        Account {
            id: "x".into(),
            name: "x".into(),
            institution: "x".into(),
            kind,
            currency: "CAD".into(),
            balance,
        }
    }

    #[test]
    fn net_worth_subtracts_liabilities() {
        let accounts = [
            acc(AccountKind::Chequing, 300_000),
            acc(AccountKind::CreditCard, 50_000),
            acc(AccountKind::Mortgage, 100_000),
        ];
        assert_eq!(net_worth(&accounts), 150_000);
    }

    #[test]
    fn kind_round_trips() {
        for k in [
            AccountKind::Chequing,
            AccountKind::Savings,
            AccountKind::CreditCard,
            AccountKind::Mortgage,
            AccountKind::Loan,
            AccountKind::Investment,
        ] {
            assert_eq!(AccountKind::parse(k.as_str()), Some(k));
        }
    }
}
