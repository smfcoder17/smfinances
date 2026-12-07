//! Navigateur intégré pour récupérer les relevés.
//!
//! Déroulement :
//! 1. On lance un Chromium séparé de l'app (profil temporaire, effacé à la fin).
//! 2. On ouvre la page de connexion de la banque ; **l'utilisateur tape lui-même**
//!    ses identifiants et son code. Rien n'est lu ni stocké.
//! 3. Quand la connexion est détectée, la recette (validée par `fin_core::recipe`)
//!    navigue jusqu'aux relevés et les télécharge dans un dossier temporaire.
//! 4. Avant chaque clic, le texte réel de l'élément est revérifié, et après chaque
//!    étape l'adresse doit rester sur un domaine de la banque. Sinon : arrêt.
//!
//! Ce module n'envoie rien à une IA.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::browser::{
    SetDownloadBehaviorBehavior, SetDownloadBehaviorParams,
};
use chromiumoxide::fetcher::{BrowserFetcher, BrowserFetcherOptions};
use chromiumoxide::Page;
use chrono::NaiveDate;
use fin_core::recipe::{element_text_is_safe, LoggedIn, Recipe, Step, Target};
use futures::StreamExt;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BrowserError {
    #[error("navigateur : {0}")]
    Cdp(#[from] chromiumoxide::error::CdpError),
    #[error("téléchargement de Chromium : {0}")]
    Fetch(String),
    #[error("fichiers : {0}")]
    Io(#[from] std::io::Error),
    #[error("recette refusée : {0}")]
    Recipe(#[from] fin_core::recipe::RecipeError),
    #[error("connexion non détectée après {0} minutes")]
    LoginTimeout(u64),
    #[error("arrêt de sécurité : {0}")]
    Safety(String),
    #[error("élément introuvable : {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, BrowserError>;

pub struct Session {
    browser: Browser,
    profile: tempfile::TempDir,
    downloads: PathBuf,
    handler: tokio::task::JoinHandle<()>,
}

/// Télécharge (une fois) une version fixe de Chromium dans le dossier de l'app.
pub async fn ensure_chromium(cache_dir: &Path) -> Result<PathBuf> {
    tokio::fs::create_dir_all(cache_dir).await?;
    let fetcher = BrowserFetcher::new(
        BrowserFetcherOptions::builder()
            .with_path(cache_dir)
            .build()
            .map_err(|e| BrowserError::Fetch(e.to_string()))?,
    );
    let info = fetcher.fetch().await.map_err(|e| BrowserError::Fetch(e.to_string()))?;
    Ok(info.executable_path)
}

impl Session {
    /// Ouvre une fenêtre Chromium visible avec un profil vierge et temporaire.
    pub async fn launch(chromium: &Path, downloads: &Path) -> Result<Self> {
        let profile = tempfile::tempdir()?;
        let config = BrowserConfig::builder()
            .chrome_executable(chromium)
            .with_head()
            .user_data_dir(profile.path())
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-sync",
                "--disable-extensions",
                "--password-store=basic",
            ])
            .build()
            .map_err(BrowserError::Safety)?;
        let (browser, mut events) = Browser::launch(config).await?;
        let handler = tokio::spawn(async move { while events.next().await.is_some() {} });
        tokio::fs::create_dir_all(downloads).await?;
        Ok(Self { browser, profile, downloads: downloads.to_path_buf(), handler })
    }

    /// Exécute une recette. Renvoie les fichiers téléchargés.
    pub async fn run(&mut self, recipe: &Recipe, period: NaiveDate, login_timeout: Duration) -> Result<Vec<PathBuf>> {
        recipe.validate()?;
        self.browser
            .execute(
                SetDownloadBehaviorParams::builder()
                    .behavior(SetDownloadBehaviorBehavior::Allow)
                    .download_path(self.downloads.to_string_lossy().to_string())
                    .build()
                    .map_err(BrowserError::Safety)?,
            )
            .await?;
        let page = self.browser.new_page(recipe.start_url.as_str()).await?;
        wait_for_login(&page, recipe, login_timeout).await?;
        let before = list_files(&self.downloads)?;
        run_steps(&page, recipe, &recipe.steps, period).await?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let after = list_files(&self.downloads)?;
        Ok(after.into_iter().filter(|p| !before.contains(p)).collect())
    }

    /// Ferme Chromium et efface le profil (cookies, session).
    pub async fn close(mut self) -> Result<()> {
        let _ = self.browser.close().await;
        let _ = self.browser.wait().await;
        self.handler.abort();
        drop(self.profile);
        Ok(())
    }
}

async fn wait_for_login(page: &Page, recipe: &Recipe, timeout: Duration) -> Result<()> {
    let start = Instant::now();
    loop {
        let url = page.url().await?.unwrap_or_default();
        let done = match &recipe.logged_in {
            LoggedIn::UrlContains(s) => url.contains(s.as_str()),
            LoggedIn::Selector(sel) => page.find_element(sel.as_str()).await.is_ok(),
        };
        if done && recipe.is_allowed_url(&url) {
            return Ok(());
        }
        if start.elapsed() > timeout {
            return Err(BrowserError::LoginTimeout(timeout.as_secs() / 60));
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
}

async fn check_location(page: &Page, recipe: &Recipe) -> Result<()> {
    let url = page.url().await?.unwrap_or_default();
    if recipe.is_allowed_url(&url) {
        Ok(())
    } else {
        Err(BrowserError::Safety(format!("page hors du site de la banque : {url}")))
    }
}

fn run_steps<'a>(
    page: &'a Page,
    recipe: &'a Recipe,
    steps: &'a [Step],
    period: NaiveDate,
) -> futures::future::BoxFuture<'a, Result<()>> {
    Box::pin(async move {
        for step in steps {
            match step {
                Step::Goto { url } => {
                    page.goto(url.as_str()).await?;
                }
                Step::WaitFor { selector } => {
                    wait_selector(page, selector).await?;
                }
                Step::Click { target } | Step::Download { target, .. } => {
                    click_safely(page, target).await?;
                }
                Step::SelectPeriod { selector, format } => {
                    let value = period.format(format).to_string();
                    let js = format!(
                        "(() => {{ const s = document.querySelector({sel}); if (!s) return false; \
                         const o = [...s.options].find(o => o.value === {v} || o.text.trim() === {v}); \
                         if (!o) return false; s.value = o.value; \
                         s.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
                        sel = js_str(selector),
                        v = js_str(&value)
                    );
                    let ok: bool = page.evaluate(js).await?.into_value().unwrap_or(false);
                    if !ok {
                        return Err(BrowserError::NotFound(format!("période {value} dans {selector}")));
                    }
                }
                Step::ForEachAccount { selector, steps } => {
                    let n = page.find_elements(selector.as_str()).await?.len();
                    for i in 0..n {
                        // Les éléments sont recherchés à nouveau : la page peut changer entre deux comptes.
                        let items = page.find_elements(selector.as_str()).await?;
                        let Some(item) = items.get(i) else { break };
                        let text = item.inner_text().await?.unwrap_or_default();
                        if !element_text_is_safe(&text) {
                            return Err(BrowserError::Safety(format!("élément de compte suspect : {text}")));
                        }
                        item.click().await?;
                        run_steps(page, recipe, steps, period).await?;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(600)).await;
            check_location(page, recipe).await?;
        }
        Ok(())
    })
}

async fn wait_selector(page: &Page, selector: &str) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        if page.find_element(selector).await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    Err(BrowserError::NotFound(selector.into()))
}

async fn click_safely(page: &Page, target: &Target) -> Result<()> {
    let element = if let Some(sel) = &target.selector {
        page.find_element(sel.as_str()).await.map_err(|_| BrowserError::NotFound(sel.clone()))?
    } else {
        let text = target.text.as_deref().unwrap_or_default();
        let xpath = format!(
            "//*[self::a or self::button or @role='button' or @role='link'][contains(normalize-space(.), {})]",
            xpath_str(text)
        );
        page.find_xpath(xpath).await.map_err(|_| BrowserError::NotFound(text.into()))?
    };
    let visible = element.inner_text().await?.unwrap_or_default();
    if !element_text_is_safe(&visible) {
        return Err(BrowserError::Safety(format!("bouton refusé : « {visible} »")));
    }
    element.click().await?;
    Ok(())
}

fn js_str(s: &str) -> String {
    format!("{s:?}")
}

fn xpath_str(s: &str) -> String {
    if !s.contains('\'') {
        format!("'{s}'")
    } else if !s.contains('"') {
        format!("\"{s}\"")
    } else {
        let parts: Vec<String> = s.split('\'').map(|p| format!("'{p}'")).collect();
        format!("concat({})", parts.join(", \"'\", "))
    }
}

fn list_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let partial = p.extension().is_some_and(|x| x == "crdownload");
        if p.is_file() && !partial {
            v.push(p);
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xpath_quoting() {
        assert_eq!(xpath_str("Relevés"), "'Relevés'");
        assert_eq!(xpath_str("L'état"), "\"L'état\"");
        assert_eq!(xpath_str("a'b\"c"), "concat('a', \"'\", 'b\"c')");
    }
}
