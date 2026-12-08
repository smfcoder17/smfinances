import { useCallback, useEffect, useState } from "react";
import { desktop, inTauri, type OllamaModel } from "../lib/api";
import type { Term } from "../lib/redact";
import type { Brain, Provider } from "../App";
import ProfilePanel from "../components/ProfilePanel";

const OLLAMA_MODELS = ["qwen3:8b", "llama3.2:3b", "mistral-small", "gemma3:12b"];
const CLAUDE_MODELS = [
  { id: "claude-opus-5-5", label: "Claude Opus 5.5 (le plus capable)" },
  { id: "claude-sonnet-5-5", label: "Claude Sonnet 5.5 (équilibré)" },
  { id: "claude-haiku-5-5", label: "Claude Haiku 5.5 (rapide, économique)" },
];

const MCP_CONFIG = `{
  "mcpServers": {
    "smfinances": {
      "command": "smfinances",
      "args": ["--mcp", "--read-only"]
    }
  }
}`;

export default function Settings({ brain, setBrain, terms, setTerms }: {
  brain: Brain; setBrain: (b: Brain) => void; terms: Term[]; setTerms: (t: Term[]) => void;
}) {
  const [newTerm, setNewTerm] = useState("");
  const [kind, setKind] = useState<Term["kind"]>("person");
  const [strict, setStrict] = useState(brain.provider === "ollama-local");
  const [copied, setCopied] = useState(false);
  const [ollamaUrl, setOllamaUrl] = useState(() => localStorage.getItem("ollama-url") ?? "http://localhost:11434");
  const [models, setModels] = useState<OllamaModel[] | null>(inTauri ? null : OLLAMA_MODELS.map((name) => ({ name, size: 0 })));
  const [ollamaErr, setOllamaErr] = useState("");
  const isOllama = brain.provider === "ollama-local" || brain.provider === "ollama-cloud";

  // La liste vient de ton Ollama (/api/tags) : ce sont les modèles réellement installés.
  const refreshModels = useCallback(async () => {
    if (!inTauri) return;
    setOllamaErr("");
    localStorage.setItem("ollama-url", ollamaUrl);
    try {
      setModels(await desktop.ollamaModels(ollamaUrl));
    } catch (e) {
      setModels([]);
      setOllamaErr(String(e));
    }
  }, [ollamaUrl]);
  useEffect(() => { if (isOllama) refreshModels(); }, [isOllama]); // eslint-disable-line react-hooks/exhaustive-deps
  const isCloud = (m: OllamaModel) => !!m.remote_host || /cloud/i.test(m.name);
  const shown = (models ?? []).filter((m) => (brain.provider === "ollama-cloud") === isCloud(m));

  const choose = (provider: Provider) => {
    if (provider !== "ollama-local" && strict) return;
    const model = provider.startsWith("ollama") ? "" : provider === "claude-api" ? CLAUDE_MODELS[1].id : "";
    const label = {
      "ollama-local": "Ollama local · choisis un modèle",
      "ollama-cloud": "Ollama Cloud · choisis un modèle",
      "claude-api": `Claude API · ${model}`,
      "claude-desktop": "Claude Desktop (ton abonnement)",
    }[provider];
    setBrain({ provider, model, label });
  };
  const setModel = (model: string) => {
    const name = brain.provider === "claude-api" ? CLAUDE_MODELS.find((m) => m.id === model)?.label.split(" (")[0] : model;
    const prefix = { "ollama-local": "Ollama local", "ollama-cloud": "Ollama Cloud", "claude-api": "Claude API", "claude-desktop": "Claude Desktop" }[brain.provider];
    setBrain({ ...brain, model, label: `${prefix} · ${name}` });
  };

  const option = (p: Provider, title: string, desc: string, external: boolean) => (
    <label className={`option ${brain.provider === p ? "on" : ""} ${external && strict ? "disabled" : ""}`}>
      <input type="radio" name="brain" checked={brain.provider === p} disabled={external && strict} onChange={() => choose(p)} />
      <div>
        <b>{title}</b> {external ? <span className="chip warn">externe</span> : <span className="chip ok">local</span>}
        <div className="muted small">{desc}</div>
      </div>
    </label>
  );

  return (
    <div className="page">
      <header className="page-head"><div><h1>Réglages</h1></div></header>

      <section className="panel">
        <h2>Cerveau</h2>
        <label className="toggle">
          <input type="checkbox" checked={strict} onChange={(e) => { setStrict(e.target.checked); if (e.target.checked) choose("ollama-local"); }} />
          <span><b>Mode local strict</b> : seul un modèle sur ton PC peut être utilisé.</span>
        </label>
        <div className="options">
          {option("ollama-local", "Ollama sur ton PC", "Aucune donnée ne quitte ton ordinateur.", false)}
          {option("ollama-cloud", "Ollama Cloud", "Les modèles « cloud » de ton Ollama (connecté à ton compte Ollama). Reçoivent le texte caviardé.", true)}
          {option("claude-api", "Claude par clé API", "Ta propre clé Anthropic, facturée à ton compte. Reçoit le texte caviardé.", true)}
          {option("claude-desktop", "Claude Desktop avec ton abonnement", "Claude Desktop se branche aux outils de l'app (MCP) : lit les données anonymisées, met à jour le classement. Méthode permise par Anthropic.", true)}
        </div>
        {(brain.provider === "ollama-local" || brain.provider === "ollama-cloud") && (
          <>
            <div className="field">
              <label>Adresse d'Ollama</label>
              <input value={ollamaUrl} onChange={(e) => setOllamaUrl(e.target.value)} />
              <button className="btn small" onClick={refreshModels}>Actualiser la liste</button>
            </div>
            <div className="field">
              <label>Modèle</label>
              <select value={brain.model} onChange={(e) => setModel(e.target.value)} disabled={!shown.length}>
                <option value="" disabled>{models === null ? "Lecture de tes modèles…" : shown.length ? "Choisis un modèle" : "Aucun modèle trouvé"}</option>
                {shown.map((m) => (
                  <option key={m.name} value={m.name}>
                    {m.name}{m.details?.parameter_size ? ` · ${m.details.parameter_size}` : ""}{m.size ? ` · ${(m.size / 1e9).toFixed(1)} Go` : ""}
                  </option>
                ))}
              </select>
            </div>
            {ollamaErr && <p className="small warn-text">{ollamaErr}. Vérifie qu'Ollama est lancé.</p>}
            {models && !ollamaErr && (
              <p className="muted small">{models.length} modèle(s) installé(s) dans ton Ollama{brain.provider === "ollama-cloud" ? ", dont " + shown.length + " « cloud »" : ""}.</p>
            )}
            {!inTauri && <p className="muted small">Démo web : noms d'exemple. L'app de bureau lit les modèles réellement installés.</p>}
          </>
        )}
        {brain.provider === "claude-api" && (
          <div className="field">
            <label>Modèle Claude</label>
            <select value={brain.model} onChange={(e) => setModel(e.target.value)}>
              {CLAUDE_MODELS.map((m) => <option key={m.id} value={m.id}>{m.label}</option>)}
            </select>
            <input type="password" placeholder="Clé API Anthropic (gardée dans le trousseau du système)" />
          </div>
        )}
        {brain.provider === "claude-desktop" && inTauri && <p className="muted small">Le serveur MCP de l'app arrive dans une prochaine version.</p>}
        {brain.provider === "claude-desktop" && !inTauri && (
          <div className="field col">
            <p className="small">Dans Claude Desktop, ouvre Réglages › Développeur › Modifier la config, et ajoute :</p>
            <pre className="payload">{MCP_CONFIG}</pre>
            <button className="btn small" onClick={() => { navigator.clipboard?.writeText(MCP_CONFIG); setCopied(true); }}>{copied ? "Copié" : "Copier"}</button>
          </div>
        )}
      </section>

      <section className="panel">
        <h2>Confidentialité</h2>
        <p className="muted small">Ces termes sont toujours masqués avant tout envoi, en plus des numéros de carte, NAS, comptes, courriels, téléphones et codes postaux.</p>
        <ul className="terms">
          {terms.map((t, i) => (
            <li key={i}>
              <span className="chip">{t.kind === "person" ? "personne" : t.kind === "address" ? "adresse" : "autre"}</span> {t.value}
              <button className="link" onClick={() => setTerms(terms.filter((_, j) => j !== i))}>retirer</button>
            </li>
          ))}
        </ul>
        <div className="field">
          <input value={newTerm} onChange={(e) => setNewTerm(e.target.value)} placeholder="Ton nom, un proche, une adresse…" />
          <select value={kind} onChange={(e) => setKind(e.target.value as Term["kind"])}>
            <option value="person">Personne</option>
            <option value="address">Adresse</option>
            <option value="other">Autre</option>
          </select>
          <button className="btn small" onClick={() => { if (newTerm.trim()) { setTerms([...terms, { value: newTerm.trim(), kind }]); setNewTerm(""); } }}>Ajouter</button>
        </div>
        <label className="toggle"><input type="checkbox" checked readOnly /> <span>Aperçu « Envoyé à l'IA » et journal des envois (toujours actifs)</span></label>
      </section>

      <section className="panel">
        <h2>Courriels (abonnements) {inTauri && <span className="chip">bientôt</span>}</h2>
        <p className="muted small">Lecture seule par IMAP, avec un mot de passe d'application. Seuls les reçus et avis de renouvellement sont lus, sur ton PC.</p>
        {!inTauri && (
          <div className="field">
            <input placeholder="Adresse courriel" />
            <input type="password" placeholder="Mot de passe d'application" />
            <button className="btn small">Tester</button>
          </div>
        )}
      </section>

      <ProfilePanel />

      <section className="panel">
        <h2>Données</h2>
        <p className="muted small">Coffre chiffré (AES-256), clé dans le trousseau du système. Sauvegarde, journal des envois et effacement : {inTauri ? "bientôt." : "démo."}</p>
        {!inTauri && (
          <div className="field">
            <button className="btn small">Sauvegarde chiffrée</button>
            <button className="btn small">Voir le journal des envois</button>
            <button className="btn small danger">Tout effacer</button>
          </div>
        )}
      </section>
    </div>
  );
}
