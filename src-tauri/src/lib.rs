mod import;

use std::path::PathBuf;
use std::sync::Mutex;

use fin_core::categorize::{Categorizer, Rule, CATEGORIES};
use fin_core::coach::{system_prompt, Profile};
use fin_core::redact::{Kind, Redacted, Redactor};
use fin_core::report::{dashboard, Dashboard};
use fin_core::vault::{SystemKeychain, Vault};
use fin_pdf::PdfEngine;
use serde::{Deserialize, Serialize};
use tauri::Manager;

/// État partagé. Le coffre est ouvert au démarrage ; la table des pseudonymes reste en mémoire.
struct AppState {
    vault: Mutex<Option<Vault>>,
    vault_error: Mutex<Option<String>>,
    redactor: Mutex<Redactor>,
    pdfium_dir: Option<PathBuf>,
}

type Res<T> = Result<T, String>;

fn with_vault<T>(state: &AppState, f: impl FnOnce(&mut Vault) -> Res<T>) -> Res<T> {
    let mut guard = state.vault.lock().map_err(|_| "coffre verrouillé".to_string())?;
    match guard.as_mut() {
        Some(v) => f(v),
        None => Err(state.vault_error.lock().ok().and_then(|e| e.clone()).unwrap_or_else(|| "coffre fermé".into())),
    }
}

#[derive(Deserialize)]
struct PersonalTerm {
    value: String,
    kind: String,
}

/// Aperçu de ce qui partirait vers l'IA. Calculé localement, sans réseau.
#[tauri::command]
fn redact_preview(state: tauri::State<'_, AppState>, text: String, terms: Vec<PersonalTerm>) -> Redacted {
    let mut r = state.redactor.lock().expect("verrou du caviardeur");
    for t in terms {
        let kind = match t.kind.as_str() {
            "person" => Kind::Person,
            "address" => Kind::Address,
            _ => Kind::Other,
        };
        r.add_term(t.value, kind);
    }
    r.redact(&text)
}

#[derive(Serialize)]
struct VaultStatus {
    open: bool,
    error: Option<String>,
    pdf_reader: bool,
}

#[tauri::command]
fn vault_status(state: tauri::State<'_, AppState>) -> VaultStatus {
    VaultStatus {
        open: state.vault.lock().map(|v| v.is_some()).unwrap_or(false),
        error: state.vault_error.lock().ok().and_then(|e| e.clone()),
        pdf_reader: PdfEngine::load(state.pdfium_dir.as_deref()).is_ok(),
    }
}

/// Importe des fichiers ou des dossiers entiers. Tourne hors du fil de l'interface.
#[tauri::command(async)]
fn import_paths(state: tauri::State<'_, AppState>, paths: Vec<String>) -> Res<import::ImportReport> {
    let engine = PdfEngine::load(state.pdfium_dir.as_deref()).ok();
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    with_vault(&state, |v| {
        let mut report = import::import(v, engine.as_ref(), &paths);
        if engine.is_none() {
            report.files.iter_mut().filter(|f| f.file.to_lowercase().ends_with(".pdf")).for_each(|f| {
                f.message = format!("{} (lecteur PDF introuvable : réinstalle l'app)", f.message);
            });
        }
        // Gardé au coffre pour le réafficher après un changement de page ou un redémarrage.
        if let Ok(json) = serde_json::to_string(&report) {
            let _ = v.set_setting("dernier_import", &json);
        }
        Ok(report)
    })
}

/// Résultat du dernier import, tel qu'enregistré au coffre.
#[tauri::command]
fn last_import(state: tauri::State<'_, AppState>) -> Res<Option<serde_json::Value>> {
    with_vault(&state, |v| {
        let raw = v.setting("dernier_import").map_err(|e| e.to_string())?;
        Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
    })
}

#[derive(Serialize, Deserialize)]
struct OllamaModel {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    details: Option<serde_json::Value>,
    /// Présent pour les modèles « cloud » d'Ollama (exécutés chez Ollama, pas sur le PC).
    #[serde(default)]
    remote_host: Option<String>,
}

#[derive(Deserialize)]
struct OllamaTags {
    models: Vec<OllamaModel>,
}

/// Modèles réellement installés dans Ollama (`/api/tags`). Aucune donnée n'est envoyée.
#[tauri::command(async)]
fn ollama_models(base_url: String) -> Res<Vec<OllamaModel>> {
    let base = base_url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) {
        return Err("adresse Ollama invalide : elle doit commencer par http:// ou https://".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(4)))
        .build()
        .into();
    let tags: OllamaTags = agent
        .get(&format!("{base}/api/tags"))
        .call()
        .map_err(|e| format!("Ollama ne répond pas à {base} : {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("réponse d'Ollama illisible : {e}"))?;
    let mut models = tags.models;
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

/// Gabarit d'un relevé PDF : la mise en page, chaque lettre et chiffre masqués.
/// Sert à signaler un format non reconnu sans partager de données.
#[tauri::command(async)]
fn statement_template(state: tauri::State<'_, AppState>, path: String) -> Res<String> {
    let engine = PdfEngine::load(state.pdfium_dir.as_deref()).map_err(|e| e.to_string())?;
    let pages = fin_pdf::extract_lines(&engine, std::path::Path::new(&path)).map_err(|e| e.to_string())?;
    Ok(fin_pdf::shape::shape(&pages))
}

#[derive(Serialize)]
struct TxnView {
    id: String,
    date: String,
    account: String,
    amount: f64,
    raw: String,
    category: Option<String>,
}

#[tauri::command]
fn list_transactions(state: tauri::State<'_, AppState>) -> Res<Vec<TxnView>> {
    with_vault(&state, |v| {
        let accounts = v.accounts().map_err(|e| e.to_string())?;
        let mut list: Vec<TxnView> = v
            .all_transactions()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|t| TxnView {
                account: accounts
                    .iter()
                    .find(|a| a.id == t.account_id)
                    .map(|a| format!("{} · {}", a.institution, a.name))
                    .unwrap_or(t.account_id),
                id: t.id,
                date: t.date.to_string(),
                amount: t.amount as f64 / 100.0,
                raw: t.description,
                category: t.category,
            })
            .collect();
        list.reverse();
        Ok(list)
    })
}

/// Change une catégorie ; avec `learn`, en fait une règle appliquée aux transactions non classées.
#[tauri::command]
fn set_category(state: tauri::State<'_, AppState>, id: String, category: String, learn: bool) -> Res<Option<Rule>> {
    if !Categorizer::is_known(&category) {
        return Err(format!("catégorie inconnue : {category}"));
    }
    with_vault(&state, |v| {
        let t = v.transaction(&id).map_err(|e| e.to_string())?.ok_or("transaction inconnue")?;
        let prev = v.set_category(&id, Some(&category), "user").map_err(|e| e.to_string())?;
        v.log_action(
            "toi",
            &serde_json::json!({"set_category": {"id": id, "category": category}}).to_string(),
            &serde_json::json!({"set_category": {"id": id, "category": prev}}).to_string(),
        )
        .map_err(|e| e.to_string())?;
        if !learn {
            return Ok(None);
        }
        let mut cat = Categorizer::new(v.rules().map_err(|e| e.to_string())?);
        let rule = cat.learn(&t.description, &category);
        if let Some(r) = &rule {
            v.save_rule(r).map_err(|e| e.to_string())?;
            import::categorize_all(v)?;
        }
        Ok(rule)
    })
}

#[tauri::command]
fn auto_categorize(state: tauri::State<'_, AppState>) -> Res<usize> {
    with_vault(&state, |v| import::categorize_all(v))
}

#[tauri::command]
fn list_rules(state: tauri::State<'_, AppState>) -> Res<Vec<Rule>> {
    with_vault(&state, |v| v.rules().map_err(|e| e.to_string()))
}

#[tauri::command]
fn delete_rule(state: tauri::State<'_, AppState>, pattern: String) -> Res<()> {
    with_vault(&state, |v| v.delete_rule(&pattern).map_err(|e| e.to_string()))
}

#[tauri::command]
fn categories() -> Vec<&'static str> {
    CATEGORIES.to_vec()
}

#[tauri::command]
fn get_dashboard(state: tauri::State<'_, AppState>) -> Res<Dashboard> {
    with_vault(&state, |v| {
        let accounts = v.accounts().map_err(|e| e.to_string())?;
        let txns = v.all_transactions().map_err(|e| e.to_string())?;
        Ok(dashboard(accounts, &txns))
    })
}

#[tauri::command]
fn get_profile(state: tauri::State<'_, AppState>) -> Res<Profile> {
    with_vault(&state, |v| {
        Ok(v.setting("profil")
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Profile { country: "CA".into(), region: "QC".into(), ..Default::default() }))
    })
}

#[tauri::command]
fn save_profile(state: tauri::State<'_, AppState>, profile: Profile) -> Res<()> {
    let json = serde_json::to_string(&profile).map_err(|e| e.to_string())?;
    with_vault(&state, |v| v.set_setting("profil", &json).map_err(|e| e.to_string()))
}

/// Consignes complètes qui seraient envoyées au cerveau (pour les montrer à la personne).
#[tauri::command]
fn agent_instructions(profile: Profile) -> String {
    system_prompt(&profile)
}

#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// Vérifie chaque relevé d'un dossier sans l'importer. Le rapport ne contient aucune donnée :
/// forme masquée du nom, type, nombre d'opérations, état du contrôle des soldes.
pub fn verify(dir: &std::path::Path, out: &std::path::Path) -> std::io::Result<()> {
    use std::fmt::Write as _;
    let exe_dir = std::env::current_exe()?.parent().map(|p| p.join("pdfium"));
    let engine = PdfEngine::load(exe_dir.as_deref());
    let mut report = String::new();
    let mask = |s: &str| -> String {
        s.chars().map(|c| if c.is_ascii_digit() { '9' } else if c.is_alphabetic() { 'x' } else { c }).collect()
    };
    let files = import::collect(&[dir.to_path_buf()]);
    let (mut ok, mut bad) = (0, 0);
    for (i, f) in files.iter().enumerate() {
        let name = mask(&f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let line = match &engine {
            Err(e) => format!("lecteur PDF introuvable : {e}"),
            Ok(engine) => match fin_pdf::extract_lines(engine, f) {
                Err(e) => format!("illisible : {e}"),
                Ok(pages) => match fin_pdf::parse_statement(&pages) {
                    Err(e) => format!("non reconnu : {e}"),
                    Ok(st) => format!(
                        "{:?} · {} opérations · soldes {} · avertissements {}",
                        st.kind,
                        st.transactions.len(),
                        match st.check.ok { Some(true) => "OK", Some(false) => "ÉCART", None => "absents" },
                        st.warnings.len()
                    ),
                },
            },
        };
        if line.contains("soldes OK") { ok += 1 } else { bad += 1 }
        let _ = writeln!(report, "fichier {} ({}) : {}", i + 1, name, line);
    }
    let _ = writeln!(report, "\nTotal : {} fichiers, {} soldes vérifiés, {} autres.", files.len(), ok, bad);
    std::fs::write(out, report)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let pdfium_dir = std::env::var_os("PDFIUM_DIR")
                .map(PathBuf::from)
                .or_else(|| app.path().resource_dir().ok().map(|d| d.join("pdfium")));
            let (vault, err) = match Vault::open(data.join("coffre.db"), &SystemKeychain) {
                Ok(v) => (Some(v), None),
                Err(e) => (None, Some(format!("ouverture du coffre impossible : {e}"))),
            };
            app.manage(AppState {
                vault: Mutex::new(vault),
                vault_error: Mutex::new(err),
                redactor: Mutex::new(Redactor::new()),
                pdfium_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            redact_preview,
            vault_status,
            import_paths,
            list_transactions,
            set_category,
            auto_categorize,
            list_rules,
            delete_rule,
            categories,
            get_dashboard,
            statement_template,
            last_import,
            ollama_models,
            get_profile,
            save_profile,
            agent_instructions,
            app_version
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
