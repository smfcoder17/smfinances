// Pont vers le cœur Rust quand l'app tourne dans Tauri ; sinon, version web du prototype.
import { redact as redactWeb, type Redacted, type Term } from "./redact";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export async function redactPreview(text: string, terms: Term[]): Promise<Redacted> {
  if (inTauri) return call<Redacted>("redact_preview", { text, terms });
  return redactWeb(text, terms);
}

export interface FileReport {
  file: string;
  path: string;
  status: "ok" | "unchecked" | "mismatch" | "failed";
  account: string | null;
  transactions: number;
  new: number;
  message: string;
}
export interface ImportReport { files: FileReport[]; new_transactions: number; categorized: number }
export interface DesktopTxn { id: string; date: string; account: string; amount: number; raw: string; category: string | null }
export interface Rule { pattern: string; category: string }
export interface Dashboard {
  accounts: { id: string; name: string; institution: string; kind: string; balance: number }[];
  months: { month: string; income: number; spending: number }[];
  categories: { name: string; amount: number; history: number[] }[];
  recurring: { merchant: string; cadence: string; amount: number; monthly_cost: number; occurrences: number; last_date: string }[];
  uncategorized: number;
  transactions: number;
  last_date: string | null;
}
export interface OllamaModel { name: string; size: number; details?: { parameter_size?: string; family?: string } | null; remote_host?: string | null }
export interface Goal { name: string; target: number; deadline: string; priority: number }
export interface Profile {
  country: string; region: string; age_range: string; household: string; dependents: number;
  income_type: string; homeowner: boolean; rental_income: boolean; employer_match: boolean;
  risk: "low" | "medium" | "high"; goals: Goal[]; notes: string;
}

export const desktop = {
  status: () => call<{ open: boolean; error: string | null; pdf_reader: boolean }>("vault_status"),
  importPaths: (paths: string[]) => call<ImportReport>("import_paths", { paths }),
  transactions: () => call<DesktopTxn[]>("list_transactions"),
  setCategory: (id: string, category: string, learn: boolean) => call<Rule | null>("set_category", { id, category, learn }),
  autoCategorize: () => call<number>("auto_categorize"),
  rules: () => call<Rule[]>("list_rules"),
  deleteRule: (pattern: string) => call<void>("delete_rule", { pattern }),
  dashboard: () => call<Dashboard>("get_dashboard"),
  profile: () => call<Profile>("get_profile"),
  saveProfile: (profile: Profile) => call<void>("save_profile", { profile }),
  instructions: (profile: Profile) => call<string>("agent_instructions", { profile }),
  template: (path: string) => call<string>("statement_template", { path }),
  lastImport: () => call<ImportReport | null>("last_import"),
  ollamaModels: (baseUrl: string) => call<OllamaModel[]>("ollama_models", { baseUrl }),
  async pickFolders(): Promise<string[]> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true, multiple: true, title: "Choisis le dossier de tes relevés" });
    return r === null ? [] : Array.isArray(r) ? r : [r];
  },
  async pickFiles(): Promise<string[]> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ multiple: true, title: "Choisis tes relevés", filters: [{ name: "Relevés", extensions: ["pdf", "csv", "ofx", "qfx"] }] });
    return r === null ? [] : Array.isArray(r) ? r : [r];
  },
  /** Fichiers glissés sur la fenêtre : Tauri donne les chemins. */
  async onDrop(cb: (paths: string[]) => void, hover: (on: boolean) => void): Promise<() => void> {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    return getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "over" || e.payload.type === "enter") hover(true);
      else if (e.payload.type === "leave") hover(false);
      else if (e.payload.type === "drop") { hover(false); cb(e.payload.paths); }
    });
  },
};
