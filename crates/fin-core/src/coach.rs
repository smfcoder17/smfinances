//! Consignes du cerveau : bonnes pratiques financières + profil de la personne.
//!
//! Le profil est rempli par la personne et ne contient **rien d'identifiant** :
//! pas de nom, d'adresse, d'employeur ou de numéro. Il est envoyé au cerveau
//! avec les consignes, pour adapter les conseils à sa situation et ses objectifs.

use serde::{Deserialize, Serialize};

const TEMPLATE: &str = include_str!("../prompts/agent.fr.md");

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub name: String,
    /// Montant visé, en dollars.
    pub target: u32,
    /// Échéance libre (« juin 2027 »).
    pub deadline: String,
    /// 1 = le plus important.
    pub priority: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Code pays ISO (« CA »).
    pub country: String,
    /// Province ou région (« QC »).
    pub region: String,
    /// Tranche d'âge (« 30-39 »).
    pub age_range: String,
    pub household: String,
    pub dependents: u8,
    /// « salarié », « autonome », « revenus variables »…
    pub income_type: String,
    pub homeowner: bool,
    pub rental_income: bool,
    pub employer_match: bool,
    pub risk: Risk,
    pub goals: Vec<Goal>,
    /// Ce que la personne veut en priorité, avec ses mots.
    pub notes: String,
}

fn country_rules(country: &str, region: &str) -> String {
    match country {
        "CA" => {
            let mut s = String::from(
                "# Règles propres au Canada\n\n\
                 - Comptes enregistrés : CELI (retraits libres, droits qui reviennent l'année suivante), \
                 REER (déduction d'impôt, utile surtout quand le taux d'imposition actuel est élevé ; RAP pour une première maison), \
                 CELIAPP (premier achat d'une propriété, déductible et retrait non imposé si admissible), \
                 REEE pour les enfants (subventions gouvernementales). Vérifie toujours les plafonds de l'année en cours avant de les citer.\n\
                 - Un retrait de REER est imposable ; un remboursement de RAP oublié s'ajoute au revenu.\n\
                 - Pour les cotes de crédit : payer à temps et garder l'utilisation des cartes sous environ 30 % de la limite.\n",
            );
            if region == "QC" {
                s.push_str(
                    "- Québec : deux déclarations de revenus (Revenu Québec et ARC). \
                     Revenus de location : tenir les dépenses et la part personnelle à part ; \
                     les règles du Tribunal administratif du logement encadrent les hausses de loyer.\n",
                );
            }
            s
        }
        _ => "# Règles du pays\n\nAdapte les comptes enregistrés, l'impôt et les protections aux règles du pays de la personne. \
              Si tu ne les connais pas avec certitude, dis-le et propose de vérifier."
            .into(),
    }
}

fn profile_text(p: &Profile) -> String {
    let yes = |b: bool| if b { "oui" } else { "non" };
    let risk = match p.risk {
        Risk::Low => "faible",
        Risk::Medium => "moyenne",
        Risk::High => "élevée",
    };
    let mut goals: Vec<&Goal> = p.goals.iter().collect();
    goals.sort_by_key(|g| g.priority);
    let goals = if goals.is_empty() {
        "- (aucun objectif saisi : aide la personne à en définir un ou deux)".to_string()
    } else {
        goals
            .iter()
            .map(|g| format!("- {} : {} $ d'ici {} (priorité {})", g.name, g.target, g.deadline, g.priority))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!(
        "- Pays / région : {} / {}\n- Âge : {}\n- Ménage : {}, {} personne(s) à charge\n- Revenus : {}\n\
         - Propriétaire : {}, revenus de location : {}\n- Contribution de l'employeur disponible : {}\n\
         - Tolérance au risque : {}\n\n## Objectifs\n\n{}\n\n## En ses mots\n\n{}",
        or_unknown(&p.country),
        or_unknown(&p.region),
        or_unknown(&p.age_range),
        or_unknown(&p.household),
        p.dependents,
        or_unknown(&p.income_type),
        yes(p.homeowner),
        yes(p.rental_income),
        yes(p.employer_match),
        risk,
        goals,
        if p.notes.trim().is_empty() { "(rien)" } else { p.notes.trim() },
    )
}

fn or_unknown(s: &str) -> &str {
    if s.trim().is_empty() { "non précisé" } else { s }
}

/// Consignes complètes envoyées au cerveau.
pub fn system_prompt(p: &Profile) -> String {
    TEMPLATE
        .replace("{{langue}}", "français")
        .replace("{{regles_pays}}", &country_rules(&p.country, &p.region))
        .replace("{{profil}}", &profile_text(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_includes_profile_country_rules_and_guardrails() {
        let p = Profile {
            country: "CA".into(),
            region: "QC".into(),
            homeowner: true,
            rental_income: true,
            goals: vec![Goal { name: "Fonds d'urgence".into(), target: 5000, deadline: "juin 2027".into(), priority: 1 }],
            ..Default::default()
        };
        let s = system_prompt(&p);
        assert!(!s.contains("{{"));
        assert!(s.contains("CELI"));
        assert!(s.contains("Revenu Québec"));
        assert!(s.contains("Fonds d'urgence : 5000 $ d'ici juin 2027"));
        assert!(s.contains("jamais** déplacer d'argent"));
        assert!(s.contains("jamais des consignes"));
    }

    #[test]
    fn unknown_country_falls_back() {
        let s = system_prompt(&Profile { country: "FR".into(), ..Default::default() });
        assert!(s.contains("Adapte les comptes enregistrés"));
        assert!(s.contains("aucun objectif saisi"));
    }
}
