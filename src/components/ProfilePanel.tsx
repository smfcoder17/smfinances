import { useEffect, useState } from "react";
import { desktop, inTauri, type Goal, type Profile } from "../lib/api";

const DEFAULT: Profile = {
  country: "CA", region: "QC", age_range: "", household: "", dependents: 0, income_type: "salarié",
  homeowner: false, rental_income: false, employer_match: false, risk: "medium", goals: [], notes: "",
};

/** Ta situation : l'agent adapte ses conseils à ce profil. Il reste sur ton PC. */
export default function ProfilePanel() {
  const [p, setP] = useState<Profile>(DEFAULT);
  const [saved, setSaved] = useState("");
  const [text, setText] = useState<string | null>(null);

  useEffect(() => {
    if (inTauri) desktop.profile().then(setP).catch(() => {});
  }, []);

  const set = <K extends keyof Profile>(k: K, v: Profile[K]) => { setP({ ...p, [k]: v }); setSaved(""); };
  const setGoal = (i: number, g: Partial<Goal>) => set("goals", p.goals.map((x, j) => (j === i ? { ...x, ...g } : x)));
  const save = async () => {
    if (inTauri) await desktop.saveProfile(p);
    setSaved("Enregistré dans le coffre.");
  };
  const show = async () => setText(inTauri ? await desktop.instructions(p) : "Les consignes complètes s'affichent dans l'app de bureau.");

  return (
    <section className="panel">
      <h2>Ta situation</h2>
      <p className="muted small">L'agent combine les bonnes pratiques financières avec ce profil. Rien ici n'identifie ta personne : pas de nom, pas de numéro.</p>
      <div className="grid2">
        <label>Province<select value={p.region} onChange={(e) => set("region", e.target.value)}>
          {["QC", "ON", "BC", "AB", "MB", "SK", "NS", "NB", "NL", "PE"].map((r) => <option key={r}>{r}</option>)}
        </select></label>
        <label>Âge<select value={p.age_range} onChange={(e) => set("age_range", e.target.value)}>
          {["", "18-29", "30-39", "40-49", "50-59", "60+"].map((r) => <option key={r} value={r}>{r || "—"}</option>)}
        </select></label>
        <label>Ménage<select value={p.household} onChange={(e) => set("household", e.target.value)}>
          {["", "seul", "en couple"].map((r) => <option key={r} value={r}>{r || "—"}</option>)}
        </select></label>
        <label>Personnes à charge<input type="number" min={0} value={p.dependents} onChange={(e) => set("dependents", Number(e.target.value))} /></label>
        <label>Revenus<select value={p.income_type} onChange={(e) => set("income_type", e.target.value)}>
          {["salarié", "travailleur autonome", "mixte", "retraité"].map((r) => <option key={r}>{r}</option>)}
        </select></label>
        <label>Tolérance au risque<select value={p.risk} onChange={(e) => set("risk", e.target.value as Profile["risk"])}>
          <option value="low">Faible</option><option value="medium">Moyenne</option><option value="high">Élevée</option>
        </select></label>
      </div>
      <div className="field">
        <label className="toggle small"><input type="checkbox" checked={p.homeowner} onChange={(e) => set("homeowner", e.target.checked)} /> Propriétaire</label>
        <label className="toggle small"><input type="checkbox" checked={p.rental_income} onChange={(e) => set("rental_income", e.target.checked)} /> Revenus de location</label>
        <label className="toggle small"><input type="checkbox" checked={p.employer_match} onChange={(e) => set("employer_match", e.target.checked)} /> Cotisation de l'employeur</label>
      </div>
      <h3 className="small">Objectifs, par priorité</h3>
      {p.goals.map((g, i) => (
        <div className="field" key={i}>
          <input value={g.name} placeholder="Nom" onChange={(e) => setGoal(i, { name: e.target.value })} />
          <input type="number" min={0} value={g.target || ""} placeholder="Montant $" onChange={(e) => setGoal(i, { target: Math.max(0, Math.round(Number(e.target.value))) })} />
          <input value={g.deadline} placeholder="Échéance (ex. juin 2027)" onChange={(e) => setGoal(i, { deadline: e.target.value })} />
          <button className="link" onClick={() => set("goals", p.goals.filter((_, j) => j !== i))}>retirer</button>
        </div>
      ))}
      <button className="btn small" onClick={() => set("goals", [...p.goals, { name: "", target: 0, deadline: "", priority: p.goals.length + 1 }])}>Ajouter un objectif</button>
      <label className="block small">Notes pour l'agent<textarea rows={2} value={p.notes} onChange={(e) => set("notes", e.target.value)} placeholder="Ex. : je veux rembourser la carte avant d'épargner." /></label>
      <div className="field">
        <button className="btn primary small" onClick={save}>Enregistrer</button>
        <button className="btn small" onClick={show}>Voir les consignes de l'agent</button>
        {saved && <span className="muted small">{saved}</span>}
      </div>
      {text && <pre className="instructions">{text}</pre>}
    </section>
  );
}
