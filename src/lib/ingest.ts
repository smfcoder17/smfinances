// Lecture CSV / OFX dans le prototype web. Dans l'app : crates/fin-core/src/ingest.rs.
import type { Txn } from "../data/mock";

export function parseAmount(s: string): number | null {
  const t = s.trim();
  if (!t) return null;
  const neg = t.startsWith("-") || (t.startsWith("(") && t.endsWith(")"));
  const c = t.replace(/[^\d.,]/g, "");
  const i = Math.max(c.lastIndexOf(","), c.lastIndexOf("."));
  const [int, frac] = i >= 0 && c.length - i - 1 <= 2 ? [c.slice(0, i), c.slice(i + 1)] : [c, ""];
  const v = Number(`${int.replace(/\D/g, "") || "0"}.${frac.padEnd(2, "0")}`);
  return Number.isFinite(v) ? (neg ? -v : v) : null;
}

function parseDate(s: string): string | null {
  const t = s.trim();
  let m = t.match(/^(\d{4})[-/]?(\d{2})[-/]?(\d{2})/);
  if (m) return `${m[1]}-${m[2]}-${m[3]}`;
  m = t.match(/^(\d{2})\/(\d{2})\/(\d{4})/);
  if (m) return Number(m[1]) > 12 ? `${m[3]}-${m[2]}-${m[1]}` : `${m[3]}-${m[1]}-${m[2]}`;
  return null;
}

function splitLine(line: string, sep: string): string[] {
  const out: string[] = [];
  let cur = "", q = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '"' && q && line[i + 1] === '"') { cur += '"'; i++; }
    else if (c === '"') q = !q;
    else if (c === sep && !q) { out.push(cur.trim()); cur = ""; }
    else cur += c;
  }
  out.push(cur.trim());
  return out;
}

export function parseFile(name: string, text: string, account: string): Txn[] {
  const id = (n: number) => `${name}-${n}`;
  if (/\.(ofx|qfx)$/i.test(name) || /<OFX>/i.test(text)) {
    return text.split("<STMTTRN>").slice(1).flatMap((b, n) => {
      const tag = (t: string) => b.match(new RegExp(`<${t}>([^<\\r\\n]*)`, "i"))?.[1].trim() ?? "";
      const date = parseDate(tag("DTPOSTED"));
      const amount = parseAmount(tag("TRNAMT"));
      if (!date || amount === null) return [];
      return [{ id: id(n), date, account, amount, raw: `${tag("NAME")} ${tag("MEMO")}`.trim(), category: null }];
    });
  }
  const lines = text.replace(/^﻿/, "").split(/\r?\n/).filter((l) => l.trim());
  const head = lines.shift() ?? "";
  const sep = (head.match(/;/g)?.length ?? 0) > (head.match(/,/g)?.length ?? 0) ? ";" : ",";
  const h = splitLine(head, sep).map((x) => x.toLowerCase());
  const find = (...n: string[]) => h.findIndex((x) => n.some((k) => x.includes(k)));
  const di = find("date"), de = find("description", "libellé", "libelle", "détails", "marchand", "payee");
  const am = find("montant", "amount"), db = find("débit", "debit", "retrait"), cr = find("crédit", "credit", "dépôt", "depot");
  if (di < 0 || de < 0 || (am < 0 && db < 0 && cr < 0)) throw new Error("Colonnes date, description et montant introuvables");
  return lines.flatMap((l, n) => {
    const c = splitLine(l, sep);
    const date = parseDate(c[di] ?? "");
    let amount = am >= 0 ? parseAmount(c[am] ?? "") : null;
    if (am < 0) {
      const d = parseAmount(c[db] ?? ""), k = parseAmount(c[cr] ?? "");
      amount = d ? -Math.abs(d) : k !== null ? Math.abs(k) : null;
    }
    if (!date || amount === null) return [];
    return [{ id: id(n), date, account, amount, raw: c[de] ?? "", category: null }];
  });
}
