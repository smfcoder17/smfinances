// Télécharge PDFium (moteur PDF de Chromium, binaires de bblanchon/pdfium-binaries)
// pour le système courant, dans src-tauri/pdfium/. Lancé avant `tauri dev` et `tauri build`.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, copyFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const VERSION = process.env.PDFIUM_VERSION ?? "chromium/8193";
const NAMES = {
  "win32-x64": ["win-x64", "bin/pdfium.dll", "pdfium.dll"],
  "win32-arm64": ["win-arm64", "bin/pdfium.dll", "pdfium.dll"],
  "darwin-arm64": ["mac-arm64", "lib/libpdfium.dylib", "libpdfium.dylib"],
  "darwin-x64": ["mac-x64", "lib/libpdfium.dylib", "libpdfium.dylib"],
  "linux-x64": ["linux-x64", "lib/libpdfium.so", "libpdfium.so"],
  "linux-arm64": ["linux-arm64", "lib/libpdfium.so", "libpdfium.so"],
};
// PDFIUM_TARGET=mac-x64 (par ex.) pour construire pour une autre architecture que la machine.
const wanted = process.env.PDFIUM_TARGET;
const target = wanted
  ? Object.values(NAMES).find(([n]) => n === wanted)
  : NAMES[`${process.platform}-${process.arch}`];
if (!target) throw new Error(`Plateforme non prise en charge : ${wanted ?? `${process.platform}-${process.arch}`}`);

const [name, inner, file] = target;
const outDir = join(import.meta.dirname, "..", "src-tauri", "pdfium");
const out = join(outDir, file);
if (existsSync(out) && !process.argv.includes("--force")) {
  console.log(`PDFium déjà présent : ${out}`);
  process.exit(0);
}
const url = `https://github.com/bblanchon/pdfium-binaries/releases/download/${encodeURIComponent(VERSION)}/pdfium-${name}.tgz`;
console.log(`Téléchargement de ${url}`);
const res = await fetch(url);
if (!res.ok) throw new Error(`Échec du téléchargement : ${res.status}`);
const work = mkdtempSync(join(tmpdir(), "pdfium-"));
const tgz = join(work, "pdfium.tgz");
writeFileSync(tgz, Buffer.from(await res.arrayBuffer()));
// Chemins relatifs : le tar de Git pour Windows lit « C: » comme un hôte distant.
execFileSync("tar", ["-xzf", "pdfium.tgz"], { cwd: work });
mkdirSync(outDir, { recursive: true });
copyFileSync(join(work, inner), out);
console.log(`PDFium installé : ${out}`);
