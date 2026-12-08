# Versions et rythme

## Rythme

- **Une préversion toutes les deux semaines** si `main` a changé (0.x).
- **Un correctif** (0.x.y) dès qu'un bogue empêche d'importer ou corrompt des données.
- Les tickets du prochain cycle sont dans le jalon de la version (`Milestones`).

## Publier une version

1. Vérifie que la CI de `main` est verte.
2. Mets à jour `CHANGELOG.md` (déplace « Non publié » sous le nouveau numéro).
3. Change le numéro dans `package.json`, `Cargo.toml` (workspace) et `src-tauri/tauri.conf.json`.
4. Pour tester avant de publier : lance **Publication** à la main sur la branche (onglet Actions). Il crée une version brouillon ; installe-la et vérifie.
5. Fusionne, puis crée l'étiquette : `git tag v0.3.0 && git push origin v0.3.0`. **Publication** construit, signe et publie la version. Les apps installées la proposent au démarrage (« Mettre à jour et redémarrer »), sans réinstallation.

## Signature des mises à jour

Les mises à jour sont signées : l'app refuse un paquet qui n'est pas signé par la clé du projet. La clé publique est dans `src-tauri/tauri.conf.json` ; la clé privée est le secret `TAURI_SIGNING_PRIVATE_KEY` du dépôt, et le mainteneur en garde une copie hors de GitHub. Sans elle, plus aucune mise à jour ne peut être publiée.

## Numéros

- `0.x` : préversions, le format du coffre peut encore changer (avec migration automatique).
- `1.0` : quand l'import, le classement et le cerveau sont stables et qu'un audit de sécurité est fait.
