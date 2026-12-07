# Versions et rythme

## Rythme

- **Une préversion toutes les deux semaines** si `main` a changé (0.x).
- **Un correctif** (0.x.y) dès qu'un bogue empêche d'importer ou corrompt des données.
- Les tickets du prochain cycle sont dans le jalon de la version (`Milestones`).

## Publier une version

1. Vérifie que la CI de `main` est verte.
2. Mets à jour `CHANGELOG.md` (déplace « Non publié » sous le nouveau numéro).
3. Change le numéro dans `package.json`, `Cargo.toml` (workspace) et `src-tauri/tauri.conf.json`.
4. Fusionne, puis crée l'étiquette : `git tag v0.3.0 && git push origin v0.3.0`.
5. Le flux **Publication** construit les installeurs et crée une **version brouillon**. Installe celui de Windows sur une vraie machine, importe les relevés d'exemple, puis publie le brouillon.

## Numéros

- `0.x` : préversions, le format du coffre peut encore changer (avec migration automatique).
- `1.0` : quand l'import, le classement et le cerveau sont stables et qu'un audit de sécurité est fait.
