import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CATEGORIES, type Txn } from "../data/mock";
import { categorize, merchantKey, type Rule } from "../lib/categorize";
import { parseFile } from "../lib/ingest";
import { redact, type Term } from "../lib/redact";
import { suggestCategory } from "../lib/ai-mock";
import { desktop, inTauri, type FileReport } from "../lib/api";
import { money } from "../lib/format";

interface Suggestion { id: string; category: string }
const statusLabel: Record<FileReport["status"], string> = {
  ok: "soldes vérifiés",
  unchecked: "importé",
  mismatch: "à vérifier",
  failed: "non importé",
};

export default function Transactions({ txns: webTxns, setTxns: setWebTxns, rules: webRules, setRules: setWebRules, terms }: {
  txns: Txn[]; setTxns: (f: (t: Txn[]) => Txn[]) => void; rules: Rule[]; setRules: (f: (r: Rule[]) => Rule[]) => void; terms: Term[];
}) {
  const [over, setOver] = useState(false);
  const [busy, setBusy] = useState(false);
  const [reports, setReports] = useState<FileReport[]>([]);
  const [aiView, setAiView] = useState(false);
  const [suggestions, setSuggestions] = useState<Suggestion[]>([]);
  const [msg, setMsg] = useState("");
  const [deskTxns, setDeskTxns] = useState<Txn[]>([]);
  const [deskRules, setDeskRules] = useState<Rule[]>([]);
  const [filter, setFilter] = useState("");
  const [month, setMonth] = useState("");
  const [account, setAccount] = useState("");
  const [q, setQ] = useState("");
  const [page, setPage] = useState(0);
  const [allReports, setAllReports] = useState(false);
  const PAGE = 50;
  const input = useRef<HTMLInputElement>(null);

  const txns = inTauri ? deskTxns : webTxns;
  const rules = inTauri ? deskRules : webRules;

  const reload = useCallback(async () => {
    if (!inTauri) return;
    const [t, r] = await Promise.all([desktop.transactions(), desktop.rules()]);
    setDeskTxns(t);
    setDeskRules(r);
  }, []);

  const importPaths = useCallback(async (paths: string[]) => {
    if (!paths.length) return;
    setBusy(true);
    setMsg("Lecture des relevés sur ton PC…");
    try {
      const r = await desktop.importPaths(paths);
      setReports(r.files);
      const bad = r.files.filter((f) => f.status === "mismatch" || f.status === "failed").length;
      setMsg(`${r.files.length} fichiers lus · ${r.new_transactions} nouvelles transactions · ${r.categorized} classées par les règles${bad ? ` · ${bad} fichier(s) à vérifier` : ""}.`);
      await reload();
    } catch (e) {
      setMsg(String(e));
    } finally {
      setBusy(false);
    }
  }, [reload]);

  useEffect(() => {
    if (!inTauri) return;
    reload().catch((e) => setMsg(String(e)));
    desktop.lastImport().then((r) => r && setReports(r.files)).catch(() => {});
    let off: (() => void) | undefined;
    desktop.onDrop(importPaths, setOver).then((u) => (off = u));
    return () => off?.();
  }, [reload, importPaths]);

  const publicOf = useMemo(() => {
    const m = new Map<string, string>();
    for (const t of txns) m.set(t.id, redact(t.raw, terms).text);
    return m;
  }, [txns, terms]);
  const uncategorized = txns.filter((t) => !t.category).length;
  const monthsList = useMemo(() => [...new Set(txns.map((t) => t.date.slice(0, 7)))].sort().reverse(), [txns]);
  const accountsList = useMemo(() => [...new Set(txns.map((t) => t.account))].sort(), [txns]);
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return txns
      .filter((t) => !filter || (filter === "__todo" ? !t.category : t.category === filter))
      .filter((t) => !month || t.date.startsWith(month))
      .filter((t) => !account || t.account === account)
      .filter((t) => !needle || t.raw.toLowerCase().includes(needle))
      .sort((a, b) => b.date.localeCompare(a.date));
  }, [txns, filter, month, account, q]);
  useEffect(() => setPage(0), [filter, month, account, q]);
  const pages = Math.max(1, Math.ceil(shown.length / PAGE));
  const pageRows = shown.slice(page * PAGE, page * PAGE + PAGE);
  const monthLabel = (ym: string) => new Date(ym + "-15T12:00").toLocaleDateString("fr-CA", { month: "long", year: "numeric" });
  const monthTotals = useMemo(() => {
    const m = new Map<string, { in: number; out: number; n: number }>();
    for (const t of shown) {
      const k = t.date.slice(0, 7);
      const v = m.get(k) ?? { in: 0, out: 0, n: 0 };
      if (t.amount > 0) v.in += t.amount; else v.out += -t.amount;
      v.n++;
      m.set(k, v);
    }
    return m;
  }, [shown]);

  // Prototype web : lecture CSV/OFX dans le navigateur.
  const ingestWeb = async (files: FileList | File[]) => {
    const out: FileReport[] = [];
    const added: Txn[] = [];
    for (const f of Array.from(files)) {
      if (/\.pdf$/i.test(f.name)) {
        out.push({ file: f.name, path: "", status: "failed", account: null, transactions: 0, new: 0, message: "PDF : lu par l'app de bureau, pas dans la démo web" });
        continue;
      }
      try {
        const parsed = parseFile(f.name, await f.text(), f.name.replace(/\.[^.]+$/, ""));
        const secrets = parsed.reduce((s, t) => s + redact(t.raw, terms).findings.length, 0);
        added.push(...parsed);
        out.push({ file: f.name, path: "", status: "unchecked", account: null, transactions: parsed.length, new: parsed.length, message: `${secrets} éléments confidentiels gardés au coffre` });
      } catch (e) {
        out.push({ file: f.name, path: "", status: "failed", account: null, transactions: 0, new: 0, message: (e as Error).message });
      }
    }
    setWebTxns((t) => [...added, ...t]);
    setReports((r) => [...out, ...r]);
  };

  const autoClassify = async () => {
    if (inTauri) {
      const n = await desktop.autoCategorize();
      await reload();
      setMsg(`${n} transactions classées par les règles locales, sans IA.`);
      return;
    }
    let n = 0;
    setWebTxns((list) => list.map((t) => {
      if (t.category) return t;
      const c = categorize(t.raw, t.amount, webRules);
      if (!c) return t;
      n++;
      return { ...t, category: c.category, source: c.source };
    }));
    setTimeout(() => setMsg(`${n} transactions classées par les règles locales, sans IA.`), 0);
  };

  const askAi = () => {
    const todo = txns.filter((t) => !t.category);
    setSuggestions(todo.map((t) => ({ id: t.id, category: suggestCategory(publicOf.get(t.id)!, t.amount) })));
    setMsg(inTauri
      ? "Suggestions de démonstration : le branchement d'Ollama et de Claude est l'étape suivante. Seuls le marchand caviardé et le montant leur seront envoyés."
      : `${todo.length} transactions envoyées au cerveau, sous forme anonymisée (marchand caviardé et montant seulement).`);
  };

  const setCategory = async (t: Txn, category: string) => {
    setSuggestions((s) => s.filter((x) => x.id !== t.id));
    if (inTauri) {
      const rule = await desktop.setCategory(t.id, category, true);
      await reload();
      if (rule) setMsg(`Règle créée : « ${rule.pattern} » → ${category}. Appliquée aux transactions non classées et aux prochains relevés.`);
      return;
    }
    setWebTxns((list) => list.map((x) => (x.id === t.id ? { ...x, category, source: "toi" } : x)));
    const pattern = merchantKey(t.raw);
    if (pattern) {
      setWebRules((r) => [{ pattern, category }, ...r.filter((x) => x.pattern !== pattern)]);
      setMsg(`Règle créée : « ${pattern} » → ${category}. Elle s'appliquera aux prochains relevés.`);
    }
  };

  const removeRule = async (pattern: string) => {
    if (inTauri) {
      await desktop.deleteRule(pattern);
      await reload();
    } else setWebRules((x) => x.filter((y) => y.pattern !== pattern));
  };

  // Pour signaler un format non reconnu sans partager de données : chaque lettre et chiffre masqués.
  const copyTemplate = async (path: string) => {
    try {
      await navigator.clipboard.writeText(await desktop.template(path));
      setMsg("Gabarit copié. Vérifie-le, puis colle-le dans un ticket « Format de relevé non reconnu » sur GitHub.");
    } catch (e) {
      setMsg(String(e));
    }
  };

  const pick = async (folder: boolean) => {
    if (!inTauri) return input.current?.click();
    await importPaths(await (folder ? desktop.pickFolders() : desktop.pickFiles()));
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Transactions</h1>
          <p className="muted">{txns.length} transactions · {uncategorized} à classer</p>
        </div>
        <div className="actions">
          <label className="toggle small"><input type="checkbox" checked={aiView} onChange={(e) => setAiView(e.target.checked)} /> Voir ce que voit l'IA</label>
          <button className="btn" onClick={autoClassify}>Classer par règles</button>
          <button className="btn primary" disabled={!uncategorized} onClick={askAi}>Demander à l'IA</button>
        </div>
      </header>

      <div
        className={`dropzone big-drop ${over ? "over" : ""}`}
        onDragOver={(e) => { if (!inTauri) { e.preventDefault(); setOver(true); } }}
        onDragLeave={() => !inTauri && setOver(false)}
        onDrop={(e) => { if (!inTauri) { e.preventDefault(); setOver(false); ingestWeb(e.dataTransfer.files); } }}
      >
        <b>{busy ? "Lecture en cours…" : "Glisse ici tous tes relevés, ou un dossier entier"}</b>
        <div className="small">PDF, CSV, OFX, QFX. Lus sur ton PC, sans IA. Les doublons sont ignorés et chaque relevé PDF est contrôlé avec ses soldes.</div>
        <div className="actions">
          <button className="btn small" disabled={busy} onClick={() => pick(true)}>Choisir un dossier</button>
          <button className="btn small" disabled={busy} onClick={() => pick(false)}>Choisir des fichiers</button>
        </div>
        <input ref={input} type="file" multiple accept=".csv,.ofx,.qfx,.txt,.pdf" hidden onChange={(e) => e.target.files && ingestWeb(e.target.files)} />
      </div>

      {msg && <p className="small ask-msg">{msg}</p>}
      {reports.length > 0 && (() => {
        const order = { failed: 0, mismatch: 1, unchecked: 2, ok: 3 } as const;
        const sorted = [...reports].sort((a, b) => order[a.status] - order[b.status]);
        const count = (st: FileReport["status"]) => reports.filter((r) => r.status === st).length;
        const list = allReports ? sorted : sorted.slice(0, 8);
        return (
        <>
        <p className="small">
          <b>Dernier import :</b> {reports.length} fichiers · {count("ok")} soldes vérifiés · {count("unchecked")} importés · {count("mismatch")} à vérifier · {count("failed")} non importés
          {reports.length > 8 && <> · <button className="link" onClick={() => setAllReports(!allReports)}>{allReports ? "réduire" : "tout voir"}</button></>}
        </p>
        <table className="table reports-table">
          <thead><tr><th>Fichier</th><th>Compte</th><th className="num">Transactions</th><th>État</th></tr></thead>
          <tbody>
            {list.map((r, i) => (
              <tr key={i} className={`st-${r.status}`}>
                <td>{r.file}</td>
                <td className="small muted">{r.account ?? ""}</td>
                <td className="num">{r.new}{r.new !== r.transactions ? ` / ${r.transactions}` : ""}</td>
                <td className="small"><b>{statusLabel[r.status]}</b> · {r.message}
                  {inTauri && r.status !== "ok" && /\.pdf$/i.test(r.file) && (
                    <> · <button className="link" onClick={() => copyTemplate(r.path)}>Copier le gabarit masqué</button></>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </>
        );
      })()}

      <div className="filters">
        <input className="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Rechercher un libellé" aria-label="Rechercher" />
        <select value={month} onChange={(e) => setMonth(e.target.value)} aria-label="Mois">
          <option value="">Tous les mois</option>
          {monthsList.map((m) => <option key={m} value={m}>{monthLabel(m)}</option>)}
        </select>
        <select value={account} onChange={(e) => setAccount(e.target.value)} aria-label="Compte">
          <option value="">Tous les comptes</option>
          {accountsList.map((a) => <option key={a}>{a}</option>)}
        </select>
        <select value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Catégorie">
          <option value="">Toutes les catégories</option>
          <option value="__todo">À classer</option>
          {CATEGORIES.map((c) => <option key={c}>{c}</option>)}
        </select>
      </div>

      <table className="table txns">
        <thead>
          <tr><th>Date</th><th>{aiView ? "Ce que voit l'IA" : "Libellé (reste sur ton PC)"}</th><th>Compte</th><th className="num">Montant</th><th>Catégorie</th></tr>
        </thead>
        <tbody>
          {pageRows.length === 0 && (
            <tr><td colSpan={5} className="muted small">{txns.length ? "Aucune transaction ne correspond aux filtres." : "Aucune transaction pour l'instant. Importe tes relevés ci-dessus."}</td></tr>
          )}
          {pageRows.map((t, i) => {
            const sug = suggestions.find((s) => s.id === t.id);
            const ym = t.date.slice(0, 7);
            const head = i === 0 || pageRows[i - 1].date.slice(0, 7) !== ym;
            const tot = monthTotals.get(ym);
            return (
              <Fragment key={t.id}>
              {head && (
                <tr className="month-row">
                  <td colSpan={3}><b>{monthLabel(ym)}</b> <span className="muted small">· {tot?.n} transactions</span></td>
                  <td className="num small" colSpan={2}><span className="pos">+{money(tot?.in ?? 0)}</span> · −{money(tot?.out ?? 0)}</td>
                </tr>
              )}
              <tr className={!t.category ? "todo" : ""}>
                <td className="small">{t.date}</td>
                <td className={aiView ? "mono small" : ""}>{aiView ? publicOf.get(t.id) : t.raw}</td>
                <td className="small muted">{aiView ? "[COMPTE]" : t.account}</td>
                <td className={`num ${t.amount > 0 ? "pos" : ""}`}>{money(t.amount)}</td>
                <td>
                  {sug ? (
                    <span className="sugg">
                      <span className="chip">IA : {sug.category}</span>
                      <button className="link" onClick={() => setCategory(t, sug.category)}>Accepter</button>
                    </span>
                  ) : (
                    <select value={t.category ?? ""} onChange={(e) => setCategory(t, e.target.value)} aria-label="Catégorie">
                      <option value="" disabled>À classer</option>
                      {CATEGORIES.map((c) => <option key={c}>{c}</option>)}
                    </select>
                  )}
                  {t.source && !sug && <span className="muted small src">{t.source}</span>}
                </td>
              </tr>
              </Fragment>
            );
          })}
        </tbody>
      </table>
      {shown.length > PAGE && (
        <div className="pager">
          <button className="btn small" disabled={page === 0} onClick={() => setPage(page - 1)}>← Plus récentes</button>
          <span className="small muted">Page {page + 1} sur {pages} · {shown.length} transactions</span>
          <button className="btn small" disabled={page >= pages - 1} onClick={() => setPage(page + 1)}>Plus anciennes →</button>
        </div>
      )}

      <section className="panel mt">
        <h2>Tes règles de classement</h2>
        {rules.length === 0 ? <p className="muted small">Aucune règle pour l'instant. Chaque catégorie que tu choisis ou valides devient une règle.</p> : (
          <ul className="terms">
            {rules.map((r) => (
              <li key={r.pattern}><span className="mono">{r.pattern}</span> → <b>{r.category}</b>
                <button className="link" onClick={() => removeRule(r.pattern)}>retirer</button></li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
