# Sécurité et confidentialité

Règles appliquées par le code, pas laissées au bon vouloir de l'IA.

| Règle | Où c'est appliqué |
| --- | --- |
| Base chiffrée (SQLCipher, clé aléatoire de 256 bits dans le trousseau du système) | `crates/fin-core/src/vault.rs` |
| Mauvaise clé refusée, fichier illisible en clair (tests) | `vault::tests` |
| Caviardage par règles : cartes (Luhn), NAS (Luhn), comptes, courriels, téléphones, codes postaux, IBAN, termes personnels | `crates/fin-core/src/redact.rs` |
| Libellé brut gardé au coffre ; seule la version caviardée est exposée au cerveau | `ingest::split`, `agent.rs` |
| Tout envoi vers un cerveau est journalisé | `Vault::log_egress` |
| Le cerveau ne peut modifier que le classement, avec journal et annulation ; mode lecture seule possible | `agent.rs` |
| Une étiquette caviardée ne peut pas devenir une règle | `agent::Tool::CreateRule` |
| Recettes bancaires : HTTPS, domaines de la banque, aucune saisie de texte, aucun clic sur « virement / payer / envoyer / supprimer » | `crates/fin-core/src/recipe.rs` |
| Texte réel de chaque bouton revérifié avant le clic ; arrêt si la page quitte le site de la banque | `crates/fin-browser/src/lib.rs` |
| Navigateur séparé, profil temporaire effacé à la fin | `fin-browser::Session` |
| Fenêtre de l'app : CSP stricte, aucune page distante n'a accès aux commandes | `src-tauri/tauri.conf.json`, `src-tauri/capabilities/` |
| Aucun mot de passe bancaire lu ni stocké | conception : l'utilisateur tape lui-même ses identifiants |

Limites connues : aucune détection automatique n'est parfaite. L'aperçu « Envoyé à l'IA » et la liste personnelle de termes servent de filet. Ollama Cloud et Claude reçoivent le texte caviardé : le mode local strict les désactive.

Signaler une faille : ouvre un [avis de sécurité privé](https://github.com/smfcoder17/smfinances/security/advisories/new). Réponse visée sous 7 jours. Ne publie pas de détails avant le correctif.

Aucune donnée réelle dans le dépôt : la CI rejette relevés, courriels et numéros de carte (`scripts/privacy-check.mjs`) ainsi que les secrets (gitleaks).
