//! Tienda de plugins (recetas de la comunidad).
//!
//! - Con internet: descarga `index.json` del catálogo publicado y lo muestra.
//! - Sin internet: solo se ven los plugins instalados.
//! - Publicar: la comunidad agrega su `.toml` a `catalog/` en GitHub (la app
//!   abre la página con el archivo ya escrito). Un GitHub Action valida las
//!   recetas y regenera `index.json` con `vernadisk catalog-index`.

use crate::recipes::{community_dir, load_all, Recipe};
use crate::Origin;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Catálogo oficial publicado por el repositorio.
pub const DEFAULT_CATALOG_URL: &str = "https://raw.githubusercontent.com/alexandrovWS/vernadisk/main/catalog/index.json";
/// Página para publicar un plugin nuevo (GitHub crea el fork y el pull request).
pub const PUBLISH_BASE: &str = "https://github.com/alexandrovWS/vernadisk/new/main/catalog";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: Option<String>,
    pub category: crate::Category,
    pub safety: crate::Safety,
    pub os: Vec<crate::platform::Os>,
    /// Rutas que toca (para mostrarlas antes de instalar).
    pub paths: Vec<String>,
    /// Archivo relativo al índice (p. ej. `obsidian.toml`) o URL completa.
    pub file: String,
    pub sha256: String,
    #[serde(default)]
    pub updated: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Index {
    pub format: u32,
    pub generated: Option<String>,
    pub plugins: Vec<IndexEntry>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StoreView {
    pub online: bool,
    pub error: Option<String>,
    pub catalog_url: String,
    /// Plugins publicados (vacío si no hay internet).
    pub published: Vec<StoreItem>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StoreItem {
    #[serde(flatten)]
    pub entry: IndexEntry,
    pub installed: bool,
    /// Instalado, pero el publicado es distinto (hay actualización).
    pub update_available: bool,
    /// Ya viene incluido en Vernadisk.
    pub builtin: bool,
    pub applies: bool,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into()
}

fn get_text(url: &str) -> Result<String, String> {
    // file:// sirve para probar un catálogo local antes de publicarlo.
    if let Some(p) = url.strip_prefix("file://") {
        return std::fs::read_to_string(p).map_err(|e| e.to_string());
    }
    if !(url.starts_with("https://") || url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost")) {
        return Err("el catálogo debe usar https".into());
    }
    agent()
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn resolve(index_url: &str, file: &str) -> String {
    if file.starts_with("https://") || file.starts_with("http://") {
        return file.to_string();
    }
    let base = index_url.rsplit_once('/').map(|(b, _)| b).unwrap_or(index_url);
    format!("{base}/{file}")
}

/// Archivo de un plugin instalado, buscado por id.
fn installed_file(id: &str) -> Option<PathBuf> {
    let (all, _) = load_all(None);
    all.into_iter().find(|r| r.origin == Origin::CommunityRecipe && r.recipe.id == id).and_then(|r| r.file)
}

pub fn view(catalog_url: &str) -> StoreView {
    let (all, _) = load_all(None);
    let os = crate::platform::Os::current();
    match get_text(catalog_url).and_then(|t| serde_json::from_str::<Index>(&t).map_err(|e| format!("catálogo inválido: {e}"))) {
        Ok(idx) => {
            let published = idx
                .plugins
                .into_iter()
                .map(|e| {
                    let local = all.iter().find(|r| r.recipe.id == e.id);
                    let builtin = local.is_some_and(|r| r.origin == Origin::BuiltinRecipe);
                    let installed = local.is_some_and(|r| r.origin == Origin::CommunityRecipe);
                    let update_available = installed
                        && installed_file(&e.id)
                            .and_then(|f| std::fs::read(f).ok())
                            .is_some_and(|b| sha256_hex(&b) != e.sha256);
                    let applies = e.os.is_empty() || e.os.contains(&os);
                    StoreItem { entry: e, installed, update_available, builtin, applies }
                })
                .collect();
            StoreView { online: true, error: None, catalog_url: catalog_url.into(), published }
        }
        Err(e) => StoreView { online: false, error: Some(e), catalog_url: catalog_url.into(), published: vec![] },
    }
}

/// Descarga, verifica (huella SHA-256 y formato) e instala un plugin publicado.
pub fn install(catalog_url: &str, id: &str) -> Result<(), String> {
    let idx: Index = serde_json::from_str(&get_text(catalog_url)?).map_err(|e| e.to_string())?;
    let e = idx.plugins.iter().find(|p| p.id == id).ok_or("ese plugin ya no está publicado")?;
    let text = get_text(&resolve(catalog_url, &e.file))?;
    if sha256_hex(text.as_bytes()) != e.sha256 {
        return Err("la huella del archivo no coincide con el catálogo; no se instaló por seguridad".into());
    }
    write_recipe(&text)
}

/// Instala un `.toml` local (arrastrado a la ventana).
pub fn install_file(path: &Path) -> Result<String, String> {
    if path.extension().is_none_or(|x| x != "toml") {
        return Err("solo se pueden instalar archivos .toml".into());
    }
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > 256_000 {
        return Err("el archivo es demasiado grande para ser una receta".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let r = Recipe::parse(&text)?;
    write_recipe(&text)?;
    Ok(r.name)
}

fn write_recipe(text: &str) -> Result<(), String> {
    let r = Recipe::parse(text)?;
    let (all, _) = load_all(None);
    if all.iter().any(|x| x.origin == Origin::BuiltinRecipe && x.recipe.id == r.id) {
        return Err(format!("«{}» ya viene incluido en Vernadisk", r.name));
    }
    let dir = community_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Reemplaza la versión anterior, aunque tuviera otro nombre de archivo.
    if let Some(old) = installed_file(&r.id) {
        let _ = std::fs::remove_file(old);
    }
    std::fs::write(dir.join(format!("{}.toml", r.id)), text).map_err(|e| e.to_string())
}

/// Quita un plugin de la comunidad. Nunca toca recetas incluidas.
pub fn uninstall(id: &str) -> Result<(), String> {
    let f = installed_file(id).ok_or("ese plugin no está instalado")?;
    if !f.starts_with(community_dir()) {
        return Err("solo se pueden quitar plugins de la comunidad".into());
    }
    std::fs::remove_file(f).map_err(|e| e.to_string())
}

/// URL de GitHub con el archivo listo para publicar (crea fork + pull request).
pub fn publish_url(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let r = Recipe::parse(&text)?;
    Ok(format!("{PUBLISH_BASE}?filename={}.toml&value={}", r.id, urlencode(&text)))
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Genera `index.json` a partir de una carpeta de recetas (lo usa el GitHub Action).
pub fn build_index(dir: &Path) -> Result<Index, String> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let mut plugins = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for f in files {
        let text = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
        let r = Recipe::parse(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        if !ids.insert(r.id.clone()) {
            return Err(format!("id repetido: {}", r.id));
        }
        let mut os: Vec<_> = r.targets.iter().flat_map(|t| t.os.clone()).collect();
        os.sort_by_key(|o| *o as u8);
        os.dedup();
        if r.targets.iter().any(|t| t.os.is_empty()) {
            os.clear();
        }
        plugins.push(IndexEntry {
            id: r.id,
            name: r.name,
            description: r.description,
            author: r.author,
            category: r.category,
            safety: r.safety,
            os,
            paths: r.targets.iter().map(|t| t.path.clone()).collect(),
            file: f.file_name().unwrap().to_string_lossy().into_owned(),
            sha256: sha256_hex(text.as_bytes()),
            updated: None,
        });
    }
    Ok(Index { format: 1, generated: None, plugins })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_builds_and_is_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
        let idx = build_index(&dir).expect("catálogo válido");
        assert!(idx.plugins.len() >= 10);
        let (builtin, _) = load_all(Some(Path::new("/nonexistent")));
        for p in &idx.plugins {
            assert!(!builtin.iter().any(|b| b.recipe.id == p.id), "{} ya existe como receta incluida", p.id);
        }
    }

    #[test]
    fn resolves_relative_files() {
        assert_eq!(resolve("https://x.org/a/index.json", "b.toml"), "https://x.org/a/b.toml");
        assert_eq!(resolve("https://x.org/a/index.json", "https://y.org/c.toml"), "https://y.org/c.toml");
    }
}
