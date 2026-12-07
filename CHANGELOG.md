# Journal des versions

Format : [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Versions : [SemVer](https://semver.org/lang/fr/).

## [Non publié]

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
