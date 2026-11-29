//! Preferencias de la persona (se guardan en JSON).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Recetas apagadas por la persona.
    pub disabled_recipes: Vec<String>,
    /// Detectores apagados (`duplicates`, `big-files`, `media-projects`…).
    pub disabled_detectors: Vec<String>,
    /// Desde qué tamaño un archivo es "muy pesado".
    pub big_file_mb: u64,
    /// Días mínimos de un instalador en Descargas para sugerirlo.
    pub installer_min_age_days: u64,
    /// Días sin editar un proyecto de video para sugerir sus clips.
    pub project_idle_days: u64,
    /// Días sin abrir una app para mencionarla.
    pub app_idle_days: u64,
    /// Carpetas extra donde buscar duplicados y archivos pesados (p. ej. un disco externo).
    pub extra_scan_dirs: Vec<PathBuf>,
    /// Idioma de la interfaz.
    pub language: String,
    /// `true`: los archivos personales van a la Papelera. `false` (por defecto): se borran para siempre.
    pub use_trash: bool,
    /// Dirección del catálogo de la tienda de plugins (vacío = el oficial).
    pub catalog_url: String,
    /// Solo para un análisis: analizar únicamente estas carpetas (p. ej. una memoria USB).
    #[serde(skip)]
    pub scan_roots: Option<Vec<PathBuf>>,
    /// Solo para un análisis: ejecutar únicamente estos detectores.
    #[serde(skip)]
    pub only_detectors: Option<Vec<String>>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            disabled_recipes: vec![],
            disabled_detectors: vec![],
            big_file_mb: 1000,
            installer_min_age_days: 14,
            project_idle_days: 14,
            app_idle_days: 180,
            extra_scan_dirs: vec![],
            language: String::new(),
            use_trash: false,
            catalog_url: String::new(),
            scan_roots: None,
            only_detectors: None,
        }
    }
}

pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(crate::platform::home).join("vernadisk")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

impl Config {
    pub fn load() -> Config {
        std::fs::read_to_string(config_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = config_path();
        std::fs::create_dir_all(p.parent().unwrap())?;
        std::fs::write(p, serde_json::to_string_pretty(self).unwrap())
    }
}

impl Config {
    /// Catálogo de la tienda que se usa de verdad.
    pub fn catalog(&self) -> String {
        if self.catalog_url.trim().is_empty() {
            crate::store::DEFAULT_CATALOG_URL.to_string()
        } else {
            self.catalog_url.trim().to_string()
        }
    }
}
