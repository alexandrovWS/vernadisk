//! Tipos compartidos entre el motor, la CLI y la interfaz.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Qué tan seguro es quitar algo.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Safety {
    /// Se regenera solo o es basura evidente. Se puede borrar sin pensar.
    Safe,
    /// Puede ser importante: la persona decide.
    Review,
    /// Solo informativo: Vernadisk nunca lo borra.
    Info,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Cache,
    Logs,
    OldVersions,
    Dev,
    Installers,
    Duplicates,
    BigFiles,
    MediaProjects,
    Apps,
    Trash,
    Other,
}

/// Qué pasa con un elemento cuando se limpia.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    /// Se borra para siempre (cachés y temporales).
    Delete,
    /// Va a la Papelera / Papelera de reciclaje: se puede recuperar.
    Trash,
    /// No se hace nada (hallazgo informativo).
    None,
}

/// Contexto de seguridad con el que se valida una ruta antes de borrarla.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Viene de una receta incluida en Vernadisk.
    BuiltinRecipe,
    /// Viene de una receta de la comunidad instalada por la persona.
    CommunityRecipe,
    /// Es un archivo personal (duplicado, archivo pesado, instalador, clip).
    UserFile,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Item {
    pub path: PathBuf,
    /// Bytes que ocupa en disco.
    pub size: u64,
    /// Última modificación (segundos Unix).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<u64>,
    /// Explicación corta específica de este elemento.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Finding {
    /// Identificador estable dentro de un análisis, p. ej. `recipe:spotify-cache`.
    pub id: String,
    /// Receta o detector que lo produjo.
    pub source: String,
    pub title: String,
    pub description: String,
    pub category: Category,
    pub safety: Safety,
    pub action: Action,
    pub origin: Origin,
    /// Suma de `items[].size`.
    pub size: u64,
    pub items: Vec<Item>,
    /// Si la interfaz lo marca de entrada.
    pub preselected: bool,
    /// Avisos visibles (p. ej. "Spotify está abierto").
    pub warnings: Vec<String>,
    /// Procesos que deben estar cerrados para limpiar.
    #[serde(default)]
    pub processes: Vec<String>,
}

impl Finding {
    pub fn recompute_size(&mut self) {
        self.size = self.items.iter().map(|i| i.size).sum();
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ScanReport {
    pub findings: Vec<Finding>,
    pub started_at: u64,
    pub duration_ms: u64,
    pub files_seen: u64,
    pub errors: Vec<String>,
    pub cancelled: bool,
    /// Carpetas extra que el guardián acepta (volúmenes externos analizados).
    #[serde(default)]
    pub roots: Vec<PathBuf>,
}

impl ScanReport {
    pub fn total(&self, safety: Safety) -> u64 {
        self.findings.iter().filter(|f| f.safety == safety).map(|f| f.size).sum()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Progress {
    /// Etapa actual, p. ej. "Buscando duplicados".
    pub stage: String,
    pub detail: String,
    /// 0.0–1.0 del análisis completo.
    pub fraction: f32,
    pub files_seen: u64,
}
