#!/usr/bin/env node
// Vérifie qu'aucune donnée personnelle n'entre dans le dépôt public.
// Lancé par la CI à chaque PR et utilisable en local : `npm run check:privacy`.
// Les exemples de test volontaires sont listés dans `.privacy-allow` (une chaîne par ligne).
import { execFileSync } from "node:child_process";
import { readFileSync, existsSync } from "node:fs";

const files = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);
const allow = existsSync(".privacy-allow")
  ? readFileSync(".privacy-allow", "utf8").split("\n").map((l) => l.trim()).filter((l) => l && !l.startsWith("#"))
  : [];

// Fichiers de relevés ou de données : seulement dans les dossiers d'exemples synthétiques.
const DATA_EXT = /\.(pdf|csv|ofx|qfx|qbo|xlsx?|db|sqlite|sqlite3)$/i;
const FIXTURE_DIR = /(^|\/)(tests\/fixtures|examples)\//;
const SKIP = /(^|\/)(package-lock\.json|Cargo\.lock)$|\.(png|ico|icns|svg|woff2?)$/i;

const EMAIL = /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g;
const EMAIL_OK = /(\.(png|jpe?g|svg)$|@example\.(com|org|ca)|@exemple\.|@mail\.com$|@courriel\.ca$|noreply|@users\.noreply\.github\.com$|@anthropic\.com$)/i;
const CARD = /\b(?:\d[ -]?){13,19}\b/g;

function luhn(digits) {
  let sum = 0;
  for (let i = 0; i < digits.length; i++) {
    let d = Number(digits[digits.length - 1 - i]);
    if (i % 2 === 1) { d *= 2; if (d > 9) d -= 9; }
    sum += d;
  }
  return sum % 10 === 0;
}

const problems = [];
for (const f of files) {
  if (DATA_EXT.test(f) && !FIXTURE_DIR.test(f)) problems.push(`${f} : fichier de données hors de tests/fixtures ou examples`);
  if (SKIP.test(f) || DATA_EXT.test(f)) continue;
  let text;
  try { text = readFileSync(f, "utf8"); } catch { continue; }
  text.split("\n").forEach((line, i) => {
    if (allow.some((a) => line.includes(a))) return;
    for (const m of line.matchAll(EMAIL)) {
      if (!EMAIL_OK.test(m[0])) problems.push(`${f}:${i + 1} : adresse courriel « ${m[0]} »`);
    }
    for (const m of line.matchAll(CARD)) {
      const d = m[0].replace(/\D/g, "");
      if (d.length >= 13 && luhn(d) && !/^(\d)\1+$/.test(d)) problems.push(`${f}:${i + 1} : numéro qui ressemble à une carte`);
    }
  });
}

if (problems.length) {
  console.error("Données possiblement personnelles :\n" + problems.map((p) => "  - " + p).join("\n"));
  console.error("\nSi c'est un exemple inventé exprès pour un test, ajoute la chaîne à .privacy-allow.");
  process.exit(1);
}
console.log(`Vérification de confidentialité : ${files.length} fichiers, rien trouvé.`);
