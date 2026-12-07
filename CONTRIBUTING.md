# Contribuer à SMFinances

Merci ! Ce guide tient en une page. Le but : qu'une personne qui découvre le projet puisse contribuer en une soirée.

## La règle d'or : aucune donnée réelle

Le dépôt est public. **Ne mets jamais** de vrai relevé, de capture d'écran de ton compte, de numéro de carte, de nom, d'adresse ou de courriel, ni dans le code, ni dans un ticket, ni dans une PR.

- Les exemples de tests sont **inventés** et vivent dans `tests/fixtures/` ou `examples/`.
- Pour un format de relevé non reconnu, partage le **gabarit** que l'app produit : la mise en page avec chaque lettre et chiffre masqués.
- La CI bloque une PR qui contient un relevé, une adresse courriel ou un numéro qui ressemble à une carte (`npm run check:privacy`). Un exemple inventé volontairement s'ajoute à `.privacy-allow`.

## Le cycle de travail

1. **Un ticket d'abord.** Tout commence par un ticket ([bogue](../../issues/new?template=bogue.yml), [idée](../../issues/new?template=idee.yml) ou [format de relevé](../../issues/new?template=format-releve.yml)). Les tickets `bon premier ticket` sont prévus pour débuter.
2. **Une branche par ticket**, depuis `main` : `fix/12-solde-carte`, `feat/30-import-ofx`.
3. **Des commits courts** au présent : « Corrige le solde des cartes RBC (#12) ».
4. **Une PR en brouillon** tôt, qui référence le ticket (`Ferme #12`). Remplis le gabarit de PR.
5. **La CI doit être verte** (voir plus bas), puis une revue par une autre personne.
6. **Fusion par « squash »** dans `main`. `main` est toujours installable.

## Valider en local

```bash
npm install
npm run check        # confidentialité + interface (types, build) + tests Rust
```

Ce que la CI vérifie à chaque PR, sur Windows, macOS et Linux :

| Vérification | Commande |
| --- | --- |
| Aucune donnée personnelle, aucun secret | `npm run check:privacy`, gitleaks |
| Tests du cœur, du lecteur PDF, du navigateur | `npm run test:core` |
| Lint Rust strict | `cargo clippy --workspace --all-targets -- -D warnings` |
| Types et build de l'interface | `npm run build` |
| L'app de bureau compile et l'import passe | `cargo test -p smfinances` |

Une correction de bogue vient avec un test qui échouait avant. Un nouveau format de relevé vient avec un relevé synthétique dans `crates/fin-pdf/tests/fixtures/`.

## Où mettre quoi

| Dossier | Contenu |
| --- | --- |
| `crates/fin-core` | coffre chiffré, caviardage, import CSV/OFX, catégories, récurrents, consignes de l'agent |
| `crates/fin-pdf` | lecture des relevés PDF, sans IA |
| `crates/fin-browser` | navigateur intégré et recettes de téléchargement |
| `recipes/` | recettes par banque (JSON, lecture seule) |
| `src-tauri` | app de bureau : commandes, import de dossiers |
| `src` | interface React |

## Sécurité

Une faille ? Pas de ticket public : utilise un [avis de sécurité privé](../../security/advisories/new). Voir [SECURITY.md](SECURITY.md).

## Versions

Le rythme et la façon de publier sont dans [docs/RELEASING.md](docs/RELEASING.md).

En contribuant, tu acceptes que ton code soit publié sous licence [Apache-2.0](LICENSE) et tu respectes le [code de conduite](CODE_OF_CONDUCT.md).
