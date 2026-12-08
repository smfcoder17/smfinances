import Empty from "../components/Empty";
import { monthlyCost, type SubStatus, type Subscription } from "../data/mock";
import { money } from "../lib/format";

const statusLabel: Record<SubStatus, string> = { keep: "Garder", review: "À revoir", cancel: "À annuler" };

export default function Subscriptions({ subs, setStatus }: { subs: Subscription[]; setStatus: (id: string, s: SubStatus) => void }) {
  const total = subs.reduce((s, x) => s + monthlyCost(x), 0);
  const savings = subs.filter((s) => s.status === "cancel").reduce((s, x) => s + monthlyCost(x), 0);
  const review = subs.filter((s) => s.status === "review").reduce((s, x) => s + monthlyCost(x), 0);
  const sorted = [...subs].sort((a, b) => monthlyCost(b) - monthlyCost(a));
  if (!subs.length) {
    return (
      <div className="page">
        <header className="page-head"><div><h1>Abonnements</h1></div></header>
        <Empty title="Aucun abonnement détecté pour l'instant">
          Après l'import de tes relevés, l'app repère seule les paiements qui reviennent chaque semaine, chaque mois ou chaque année, sans IA. Il faut au moins trois paiements d'un même marchand (deux pour un abonnement annuel).
        </Empty>
      </div>
    );
  }
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Abonnements</h1>
          <p className="muted">Trouvés dans tes transactions et tes courriels de reçus, sur ton PC, sans IA.</p>
        </div>
      </header>
      <div className="kpis">
        <div><span className="muted small">Total</span><b>{money(total)} / mois</b><span className="muted small">{money(total * 12)} par an</span></div>
        <div><span className="muted small">À annuler</span><b className="accent-text">{money(savings)} / mois</b><span className="muted small">{money(savings * 12)} économisés par an</span></div>
        <div><span className="muted small">À revoir</span><b>{money(review)} / mois</b><span className="muted small">à décider</span></div>
      </div>
      <table className="table subs">
        <thead>
          <tr><th>Service</th><th className="num">Coût / mois</th><th>Fréquence</th><th>Trouvé dans</th><th>Dernière utilisation</th><th>Décision</th></tr>
        </thead>
        <tbody>
          {sorted.map((s) => (
            <tr key={s.id} className={s.status}>
              <td><b>{s.name}</b><div className="muted small">{s.account}{s.hint ? ` · ${s.hint}` : ""}</div></td>
              <td className="num">{money(monthlyCost(s))}</td>
              <td>{s.cadence === "annuel" ? `annuel (${money(s.amount)})` : "mensuel"}</td>
              <td className="small">{s.source}</td>
              <td className="small">{s.lastUse}</td>
              <td>
                <div className="seg" role="group" aria-label={`Décision pour ${s.name}`}>
                  {(Object.keys(statusLabel) as SubStatus[]).map((k) => (
                    <button key={k} className={s.status === k ? `on ${k}` : ""} onClick={() => setStatus(s.id, k)}>{statusLabel[k]}</button>
                  ))}
                </div>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="muted small">Les suggestions « à revoir » viennent de règles locales : pas utilisé depuis 3 mois, doublon possible, hausse de prix. L'IA peut les compléter si tu l'actives, en ne recevant que « service, montant, fréquence ».</p>
    </div>
  );
}
