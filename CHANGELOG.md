# Journal des versions

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Versions : [SemVer](https://semver.org/lang/fr/).

## [Non publié]

## [0.2.1] - 2026-12-08

### Corrigé
- L'app de bureau n'affiche plus aucune donnée de démonstration : chaque page montre tes vraies données ou un écran vide qui invite à importer. Les exemples inventés restent réservés à la démo web.
- L'accueil, les objectifs et les abonnements sont calculés à partir de tes transactions importées.
- Le résultat du dernier import reste affiché après un changement de page ou un redémarrage.
- La liste des modèles Ollama vient de ton Ollama (modèles réellement installés).

### Ajouté
- Mise à jour automatique : l'app propose la nouvelle version et s'installe d'un clic, sans réinstaller.
- Transactions groupées par mois, avec recherche, filtres (mois, compte, catégorie) et pages de 50.

## [0.2.0] - 2026-12-07

### Ajouté
- Installeurs Windows, macOS et Linux construits par GitHub Actions.
- Lecture des relevés PDF sans IA (PDFium), avec contrôle des soldes de chaque relevé.
- Import d'un dossier entier de relevés en un geste ; les doublons sont ignorés.
- Classement par règles : chaque catégorie choisie devient une règle.
- Profil « Ta situation » et consignes de l'agent fondées sur les bonnes pratiques financières.
- Vérification automatique qu'aucune donnée personnelle n'entre dans le dépôt.

## [0.1.0] - 2026-12-07

### Ajouté
- Coffre chiffré (SQLCipher + trousseau du système), caviardage sans IA, import CSV/OFX, détection des abonnements, recettes de banques, prototype d'interface.
