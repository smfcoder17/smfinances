//! Lecture des relevés PDF, sur ton PC, sans IA.
//!
//! 1. [`extract`] : PDFium (le moteur PDF de Chromium) donne chaque caractère avec sa position.
//! 2. [`layout`] : on reconstruit les mots et les lignes, avec leurs coordonnées.
//! 3. [`statement`] : on repère l'en-tête du tableau (Retraits / Dépôts / Solde…), on range
//!    chaque montant dans sa colonne, puis on **contrôle** que solde d'ouverture + mouvements
//!    = solde de clôture. Un relevé qui ne tombe pas juste est signalé, jamais importé en silence.
//! 4. [`shape`] : un « gabarit » du relevé où chiffres et lettres sont masqués, pour ajuster
//!    le lecteur à une nouvelle banque sans jamais partager de vraies données.

pub mod extract;
pub mod layout;
pub mod shape;
pub mod statement;

pub use extract::{extract_lines, PdfEngine};
pub use statement::{parse_statement, Statement, StatementKind};
