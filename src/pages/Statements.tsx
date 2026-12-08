import { useEffect, useState } from "react";
import { banks } from "../data/mock";
import { inTauri } from "../lib/api";
import Empty from "../components/Empty";
import type { Page } from "../App";

type Phase = "idle" | "opening" | "login" | "running" | "done";
const STEPS = [
  "Aller à la page Relevés et documents",
  "Choisir la période : novembre 2026",
  "Télécharger le relevé de chaque compte",
  "Lire les fichiers sur ton PC, sans IA",
  "Ranger les transactions dans le coffre chiffré",
];

export default function Statements({ go }: { go: (p: Page) => void }) {
  if (!inTauri) return <StatementsDemo />;
  return (
    <div className="page">
      <header className="page-head"><div><h1>Relevés</h1></div></header>
      <Empty title="Téléchargement automatique : bientôt" action={<button className="btn primary" onClick={() => go("txns")}>Importer mes relevés</button>}>
        Bientôt, tu te connecteras toi-même à ta banque dans l'app, puis elle téléchargera les relevés de la période. En attendant, télécharge tes relevés PDF depuis le site de ta banque et importe le dossier dans Transactions.
      </Empty>
    </div>
  );
}

function StatementsDemo() {
  const [current, setCurrent] = useState<string | null>(null);
  const [phase, setPhase] = useState<Phase>("idle");
  const [step, setStep] = useState(0);
  const [done, setDone] = useState<string[]>([]);
  const bank = banks.find((b) => b.id === current);

  useEffect(() => {
    if (phase === "opening") {
      const t = setTimeout(() => setPhase("login"), 900);
      return () => clearTimeout(t);
    }
    if (phase === "running") {
      if (step >= STEPS.length) {
        setPhase("done");
        setDone((d) => [...d, current!]);
        return;
      }
      const t = setTimeout(() => setStep((s) => s + 1), 800);
      return () => clearTimeout(t);
    }
  }, [phase, step, current]);

  const start = (id: string) => { setCurrent(id); setStep(0); setPhase("opening"); };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Mise à jour des relevés</h1>
          <p className="muted">Tu te connectes toi-même. L'app télécharge ensuite les relevés de la période, en lecture seule.</p>
        </div>
        <div className="actions"><span className="chip">Période : novembre 2026</span></div>
      </header>

      <div className="split">
        <section className="panel">
          <h2>Tes banques</h2>
          <ul className="bank-list">
            {banks.map((b) => (
              <li key={b.id} className={b.id === current ? "active" : ""}>
                <div>
                  <b>{b.name}</b>
                  <div className="muted small">{b.accounts} compte{b.accounts > 1 ? "s" : ""} · dernier relevé : {done.includes(b.id) ? "novembre 2026" : b.lastStatement}</div>
                  <div className="small">{b.recipe === "prête" ? "Recette prête" : <span className="warn">Recette à vérifier : le site a changé</span>}</div>
                </div>
                {done.includes(b.id) ? <span className="chip ok">À jour</span> : (
                  <button className="btn small" disabled={phase !== "idle" && phase !== "done"} onClick={() => start(b.id)}>Mettre à jour</button>
                )}
              </li>
            ))}
          </ul>
          <div className="note">
            <b>Garde-fous de la recette</b>
            <ul>
              <li>HTTPS et domaines de la banque seulement</li>
              <li>Aucun clic sur « virement », « payer », « envoyer », « supprimer »</li>
              <li>Pas de saisie de texte : ton mot de passe n'est jamais lu</li>
              <li>Profil du navigateur effacé à la fin</li>
            </ul>
          </div>
        </section>

        <section className="panel browser">
          {!bank || phase === "idle" ? (
            <div className="empty">Choisis une banque pour ouvrir le navigateur intégré.</div>
          ) : (
            <>
              <div className="browser-bar">
                <span className="lock">🔒</span>
                <span className="url">https://www.{bank.domain}/{phase === "login" || phase === "opening" ? "connexion" : "releves"}</span>
                <span className="chip">Chromium intégré · profil temporaire</span>
              </div>
              <div className="browser-body">
                {phase === "opening" && <p className="muted">Ouverture de {bank.name}…</p>}
                {phase === "login" && (
                  <div className="login-mock">
                    <p><b>Connecte-toi à {bank.name} dans cette fenêtre.</b></p>
                    <p className="muted small">Tape ton identifiant, ton mot de passe et ton code de sécurité comme d'habitude. L'app attend de voir ton tableau de bord, sans rien lire de ce que tu tapes.</p>
                    <div className="fake-input">Identifiant</div>
                    <div className="fake-input">Mot de passe</div>
                    <button className="btn primary" onClick={() => setPhase("running")}>Simuler : je suis connecté</button>
                  </div>
                )}
                {(phase === "running" || phase === "done") && (
                  <ol className="steps">
                    {STEPS.map((s, i) => (
                      <li key={s} className={i < step ? "ok" : i === step && phase === "running" ? "now" : ""}>
                        <span className="mark">{i < step ? "✓" : i === step && phase === "running" ? "…" : "○"}</span>{s}
                      </li>
                    ))}
                  </ol>
                )}
                {phase === "done" && (
                  <div className="result">
                    <b>{bank.accounts} relevés téléchargés, 142 transactions importées.</b>
                    <p className="muted small">Session fermée et profil effacé. 2 nouveaux paiements récurrents détectés.</p>
                  </div>
                )}
              </div>
            </>
          )}
        </section>
      </div>
    </div>
  );
}
