//! Recettes de téléchargement des relevés bancaires.
//!
//! L'utilisateur se connecte lui-même dans le navigateur intégré. Ensuite, une
//! recette (un petit fichier JSON par banque) décrit le chemin jusqu'aux relevés :
//! aller à une page, cliquer, choisir la période, télécharger.
//!
//! Garde-fou : une recette est **refusée** avant exécution si elle peut faire autre
//! chose que lire. Pas de saisie de texte libre, pas de clic sur un élément qui
//! parle de virement, paiement, envoi ou suppression, pas de page hors des domaines
//! déclarés de la banque, HTTPS seulement.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Recipe {
    pub id: String,
    pub institution: String,
    /// Page de connexion où l'utilisateur s'identifie lui-même.
    pub start_url: String,
    /// Seuls domaines où la recette peut naviguer (sous-domaines compris).
    pub allowed_hosts: Vec<String>,
    /// Comment savoir que l'utilisateur a fini de se connecter.
    pub logged_in: LoggedIn,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LoggedIn {
    UrlContains(String),
    Selector(String),
}

/// Cible d'un clic : un sélecteur CSS et/ou le texte visible.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Target {
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Step {
    Goto { url: String },
    Click { target: Target },
    WaitFor { selector: String },
    /// Choisit la période dans une liste déroulante ; la valeur est calculée par
    /// l'app (ex. `%Y-%m`), jamais du texte libre.
    SelectPeriod { selector: String, format: String },
    /// Répète les étapes pour chaque compte trouvé par le sélecteur.
    ForEachAccount { selector: String, steps: Vec<Step> },
    Download { target: Target, expect: FileKind },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Pdf,
    Csv,
    Ofx,
    Qfx,
}

#[derive(Debug, Error, PartialEq)]
pub enum RecipeError {
    #[error("JSON invalide : {0}")]
    Json(String),
    #[error("adresse refusée (HTTPS et domaines de la banque seulement) : {0}")]
    Url(String),
    #[error("clic refusé, l'élément ressemble à une action d'écriture : {0}")]
    WriteAction(String),
    #[error("cible vide : il faut un sélecteur ou un texte")]
    EmptyTarget,
    #[error("recette trop longue ({0} étapes, maximum {MAX_STEPS})")]
    TooLong(usize),
    #[error("format de période inconnu : {0}")]
    Period(String),
}

pub const MAX_STEPS: usize = 200;

/// Mots qui signalent une action d'écriture : jamais cliqués par une recette.
const FORBIDDEN: &[&str] = &[
    "virement", "transfert", "transfer", "payer", "paiement", "payment", "pay ", "interac",
    "envoyer", "send", "supprimer", "delete", "remove", "fermer", "close account", "modifier",
    "confirmer", "confirm", "autoriser", "authorize", "approve", "ajouter un bénéficiaire",
    "add payee", "retrait", "withdraw",
];

const PERIOD_FORMATS: &[&str] = &["%Y-%m", "%m/%Y", "%Y%m", "%B %Y", "%Y"];

impl Recipe {
    pub fn parse(json: &str) -> Result<Self, RecipeError> {
        let r: Recipe = serde_json::from_str(json).map_err(|e| RecipeError::Json(e.to_string()))?;
        r.validate()?;
        Ok(r)
    }

    pub fn validate(&self) -> Result<(), RecipeError> {
        self.check_url(&self.start_url)?;
        let n = count(&self.steps);
        if n > MAX_STEPS {
            return Err(RecipeError::TooLong(n));
        }
        self.check_steps(&self.steps)
    }

    /// Vrai si l'adresse est en HTTPS sur un domaine autorisé de la banque.
    pub fn is_allowed_url(&self, raw: &str) -> bool {
        self.check_url(raw).is_ok()
    }

    fn check_url(&self, raw: &str) -> Result<(), RecipeError> {
        let u = Url::parse(raw).map_err(|_| RecipeError::Url(raw.into()))?;
        let host = u.host_str().unwrap_or_default().to_ascii_lowercase();
        let ok = u.scheme() == "https"
            && self.allowed_hosts.iter().any(|h| {
                let h = h.to_ascii_lowercase();
                host == h || host.ends_with(&format!(".{h}"))
            });
        if ok { Ok(()) } else { Err(RecipeError::Url(raw.into())) }
    }

    fn check_steps(&self, steps: &[Step]) -> Result<(), RecipeError> {
        for s in steps {
            match s {
                Step::Goto { url } => self.check_url(url)?,
                Step::Click { target } | Step::Download { target, .. } => check_target(target)?,
                Step::WaitFor { .. } => {}
                Step::SelectPeriod { format, .. } => {
                    if !PERIOD_FORMATS.contains(&format.as_str()) {
                        return Err(RecipeError::Period(format.clone()));
                    }
                }
                Step::ForEachAccount { steps, .. } => self.check_steps(steps)?,
            }
        }
        Ok(())
    }
}

fn count(steps: &[Step]) -> usize {
    steps
        .iter()
        .map(|s| match s {
            Step::ForEachAccount { steps, .. } => 1 + count(steps),
            _ => 1,
        })
        .sum()
}

fn check_target(t: &Target) -> Result<(), RecipeError> {
    if t.selector.as_deref().unwrap_or("").trim().is_empty() && t.text.as_deref().unwrap_or("").trim().is_empty() {
        return Err(RecipeError::EmptyTarget);
    }
    for part in [&t.selector, &t.text].into_iter().flatten() {
        let low = format!("{} ", part.to_lowercase());
        if let Some(w) = FORBIDDEN.iter().find(|w| low.contains(*w)) {
            return Err(RecipeError::WriteAction(format!("{part} (mot « {} »)", w.trim())));
        }
    }
    Ok(())
}

/// Vérifie aussi, à l'exécution, le texte réel de l'élément trouvé sur la page :
/// un sélecteur anodin peut pointer vers un bouton « Payer » si le site change.
pub fn element_text_is_safe(visible_text: &str) -> bool {
    check_target(&Target { selector: None, text: Some(visible_text.into()) }).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r##"{
      "id": "banque-exemple",
      "institution": "Banque Exemple",
      "start_url": "https://www.banque-exemple.ca/connexion",
      "allowed_hosts": ["banque-exemple.ca"],
      "logged_in": { "url_contains": "/tableau-de-bord" },
      "steps": [
        { "action": "goto", "url": "https://secure.banque-exemple.ca/releves" },
        { "action": "for_each_account", "selector": "#comptes li", "steps": [
          { "action": "select_period", "selector": "#periode", "format": "%Y-%m" },
          { "action": "download", "target": { "text": "Télécharger le relevé" }, "expect": "pdf" }
        ]}
      ]
    }"##;

    #[test]
    fn valid_recipe_parses() {
        let r = Recipe::parse(SAMPLE).unwrap();
        assert_eq!(r.steps.len(), 2);
        assert!(r.is_allowed_url("https://secure.banque-exemple.ca/x"));
        assert!(!r.is_allowed_url("http://secure.banque-exemple.ca/x"));
        assert!(!r.is_allowed_url("https://banque-exemple.ca.evil.com/x"));
    }

    #[test]
    fn write_actions_are_refused() {
        let bad = SAMPLE.replace("Télécharger le relevé", "Faire un virement Interac");
        assert!(matches!(Recipe::parse(&bad), Err(RecipeError::WriteAction(_))));
        let bad = SAMPLE.replace("Télécharger le relevé", "Pay bill");
        assert!(matches!(Recipe::parse(&bad), Err(RecipeError::WriteAction(_))));
    }

    #[test]
    fn foreign_hosts_are_refused() {
        let bad = SAMPLE.replace("https://secure.banque-exemple.ca/releves", "https://exemple.com/releves");
        assert!(matches!(Recipe::parse(&bad), Err(RecipeError::Url(_))));
    }

    #[test]
    fn unknown_actions_like_typing_are_refused() {
        let bad = SAMPLE.replace(r#""action": "goto", "url""#, r#""action": "type", "url""#);
        assert!(matches!(Recipe::parse(&bad), Err(RecipeError::Json(_))));
    }

    #[test]
    fn runtime_text_check() {
        assert!(element_text_is_safe("Relevés électroniques"));
        assert!(!element_text_is_safe("Payer une facture"));
    }
}
