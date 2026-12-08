import { useEffect, useState } from "react";
import { categories, goals, monthlyCost, monthlyIncome, monthlySpending, type SubStatus, type Subscription, type Txn } from "../data/mock";
import { inTauri, redactPreview } from "../lib/api";
import Empty from "../components/Empty";
import { redact, type Redacted, type Term } from "../lib/redact";
import { categorize } from "../lib/categorize";
import { suggestCategory } from "../lib/ai-mock";
import type { Brain } from "../App";

interface Msg { role: "user" | "ai"; text: string }
interface Action { id: number; text: string; undo: () => void }

const SAMPLE = `Relevé Visa 4539 1488 0343 6467 — Jean Exemple, 12 rue des Pins, Montréal H0H 0H0
NAS 046 454 286 · jean.exemple@courriel.ca · (514) 555-0199
2026-11-03 NETFLIX.COM            -16,99 $
2026-11-05 Virement de Marie Exemple  +450,00 $ réf. 81234-5678901`;

type Props = {
  subs: Subscription[]; setStatus: (id: string, s: SubStatus) => void; brain: Brain; terms: Term[];
  txns: Txn[]; setTxns: (f: (t: Txn[]) => Txn[]) => void; allowWrites: boolean; setAllowWrites: (v: boolean) => void;
};

export default function Assistant(props: Props) {
  if (!inTauri) return <AssistantDemo {...props} />;
  return (
    <div className="page">
      <header className="page-head"><div><h1>Assistant</h1></div></header>
      <Empty title="Le cerveau arrive dans la prochaine version">
        Bientôt, tu pourras choisir Ollama ou Claude et lui poser tes questions. Il ne verra que des totaux et des libellés caviardés, jamais tes relevés. Ses consignes sont déjà visibles dans Réglages, section « Ta situation ».
      </Empty>
    </div>
  );
}

function AssistantDemo({ subs, setStatus, brain, terms, txns, setTxns, allowWrites, setAllowWrites }: Props) {
  const [actions, setActions] = useState<Action[]>([]);
  const log = (text: string, undo: () => void) => setActions((a) => [{ id: Date.now() + Math.random(), text, undo }, ...a]);
  const [msgs, setMsgs] = useState<Msg[]>([
    { role: "ai", text: "Bonjour. Je ne vois jamais tes relevés : l'app me donne seulement des totaux et des étiquettes. Pose ta question." },
  ]);
  const [q, setQ] = useState("");
  const [payload, setPayload] = useState("");
  const [sample, setSample] = useState(SAMPLE);
  const [out, setOut] = useState<Redacted | null>(null);

  useEffect(() => {
    redactPreview(sample, terms).then(setOut);
  }, [sample, terms]);

  const remote = brain.provider !== "ollama-local";

  // Ce qui part vers le cerveau : des agrégats calculés localement, jamais de lignes brutes.
  const buildPayload = (question: string) => {
    const toCut = subs.filter((s) => s.status !== "keep");
    return [
      `QUESTION: ${question}`,
      `REVENUS_MOIS: ${monthlyIncome.at(-1)} CAD`,
      `DEPENSES_MOIS: ${monthlySpending.at(-1)} CAD`,
      `CATEGORIES: ${categories.map((c) => `${c.name}=${c.amount}`).join("; ")}`,
      `ABONNEMENTS_A_REVOIR: ${toCut.map((s) => `SERVICE_${s.id.toUpperCase()}=${monthlyCost(s).toFixed(2)}/mois`).join("; ")}`,
      `OBJECTIF: fonds_urgence cible=${goals[0].target} actuel=${goals[0].current}`,
    ].join("\n");
  };

  const send = (question = q) => {
    if (!question.trim()) return;
    const p = buildPayload(question);
    setPayload(p);
    const toCut = subs.filter((s) => s.status !== "keep");
    const gain = toCut.reduce((s, x) => s + monthlyCost(x), 0);
    const answer =
      `D'après tes totaux : tu dépenses ${monthlySpending.at(-1)} $ pour ${monthlyIncome.at(-1)} $ de revenus, soit environ ${monthlyIncome.at(-1)! - monthlySpending.at(-1)!} $ d'épargne par mois. ` +
      `Couper ${toCut.map((s) => s.name).join(", ")} libère ${gain.toFixed(0)} $ par mois. ` +
      `Avec ça, ton fonds d'urgence passe de ${goals[0].current} $ à ${goals[0].target} $ en environ ${Math.ceil((goals[0].target - goals[0].current) / (monthlyIncome.at(-1)! - monthlySpending.at(-1)! + gain))} mois. ` +
      `(Réponse de démonstration. Les noms réels ont été remis par l'app, sur ton PC.)`;
    setMsgs((m) => [...m, { role: "user", text: question }, { role: "ai", text: answer }]);
    setQ("");
  };

  // Le cerveau met à jour l'app : uniquement le classement, journalisé, annulable.
  const classify = () => {
    const todo = txns.filter((t) => !t.category);
    const rows = todo.map((t, i) => `T${i + 1} | ${t.date} | ${t.amount.toFixed(2)} | ${redact(t.raw, terms).text}`);
    setPayload(`OUTIL: list_transactions(uncategorized_only=true)\n${rows.join("\n") || "(aucune)"}`);
    if (!todo.length) {
      setMsgs((m) => [...m, { role: "ai", text: "Toutes tes transactions sont déjà classées." }]);
      return;
    }
    if (!allowWrites) {
      setMsgs((m) => [...m, { role: "ai", text: `J'ai ${todo.length} propositions de catégories, mais les mises à jour par le cerveau sont désactivées. Active-les pour que je les applique.` }]);
      return;
    }
    const before = new Map(todo.map((t) => [t.id, t]));
    setTxns((list) => list.map((t) => {
      if (t.category) return t;
      const local = categorize(t.raw, t.amount, []);
      return local ? { ...t, category: local.category, source: "règle" } : { ...t, category: suggestCategory(redact(t.raw, terms).text, t.amount), source: "IA" };
    }));
    log(`Classé ${todo.length} transactions (règles locales, puis IA pour le reste)`, () =>
      setTxns((list) => list.map((t) => (before.has(t.id) ? before.get(t.id)! : t))));
    setMsgs((m) => [...m, { role: "user", text: "Classe mes transactions non classées." }, { role: "ai", text: `C'est fait : ${todo.length} transactions classées. Les règles locales passent d'abord ; je n'ai vu que les marchands caviardés pour le reste. Tu peux annuler dans le journal à droite.` }]);
  };

  const reviewSubs = () => {
    const targets = subs.filter((s) => s.status === "keep" && /mois/.test(s.lastUse) && !/ce mois/.test(s.lastUse));
    setPayload(`OUTIL: list_recurring()\n${subs.map((s) => `SERVICE_${s.id.toUpperCase()} | ${monthlyCost(s).toFixed(2)}/mois | dernière utilisation: ${s.lastUse}`).join("\n")}`);
    if (!allowWrites || !targets.length) {
      setMsgs((m) => [...m, { role: "ai", text: targets.length ? "Mises à jour désactivées : je ne change rien." : "Rien à signaler : tes abonnements gardés sont utilisés." }]);
      return;
    }
    targets.forEach((t) => setStatus(t.id, "review"));
    setMsgs((m) => [...m, { role: "user", text: "Repère les abonnements inutilisés." }, { role: "ai", text: `J'ai marqué « à revoir » : ${targets.map((t) => t.name).join(", ")}. Pas utilisés depuis plusieurs mois. Tu peux annuler à droite.` }]);
    log(`Marqué ${targets.length} abonnement(s) « à revoir »`, () => targets.forEach((t) => setStatus(t.id, "keep")));
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Assistant</h1>
          <p className="muted">Cerveau : <b>{brain.label}</b> · {remote ? "service externe, seul le texte caviardé part" : "sur ton PC, rien ne sort"}</p>
        </div>
      </header>
      <div className="split">
        <section className="panel chat">
          <div className="msgs">
            {msgs.map((m, i) => <div key={i} className={`msg ${m.role}`}>{m.text}</div>)}
          </div>
          <div className="suggest">
            <button onClick={() => send("Quels abonnements devrais-je couper ?")}>Quels abonnements couper ?</button>
            <button onClick={() => send("Comment atteindre mon fonds d'urgence plus vite ?")}>Atteindre mon fonds d'urgence</button>
            <button onClick={classify}>Classe mes transactions</button>
            <button onClick={reviewSubs}>Repère les abonnements inutilisés</button>
          </div>
          <div className="ask">
            <input value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === "Enter" && send()} placeholder="Pose une question sur tes finances" aria-label="Question" />
            <button className="btn primary" onClick={() => send()}>Envoyer</button>
          </div>
        </section>
        <section className="panel">
          <h2>Mises à jour par le cerveau</h2>
          <label className="toggle"><input type="checkbox" checked={allowWrites} onChange={(e) => setAllowWrites(e.target.checked)} /> <span>Autoriser le cerveau à mettre à jour l'app (catégories, statuts d'abonnements, règles). Jamais d'argent déplacé.</span></label>
          {actions.length === 0 ? <p className="muted small">Aucune mise à jour pour l'instant.</p> : (
            <ul className="terms">
              {actions.map((a) => (
                <li key={a.id}>{a.text}<button className="link" onClick={() => { a.undo(); setActions((x) => x.filter((y) => y.id !== a.id)); }}>Annuler</button></li>
              ))}
            </ul>
          )}
          <h2 className="mt">Envoyé à l'IA</h2>
          <p className="muted small">Le texte exact transmis au cerveau. Il est aussi gardé dans le journal.</p>
          <pre className="payload">{payload || "Rien n'a encore été envoyé."}</pre>
          <h2 className="mt">Testeur de caviardage</h2>
          <p className="muted small">Colle un extrait de relevé : voici ce qu'il deviendrait avant tout envoi.</p>
          <textarea value={sample} onChange={(e) => setSample(e.target.value)} rows={5} aria-label="Texte à caviarder" />
          <pre className="payload redacted">{out?.text}</pre>
          <p className="muted small">{out?.findings.length ?? 0} éléments masqués. Ajoute ton nom et tes adresses dans Réglages › Confidentialité pour qu'ils soient toujours masqués.</p>
        </section>
      </div>
    </div>
  );
}
