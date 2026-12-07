// Aperçu du caviardage dans le prototype web. Dans l'app, c'est le cœur Rust
// (crates/fin-core/src/redact.rs) qui fait ce travail, avec les mêmes règles.

export interface Term { value: string; kind: "person" | "address" | "other" }
export interface Redacted { text: string; findings: { label: string; kind: string }[] }

const luhn = (s: string) => {
  const d = s.replace(/\D/g, "").split("").map(Number).reverse();
  if (d.length < 2) return false;
  return d.reduce((acc, x, i) => acc + (i % 2 ? (x * 2 > 9 ? x * 2 - 9 : x * 2) : x), 0) % 10 === 0;
};
const digitCount = (s: string) => s.replace(/\D/g, "").length;

type Rule = { kind: string; re: RegExp; keep?: (s: string) => boolean };
const rules: Rule[] = [
  { kind: "COURRIEL", re: /\b[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}\b/gi },
  { kind: "CARTE", re: /\b\d(?:[ -]?\d){12,18}\b/g, keep: luhn },
  { kind: "NAS", re: /\b\d{3}[ -]?\d{3}[ -]?\d{3}\b/g, keep: (s) => digitCount(s) === 9 && luhn(s) },
  { kind: "TELEPHONE", re: /(?:\+?1[ .-]?)?(?:\(\d{3}\)|\b\d{3})[ .-]?\d{3}[ .-]\d{4}\b/g },
  { kind: "CODE_POSTAL", re: /\b[ABCEGHJ-NPRSTVXY]\d[A-Z] ?\d[A-Z]\d\b/gi },
  { kind: "NUMERO", re: /\b\d(?:[ -]?\d){6,}\b/g, keep: (s) => !/^\d{4}-\d{2}-\d{2}$/.test(s) },
];
const termLabel = { person: "PERSONNE", address: "ADRESSE", other: "PRIVE" } as const;

export function redact(text: string, terms: Term[]): Redacted {
  type Span = { start: number; end: number; kind: string };
  const spans: Span[] = [];
  const lower = text.toLowerCase();
  for (const t of [...terms].sort((a, b) => b.value.length - a.value.length)) {
    const v = t.value.trim().toLowerCase();
    if (!v) continue;
    let from = 0;
    for (let i = lower.indexOf(v, from); i !== -1; i = lower.indexOf(v, from)) {
      spans.push({ start: i, end: i + v.length, kind: termLabel[t.kind] });
      from = i + v.length;
    }
  }
  for (const r of rules) {
    for (const m of text.matchAll(r.re)) {
      if (!r.keep || r.keep(m[0])) spans.push({ start: m.index!, end: m.index! + m[0].length, kind: r.kind });
    }
  }
  spans.sort((a, b) => a.start - b.start);
  const kept: Span[] = [];
  for (const s of spans) {
    const last = kept.at(-1);
    if (last && s.start < last.end) {
      if (s.end - s.start > last.end - last.start) kept.splice(-1, 1, s);
    } else kept.push(s);
  }
  const labels = new Map<string, string>();
  const counters = new Map<string, number>();
  const findings: Redacted["findings"] = [];
  let out = "";
  let cursor = 0;
  for (const s of kept) {
    const value = text.slice(s.start, s.end);
    const key = `${s.kind}:${value.toLowerCase().replace(/\W/g, "")}`;
    let label = labels.get(key);
    if (!label) {
      const n = (counters.get(s.kind) ?? 0) + 1;
      counters.set(s.kind, n);
      label = `[${s.kind}_${n}]`;
      labels.set(key, label);
    }
    out += text.slice(cursor, s.start) + label;
    findings.push({ label, kind: s.kind });
    cursor = s.end;
  }
  return { text: out + text.slice(cursor), findings };
}
