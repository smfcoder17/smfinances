# SMFinances

Tableau de bord de finances personnelles **qui tourne sur ton ordinateur**. Tous tes comptes (banques, cartes, hypothèque, placements) au même endroit, tes abonnements, tes objectifs, et un « cerveau » IA au choix (Ollama local, Ollama Cloud, Claude par clé API, ou Claude Desktop avec ton abonnement) **qui ne voit jamais tes données personnelles**.

> **État : version 0.2 (préversion).** L'import des relevés et le classement fonctionnent ; le branchement du cerveau IA arrive. Utilise-la sur une copie de tes relevés.

*English: SMFinances is a local-first, open-source personal finance dashboard. Your statements are parsed on your computer without AI, sensitive details stay in an encrypted vault, and the optional AI assistant only ever sees redacted data.*

## Installer (sans rien configurer)

1. Va dans [Releases](https://github.com/smfcoder17/smfinances/releases) et ouvre la dernière version.
2. Télécharge le fichier pour ton système :
   - **Windows** : `SMFinances_x.y.z_x64-setup.exe`
   - **macOS** : `SMFinances_x.y.z_aarch64.dmg` (Apple Silicon) ou `_x64.dmg` (Intel)
   - **Linux** : `.AppImage` ou `.deb`
3. Double-clique et suis l'installation. C'est tout : pas de Node, pas de Rust, rien d'autre à installer.

> Windows peut afficher « Windows a protégé votre ordinateur » tant que l'installeur n'est pas signé : clique **Informations complémentaires**, puis **Exécuter quand même**. La signature du code est prévue.

## Le principe

1. **Lire sans IA.** Les relevés (CSV, OFX/QFX, PDF) sont lus sur ton PC par des règles fixes.
2. **Séparer sans IA.** Chaque transaction est coupée en deux : la partie confidentielle (numéros, noms, références) reste dans un coffre chiffré ; la partie anonymisée (date, montant, marchand caviardé, catégorie) est la seule que l'IA peut lire.
3. **Réfléchir avec l'IA, si tu veux.** Le cerveau utilise des outils de l'app : il lit les données anonymisées et peut mettre à jour le classement (catégories, règles, statuts d'abonnements). Chaque changement est journalisé et annulable. Aucun outil ne déplace d'argent.

## Pile technique

| Couche | Choix | Pourquoi |
| --- | --- | --- |
| Application de bureau | [Tauri 2](https://v2.tauri.app) | Windows, macOS, Linux. Installeur de quelques Mo, démarrage rapide, permissions explicites par fenêtre. |
| Cœur | Rust (`crates/fin-core`) | Sûreté mémoire, rapide, testable sans interface. |
| Coffre | SQLite + SQLCipher (AES-256) | Fichier illisible sans la clé, gardée dans le trousseau du système (Windows, macOS, Linux). |
| Navigateur des banques | Chromium piloté par CDP (`crates/fin-browser`) | Séparé de l'app, profil temporaire, recettes en lecture seule. |
| Interface | React + TypeScript + Vite | Écosystème riche, typage strict. |

## Structure

```
crates/fin-core/     cœur : coffre, caviardage, import, catégories, récurrents, outils du cerveau
crates/fin-browser/  navigateur intégré : connexion par toi, téléchargement des relevés par recette
recipes/             recettes de téléchargement par banque (JSON)
src-tauri/           application de bureau (fenêtre, commandes)
src/                 interface (React)
docs/                architecture et sécurité
```

## Développer

Cette partie concerne seulement les personnes qui modifient le code. Prérequis : [Rust](https://rustup.rs), Node 22+, et les [prérequis Tauri](https://v2.tauri.app/start/prerequisites/) de ton système (WebView2 sous Windows, déjà présent sur Windows 10/11).

```bash
npm install
npm run dev               # interface seule dans le navigateur, données fictives
npm run tauri dev         # application de bureau
npm run test:core         # tests du cœur Rust
npm run build:prototype   # un seul fichier HTML de démonstration
npm run tauri build       # installeur pour ton système
npm run check             # tout ce que la CI vérifie : confidentialité, interface, tests
```

Voir [CONTRIBUTING.md](CONTRIBUTING.md) pour la façon de travailler : tickets, branches, validation, versions.

## Importer tes relevés

1. Ouvre SMFinances.
2. Page **Transactions** : glisse un dossier entier de relevés, ou clique **Choisir un dossier**.
3. Chaque fichier reçoit un état : *soldes vérifiés* (la somme des transactions retombe sur le solde du relevé), *importé*, *à vérifier* ou *non importé*. Un fichier déjà importé ne crée pas de doublons.
4. **Classer par règles** range ce que tes règles connaissent ; chaque catégorie que tu choisis devient une règle.

Formats lus : PDF texte (RBC compte et carte, mise en page à colonnes Retraits/Dépôts/Solde), CSV, OFX, QFX. Le lecteur PDF est PDFium (`npm run fetch:pdfium` le télécharge, c'est fait automatiquement par `tauri dev` et `tauri build`).

Si un relevé n'est pas reconnu, le *gabarit* (la mise en page avec chaque chiffre et lettre masqués) suffit pour ajuster le lecteur, sans partager tes données.

## Feuille de route

1. ✅ Fondations : coffre chiffré, caviardage, import CSV/OFX, catégorisation, détection des abonnements, recettes, outils du cerveau, prototype d'interface.
2. Brancher l'interface au cœur (commandes Tauri) ; import PDF avec un extracteur local.
3. Serveur MCP local (`smfinances --mcp`) et clients Ollama / API Claude.
4. Recettes pour les grandes banques (contributions bienvenues) ; rappel mensuel.
5. Objectifs et prévisions branchés sur les vraies données.
6. Publication open source : guide, recettes partagées, audit de sécurité.

## Licence

[Apache-2.0](LICENSE).
