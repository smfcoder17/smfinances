import { isLiability, kindLabel, type AccountKind } from "../data/mock";
import { useAccounts } from "../lib/useData";
import { money } from "../lib/format";
import type { Page } from "../App";

const order: AccountKind[] = ["chequing", "savings", "credit_card", "mortgage", "investment"];

export default function Accounts({ go }: { go: (p: Page) => void }) {
  const { accounts, demo } = useAccounts();
  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Comptes</h1>
          <p className="muted">Soldes tirés de tes derniers relevés. Rien n'est relié en direct à ta banque.</p>
        </div>
        <div className="actions">
          <button className="btn" onClick={() => go("txns")}>Importer des fichiers</button>
          <button className="btn primary" onClick={() => go("statements")}>Mettre à jour</button>
        </div>
      </header>
      {!demo && accounts.length === 0 && (
        <p className="panel muted">Aucun compte pour l'instant. Importe tes relevés dans la page Transactions : chaque compte ou carte trouvé dans les PDF apparaîtra ici avec le solde de son dernier relevé.</p>
      )}
      {order.map((k) => {
        const list = accounts.filter((a) => a.kind === k);
        if (!list.length) return null;
        const total = list.reduce((s, a) => s + a.balance, 0);
        return (
          <section key={k} className="group">
            <div className="group-head">
              <h2>{kindLabel[k]}</h2>
              <b className={isLiability(k) ? "neg" : ""}>{isLiability(k) ? "−" : ""}{money(total)}</b>
            </div>
            <table className="table">
              <tbody>
                {list.map((a) => (
                  <tr key={a.id}>
                    <td><b>{a.institution}</b> {a.name}</td>
                    <td className="muted small">relevé du {new Date(a.updated + "T12:00").toLocaleDateString("fr-CA", { day: "numeric", month: "long" })}</td>
                    <td className={`num ${isLiability(k) ? "neg" : ""}`}>{isLiability(k) ? "−" : ""}{money(a.balance)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        );
      })}
      <button className="dropzone" onClick={() => go("txns")}>
        Importer des relevés (CSV, OFX, QFX ou PDF) : glisse-les dans la page Transactions. Ils sont lus sur ton PC, sans IA, puis rangés dans le coffre chiffré.
      </button>
    </div>
  );
}
