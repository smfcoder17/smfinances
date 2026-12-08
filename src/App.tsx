import { useEffect, useState } from "react";
import Home from "./pages/Home";
import Accounts from "./pages/Accounts";
import Statements from "./pages/Statements";
import Subscriptions from "./pages/Subscriptions";
import Goals from "./pages/Goals";
import Assistant from "./pages/Assistant";
import Settings from "./pages/Settings";
import Transactions from "./pages/Transactions";
import { subscriptions as initialSubs, transactions as initialTxns, type SubStatus, type Txn } from "./data/mock";
import type { Rule } from "./lib/categorize";
import type { Term } from "./lib/redact";
import { inTauri } from "./lib/api";
import { DataProvider, useData } from "./lib/data";
import UpdateBanner from "./components/UpdateBanner";

export type Page = "home" | "accounts" | "txns" | "statements" | "subs" | "goals" | "assistant" | "settings";
export type Provider = "ollama-local" | "ollama-cloud" | "claude-api" | "claude-desktop";
export interface Brain { provider: Provider; model: string; label: string }

const NAV: { id: Page; label: string }[] = [
  { id: "home", label: "Accueil" },
  { id: "accounts", label: "Comptes" },
  { id: "txns", label: "Transactions" },
  { id: "statements", label: "Relevés" },
  { id: "subs", label: "Abonnements" },
  { id: "goals", label: "Objectifs" },
  { id: "assistant", label: "Assistant" },
];

export default function App() {
  return <DataProvider><Shell /></DataProvider>;
}

function Shell() {
  const data = useData();
  const [page, setPage] = useState<Page>("home");
  const [subs, setSubs] = useState(inTauri ? [] : initialSubs);
  useEffect(() => { if (!data.demo) setSubs(data.subs); }, [data.demo, data.subs]);
  // Recharger les totaux quand on revient à une page de synthèse (après un import, par exemple).
  const { reload } = data;
  useEffect(() => { if (inTauri && page !== "txns") reload().catch(() => {}); }, [page, reload]);
  const [brain, setBrainState] = useState<Brain>(() => {
    try {
      const saved = localStorage.getItem("brain");
      if (saved) return JSON.parse(saved);
    } catch { /* ignoré */ }
    return inTauri
      ? { provider: "ollama-local", model: "", label: "Ollama local · aucun modèle choisi" }
      : { provider: "ollama-local", model: "qwen3:8b", label: "Ollama local · qwen3:8b" };
  });
  const setBrain = (b: Brain) => { setBrainState(b); try { localStorage.setItem("brain", JSON.stringify(b)); } catch { /* ignoré */ } };
  const [terms, setTerms] = useState<Term[]>(inTauri ? [] : [
    { value: "Jean Exemple", kind: "person" },
    { value: "Marie Exemple", kind: "person" },
    { value: "12 rue des Pins", kind: "address" },
  ]);
  const [txns, setTxns] = useState<Txn[]>(inTauri ? [] : initialTxns);
  const [rules, setRules] = useState<Rule[]>([]);
  const [allowWrites, setAllowWrites] = useState(true);
  const setStatus = (id: string, status: SubStatus) => setSubs((s) => s.map((x) => (x.id === id ? { ...x, status } : x)));
  const local = brain.provider === "ollama-local";

  return (
    <div className="app">
      <aside className="side">
        <div className="brand"><span className="logo" aria-hidden="true" />SMFinances</div>
        <nav>
          {NAV.map((n) => (
            <button key={n.id} className={page === n.id ? "on" : ""} onClick={() => setPage(n.id)}>{n.label}</button>
          ))}
        </nav>
        <div className="side-foot">
          <button className={page === "settings" ? "on" : ""} onClick={() => setPage("settings")}>Réglages</button>
          <div className={`status ${local ? "ok" : "warn"}`}>
            <span className="dot" />
            <div>
              <b>{local ? "Tout reste sur ton PC" : "Cerveau externe actif"}</b>
              <div className="small">{brain.label}</div>
            </div>
          </div>
          {!inTauri && <div className="small muted proto">Prototype · données fictives</div>}
        </div>
      </aside>
      <main>
        <UpdateBanner />
        {page === "home" && <Home subs={subs} go={setPage} />}
        {page === "accounts" && <Accounts go={setPage} />}
        {page === "txns" && <Transactions txns={txns} setTxns={setTxns} rules={rules} setRules={setRules} terms={terms} />}
        {page === "statements" && <Statements go={setPage} />}
        {page === "subs" && <Subscriptions subs={subs} setStatus={setStatus} />}
        {page === "goals" && <Goals subs={subs} />}
        {page === "assistant" && <Assistant subs={subs} setStatus={setStatus} brain={brain} terms={terms} txns={txns} setTxns={setTxns} allowWrites={allowWrites} setAllowWrites={setAllowWrites} />}
        {page === "settings" && <Settings brain={brain} setBrain={setBrain} terms={terms} setTerms={setTerms} />}
      </main>
    </div>
  );
}
