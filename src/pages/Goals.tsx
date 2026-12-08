import { useMemo, useState } from "react";
import { Progress, Projection } from "../components/Charts";
import { monthlyCost, type Subscription } from "../data/mock";
import { useData } from "../lib/data";
import Empty from "../components/Empty";
import { money0 } from "../lib/format";

const labels = ["déc.", "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];

export default function Goals({ subs }: { subs: Subscription[] }) {
  const [cancelSubs, setCancelSubs] = useState(true);
  const [lessResto, setLessResto] = useState(false);
  const [raise, setRaise] = useState(false);
  const { demo, hasData, categories, goals, monthlyIncome, monthlySpending } = useData();

  const baseNet = (monthlyIncome.at(-1) ?? 0) - (monthlySpending.at(-1) ?? 0);
  const subsGain = subs.filter((s) => s.status !== "keep").reduce((s, x) => s + monthlyCost(x), 0);
  const resto = (categories.find((c) => c.name === "Restaurants")?.amount ?? 0) * 0.3;
  const extra = (cancelSubs ? subsGain : 0) + (lessResto ? resto : 0) + (raise ? 100 : 0);
  const start = demo ? 3250 : (goals[0]?.current ?? 0);
  const base = useMemo(() => labels.map((_, i) => start + baseNet * i), [baseNet]);
  const scen = useMemo(() => labels.map((_, i) => start + (baseNet + extra) * i), [baseNet, extra]);
  const goal = goals[0];
  const monthsTo = (net: number) => (net <= 0 || !goal ? Infinity : Math.ceil((goal.target - start) / net));

  if (!demo && (!goal || !hasData)) {
    return (
      <div className="page">
        <header className="page-head"><div><h1>Objectifs</h1></div></header>
        <Empty title={goal ? "Il manque tes transactions" : "Aucun objectif pour l'instant"}>
          {goal
            ? "Importe tes relevés dans Transactions : l'app calculera ce qu'il te reste chaque mois et quand tu atteindras tes objectifs."
            : "Ajoute tes objectifs dans Réglages, section « Ta situation ». Les projections se calculent ensuite avec tes vraies transactions."}
        </Empty>
      </div>
    );
  }

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Objectifs</h1>
          <p className="muted">Les calculs sont faits par l'app. L'IA peut expliquer et proposer, sans voir tes comptes.</p>
        </div>
        <div className="actions"><button className="btn">Nouvel objectif</button></div>
      </header>
      <div className="goal-grid">
        {goals.map((g) => (
          <section key={g.id} className="tile">
            <div className="row-between"><h2>{g.name}</h2><span className="muted small">d'ici {g.deadline}</span></div>
            <Progress value={g.current / g.target} />
            <p className="small">{money0(g.current)} sur {money0(g.target)}</p>
          </section>
        ))}
      </div>
      <section className="tile">
        <div className="row-between">
          <h2>Épargne projetée sur 12 mois</h2>
          <span className="legend"><i className="l-base" /> tendance actuelle <i className="l-scen" /> avec tes choix</span>
        </div>
        <Projection base={base} scenario={scen} labels={labels} />
        <div className="scenarios">
          <label><input type="checkbox" checked={cancelSubs} onChange={(e) => setCancelSubs(e.target.checked)} /> Couper les abonnements à revoir ou à annuler <b>+{money0(subsGain)}/mois</b></label>
          <label><input type="checkbox" checked={lessResto} onChange={(e) => setLessResto(e.target.checked)} /> Réduire les restaurants de 30 % <b>+{money0(resto)}/mois</b></label>
          <label><input type="checkbox" checked={raise} onChange={(e) => setRaise(e.target.checked)} /> Hausse de loyer perçu de 100 $ <b>+100 $/mois</b></label>
        </div>
        <p className="small">
          Fonds d'urgence atteint en <b>{monthsTo(baseNet + extra)} mois</b> avec tes choix, contre {monthsTo(baseNet)} mois sans changement.
        </p>
      </section>
    </div>
  );
}
