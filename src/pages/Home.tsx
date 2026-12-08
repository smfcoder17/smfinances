import { useMemo, useState } from "react";
import { BarLabels, Bars, Progress, Spark } from "../components/Charts";
import { isLiability, monthlyCost, type Subscription } from "../data/mock";
import { useData } from "../lib/data";
import Empty from "../components/Empty";
import { money, money0, pct } from "../lib/format";
import type { Page } from "../App";
import { useAccounts } from "../lib/useData";

type TileId = "networth" | "cash" | "debts" | "spending" | "categories" | "subs" | "goal" | string;
interface Tile { id: TileId; title: string; custom?: { category: string } }

const DEFAULT_TILES: Tile[] = [
  { id: "networth", title: "Valeur nette" },
  { id: "cash", title: "Argent disponible" },
  { id: "debts", title: "Dettes" },
  { id: "spending", title: "Dépenses, 6 derniers mois" },
  { id: "categories", title: "Ce mois-ci par catégorie" },
  { id: "subs", title: "Abonnements" },
  { id: "goal", title: "Objectif principal" },
];

function load(): { order: Tile[]; hidden: string[] } {
  try {
    const raw = localStorage.getItem("home-tiles");
    if (raw) return JSON.parse(raw);
  } catch { /* stockage indisponible dans la démo */ }
  return { order: DEFAULT_TILES, hidden: [] };
}
function save(v: { order: Tile[]; hidden: string[] }) {
  try { localStorage.setItem("home-tiles", JSON.stringify(v)); } catch { /* ignoré */ }
}

export default function Home({ subs, go }: { subs: Subscription[]; go: (p: Page) => void }) {
  const { accounts, dash } = useAccounts();
  const { demo, loaded, hasData, categories, goals, monthlyIncome, monthlySpending, months } = useData();
  const [state, setState] = useState(load);
  const [editing, setEditing] = useState(false);
  const [ask, setAsk] = useState("");
  const [askMsg, setAskMsg] = useState("");

  const update = (v: typeof state) => { setState(v); save(v); };
  const assets = accounts.filter((a) => !isLiability(a.kind)).reduce((s, a) => s + a.balance, 0);
  const debts = accounts.filter((a) => isLiability(a.kind)).reduce((s, a) => s + a.balance, 0);
  const cash = accounts.filter((a) => a.kind === "chequing" || a.kind === "savings").reduce((s, a) => s + a.balance, 0);
  const subsMonthly = subs.reduce((s, x) => s + monthlyCost(x), 0);
  const toCancel = subs.filter((s) => s.status !== "keep");
  const prev = monthlySpending.at(-2) ?? 0;
  const spendDelta = prev ? (monthlySpending.at(-1) ?? 0) / prev - 1 : 0;
  const maxCat = Math.max(1, ...categories.map((c) => c.amount));

  const move = (i: number, d: number) => {
    const order = [...state.order];
    const j = i + d;
    if (j < 0 || j >= order.length) return;
    [order[i], order[j]] = [order[j], order[i]];
    update({ ...state, order });
  };
  const toggle = (id: string) =>
    update({ ...state, hidden: state.hidden.includes(id) ? state.hidden.filter((h) => h !== id) : [...state.hidden, id] });
  const remove = (id: string) => update({ ...state, order: state.order.filter((t) => t.id !== id) });

  // Interface « agentique » encadrée : la demande choisit une tuile dans un catalogue fixe.
  const askView = () => {
    const q = ask.toLowerCase();
    const cat = categories.find((c) => q.includes(c.name.toLowerCase().split(" ")[0].slice(0, 6)));
    if (!cat) {
      setAskMsg("Je n'ai pas trouvé de catégorie. Essaie « restaurants », « épicerie », « transport »…");
      return;
    }
    const id = `cat-${cat.name}`;
    if (!state.order.some((t) => t.id === id)) {
      update({ ...state, order: [{ id, title: `${cat.name}, 6 mois`, custom: { category: cat.name } }, ...state.order] });
    }
    setAskMsg(`Tuile « ${cat.name}, 6 mois » ajoutée en haut. Calculée sur ton PC, rien n'a été envoyé.`);
    setAsk("");
  };

  const body = (t: Tile) => {
    if (t.custom) {
      const c = categories.find((x) => x.name === t.custom!.category);
      if (!c) return <p className="muted small">Pas encore de dépenses dans cette catégorie.</p>;
      const avg = c.history.reduce((a, b) => a + b, 0) / c.history.length;
      return (
        <>
          <div className="big">{money0(c.amount)}<span className="muted small"> ce mois-ci</span></div>
          <Bars labels={months} values={c.history} />
          <BarLabels labels={months} />
          <p className="muted small">Moyenne sur 6 mois : {money0(avg)}</p>
        </>
      );
    }
    switch (t.id) {
      case "networth":
        return (
          <>
            <div className="big">{money0(assets - debts)}</div>
            <p className="muted small">Actifs {money0(assets)} · Dettes {money0(debts)}</p>
          </>
        );
      case "cash":
        return (
          <>
            <div className="big">{money0(cash)}</div>
            <p className="muted small">Comptes courants et épargne</p>
          </>
        );
      case "debts":
        return (
          <ul className="list">
            {accounts.filter((a) => isLiability(a.kind)).map((a) => (
              <li key={a.id}><span>{a.institution} {a.name}</span><b>{money0(a.balance)}</b></li>
            ))}
          </ul>
        );
      case "spending":
        return (
          <>
            <div className="big">{money0(monthlySpending.at(-1) ?? 0)}<span className={`delta ${spendDelta > 0 ? "up" : "down"}`}>{pct(spendDelta)}</span></div>
            <Bars labels={months} values={monthlySpending} compare={monthlyIncome} />
            <BarLabels labels={months} />
            <p className="muted small">Trait fin : revenus du mois. Barre bleue : mois en cours.</p>
          </>
        );
      case "categories":
        return (
          <ul className="hbars">
            {categories.map((c) => (
              <li key={c.name}>
                <span className="hb-name">{c.name}</span>
                <span className="hb-track"><span style={{ width: `${(c.amount / maxCat) * 100}%` }} /></span>
                <span className="hb-val">{money0(c.amount)}</span>
                <Spark values={c.history} />
              </li>
            ))}
          </ul>
        );
      case "subs":
        return (
          <>
            <div className="big">{money(subsMonthly)}<span className="muted small"> / mois</span></div>
            <p className="small">{toCancel.length} à revoir ou à annuler, soit {money(toCancel.reduce((s, x) => s + monthlyCost(x), 0))} / mois.</p>
            <button className="link" onClick={() => go("subs")}>Voir les abonnements →</button>
          </>
        );
      case "goal": {
        const g = goals[0];
        if (!g) return <p className="muted small">Aucun objectif. <button className="link" onClick={() => go("settings")}>En ajouter un dans Réglages →</button></p>;
        return (
          <>
            <div className="row-between"><b>{g.name}</b><span className="muted small">d'ici {g.deadline}</span></div>
            <Progress value={g.current / g.target} />
            <p className="small">{money0(g.current)} sur {money0(g.target)}</p>
            <button className="link" onClick={() => go("goals")}>Voir les objectifs →</button>
          </>
        );
      }
    }
    return null;
  };

  const visible = useMemo(() => state.order.filter((t) => editing || !state.hidden.includes(t.id)), [state, editing]);

  if (!demo && loaded && !hasData) {
    return (
      <div className="page">
        <header className="page-head"><div><h1>Accueil</h1></div></header>
        <Empty title="Ton tableau de bord est vide" action={<button className="btn primary" onClick={() => go("txns")}>Importer mes relevés</button>}>
          Importe tes relevés (un dossier entier de PDF, CSV ou OFX) : ils sont lus sur ton PC, sans IA. Tes comptes, tes dépenses et tes abonnements apparaîtront ici.
        </Empty>
      </div>
    );
  }

  const updatedLabel = demo
    ? "Mis à jour le 2 novembre 2026 · 8 comptes"
    : `${dash?.last_date ? `Dernière transaction le ${dash.last_date}` : "Aucune transaction"} · ${accounts.length} compte${accounts.length > 1 ? "s" : ""}`;

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Accueil</h1>
          <p className="muted">{updatedLabel}</p>
        </div>
        <div className="actions">
          <button className="btn" onClick={() => setEditing(!editing)}>{editing ? "Terminé" : "Personnaliser"}</button>
          <button className="btn primary" onClick={() => go(demo ? "statements" : "txns")}>Mettre à jour mes comptes</button>
        </div>
      </header>

      {demo && (
        <div className="banner">
          <div>
            <b>Relevés de novembre disponibles.</b> 3 banques à mettre à jour. Tu te connectes, l'app télécharge les relevés.
          </div>
          <button className="btn small" onClick={() => go("statements")}>Commencer</button>
        </div>
      )}

      <div className="ask">
        <input value={ask} onChange={(e) => setAsk(e.target.value)} onKeyDown={(e) => e.key === "Enter" && askView()} placeholder="Demande une vue, ex. « mes dépenses de restaurant sur 6 mois »" aria-label="Demander une vue" />
        <button className="btn" onClick={askView}>Afficher</button>
      </div>
      {askMsg && <p className="muted small ask-msg">{askMsg}</p>}

      <div className="tiles">
        {visible.map((t, i) => (
          <section key={t.id} className={`tile ${state.hidden.includes(t.id) ? "hidden" : ""} ${t.id === "categories" || t.id === "spending" ? "span2" : ""}`}>
            <div className="tile-head">
              <h2>{t.title}</h2>
              {editing && (
                <div className="tile-tools">
                  <button aria-label="Monter" onClick={() => move(i, -1)}>↑</button>
                  <button aria-label="Descendre" onClick={() => move(i, 1)}>↓</button>
                  <button onClick={() => toggle(t.id)}>{state.hidden.includes(t.id) ? "Afficher" : "Masquer"}</button>
                  {t.custom && <button onClick={() => remove(t.id)}>Retirer</button>}
                </div>
              )}
            </div>
            {body(t)}
          </section>
        ))}
      </div>
    </div>
  );
}
