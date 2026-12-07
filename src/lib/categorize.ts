// Même logique que crates/fin-core/src/categorize.rs (version web du prototype).

export interface Rule { pattern: string; category: string }

const BUILTIN: [string, string[]][] = [
  ["Revenus", ["paie", "payroll", "salaire", "depot direct"]],
  ["Logement", ["hypotheque", "mortgage", "loyer", "rent"]],
  ["Épicerie", ["iga", "metro", "maxi", "provigo", "super c", "costco"]],
  ["Restaurants", ["tim hortons", "mcdonald", "subway", "starbucks", "restaurant", "resto", "pizza"]],
  ["Transport", ["petro", "esso", "shell", "ultramar", "uber"]],
  ["Services", ["hydro", "videotron", "bell", "rogers", "telus", "fizz"]],
  ["Abonnements", ["netflix", "spotify", "disney", "prime", "adobe"]],
  ["Santé", ["pharmaprix", "jean coutu", "familiprix", "uniprix"]],
  ["Magasinage", ["amazon", "walmart", "canadian tire", "dollarama"]],
  ["Transferts", ["virement", "transfer", "interac"]],
  ["Frais bancaires", ["frais", "fee", "interets"]],
];

export const norm = (s: string) =>
  ` ${s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/[^a-z ]+/g, " ").replace(/\s+/g, " ").trim()} `;

export const merchantKey = (s: string) =>
  norm(s).trim().split(" ").filter((w) => w.length > 1 && !["ca", "qc", "on", "inc"].includes(w)).slice(0, 3).join(" ");

export function categorize(raw: string, amount: number, rules: Rule[]): { category: string; source: "toi" | "règle" } | null {
  const key = norm(raw);
  for (const r of rules) if (key.includes(` ${r.pattern} `)) return { category: r.category, source: "toi" };
  for (const [cat, words] of BUILTIN) {
    if ((cat === "Revenus") !== amount > 0 && cat !== "Transferts") continue;
    if (words.some((w) => key.includes(norm(w)))) return { category: cat, source: "règle" };
  }
  return null;
}
