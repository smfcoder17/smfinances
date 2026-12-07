//! Cœur de l'application : tout ce qui touche aux données reste ici, en local.
//!
//! - [`ingest`] : lecture des relevés déposés (CSV, OFX) et séparation confidentiel / anonymisé.
//! - [`categorize`] : catégorisation par règles, l’IA seulement pour le reste.
//! - [`agent`] : outils du cerveau, lecture anonymisée et mises à jour annulables.
//! - [`coach`] : consignes du cerveau (bonnes pratiques + profil de la personne).
//! - [`vault`] : base SQLite chiffrée (SQLCipher), clé dans le trousseau du système.
//! - [`redact`] : caviardage et pseudonymes, par règles fixes, sans IA.
//! - [`recurring`] : détection des abonnements et paiements récurrents, sans IA.
//! - [`recipe`] : recettes de téléchargement des relevés, vérifiées en lecture seule.
//! - [`model`] : modèle de données commun, inspiré d'OFX et de FDX.

pub mod agent;
pub mod categorize;
pub mod coach;
pub mod ingest;
pub mod model;
pub mod recipe;
pub mod recurring;
pub mod redact;
pub mod report;
pub mod vault;
