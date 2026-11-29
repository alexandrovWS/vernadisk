//! Análisis: ejecuta recetas y detectores y junta sus hallazgos.
//!
//! Analizar nunca borra nada. Solo arma una lista de propuestas.

mod apps;
mod bigfiles;
mod duplicates;
mod installers;
mod media_projects;
mod recipes_scan;
mod removable_junk;
mod trash;
pub mod walk;

use crate::config::Config;
use crate::model::{Finding, Progress, Safety, ScanReport};
use crate::platform::now_secs;
use crate::recipes::LoadedRecipe;
use crate::safety::Guard;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Lo que todo detector recibe.
pub struct ScanContext<'a> {
    pub config: &'a Config,
    pub recipes: &'a [LoadedRecipe],
    pub guard: &'a Guard,
    pub cancel: &'a AtomicBool,
    pub files_seen: &'a AtomicU64,
    pub errors: &'a Mutex<Vec<String>>,
    progress: &'a (dyn Fn(Progress) + Sync),
    stage: Mutex<(String, f32, f32)>,
    files: std::sync::OnceLock<Vec<walk::FileEntry>>,
}

/// Tamaño mínimo de los archivos personales que se recorren una sola vez.
pub const USER_FILE_MIN: u64 = 1_000_000;

impl ScanContext<'_> {
    /// Archivos personales de ≥ 1 MB. Se recorren una sola vez por análisis
    /// y los comparten todos los detectores.
    pub fn user_files(&self) -> &[walk::FileEntry] {
        self.files.get_or_init(|| {
            let roots = match &self.config.scan_roots {
                Some(r) => r.clone(),
                None => {
                    let mut r = crate::platform::user_content_dirs();
                    r.extend(self.config.extra_scan_dirs.iter().cloned());
                    r
                }
            };
            walk::user_files(&roots, USER_FILE_MIN, self)
        })
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Reporta progreso dentro de la etapa actual (`local` de 0.0 a 1.0).
    pub fn report(&self, detail: impl Into<String>, local: f32) {
        let (stage, from, to) = self.stage.lock().unwrap().clone();
        (self.progress)(Progress {
            stage,
            detail: detail.into(),
            fraction: from + (to - from) * local.clamp(0.0, 1.0),
            files_seen: self.files_seen.load(Ordering::Relaxed),
        });
    }

    pub fn error(&self, e: impl Into<String>) {
        self.errors.lock().unwrap().push(e.into());
    }
}

/// Un detector busca un tipo de basura. Para agregar uno nuevo:
/// implementa este trait y regístralo en `detectors()`.
pub trait Detector: Send + Sync {
    /// Identificador estable, p. ej. `duplicates`.
    fn id(&self) -> &'static str;
    /// Nombre de la etapa que ve la persona.
    fn stage(&self) -> &'static str;
    /// Peso relativo en la barra de progreso.
    fn weight(&self) -> f32 {
        1.0
    }
    fn run(&self, ctx: &ScanContext) -> Vec<Finding>;
}

/// Detectores en el orden en que reclaman archivos. Si dos detectores
/// proponen el mismo archivo, gana el primero.
pub fn detectors() -> Vec<Box<dyn Detector>> {
    vec![
        Box::new(recipes_scan::RecipeDetector),
        Box::new(installers::Installers),
        Box::new(duplicates::Duplicates),
        Box::new(media_projects::MediaProjects),
        Box::new(bigfiles::BigFiles),
        Box::new(apps::UnusedApps),
        Box::new(trash::TrashSize),
        Box::new(removable_junk::RemovableJunk),
    ]
}

/// Ejecuta el análisis completo.
pub fn run(
    config: &Config,
    recipes: &[LoadedRecipe],
    cancel: Arc<AtomicBool>,
    progress: &(dyn Fn(Progress) + Sync),
) -> ScanReport {
    let started = Instant::now();
    let roots = config.scan_roots.clone().unwrap_or_default();
    let guard = Guard::new().with_roots(roots.clone());
    let files_seen = AtomicU64::new(0);
    let errors = Mutex::new(Vec::new());
    let ctx = ScanContext {
        config,
        recipes,
        guard: &guard,
        cancel: &cancel,
        files_seen: &files_seen,
        errors: &errors,
        progress,
        stage: Mutex::new((String::new(), 0.0, 0.0)),
        files: std::sync::OnceLock::new(),
    };
    // Analizar una memoria USB: solo detectores que tienen sentido en un volumen externo.
    const VOLUME_DETECTORS: &[&str] = &["removable-junk", "duplicates", "big-files"];
    let dets: Vec<_> = detectors()
        .into_iter()
        .filter(|d| match &config.only_detectors {
            Some(only) => only.iter().any(|x| x == d.id()),
            None if config.scan_roots.is_some() => VOLUME_DETECTORS.contains(&d.id()),
            None => d.id() != "removable-junk" && !config.disabled_detectors.iter().any(|x| x == d.id()),
        })
        .collect();
    let total: f32 = dets.iter().map(|d| d.weight()).sum::<f32>().max(0.001);
    let mut acc = 0.0;
    let mut findings = Vec::new();
    for d in &dets {
        if ctx.cancelled() {
            break;
        }
        let from = acc / total;
        acc += d.weight();
        *ctx.stage.lock().unwrap() = (d.stage().to_string(), from, acc / total);
        ctx.report("", 0.0);
        findings.extend(d.run(&ctx));
    }
    let mut findings = dedupe(findings);
    findings.sort_by(|a, b| a.safety.cmp(&b.safety).then(b.size.cmp(&a.size)));
    ScanReport {
        findings,
        started_at: now_secs(),
        duration_ms: started.elapsed().as_millis() as u64,
        files_seen: files_seen.load(Ordering::Relaxed),
        errors: errors.into_inner().unwrap(),
        cancelled: cancel.load(Ordering::Relaxed),
        roots,
    }
}

/// Quita archivos que ya reclamó un hallazgo anterior, incluidos los que están
/// dentro de una carpeta reclamada (o que contienen una), para no contar doble.
fn dedupe(findings: Vec<Finding>) -> Vec<Finding> {
    let mut claimed: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for mut f in findings {
        if f.safety != Safety::Info {
            f.items.retain(|it| !claimed.iter().any(|c| it.path.starts_with(c) || c.starts_with(&it.path)));
            claimed.extend(f.items.iter().map(|i| i.path.clone()));
        }
        f.recompute_size();
        if f.size > 0 || (f.safety == Safety::Info && !f.items.is_empty()) {
            out.push(f);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn f(id: &str, paths: &[&str]) -> Finding {
        Finding {
            id: id.into(),
            source: id.into(),
            title: id.into(),
            description: String::new(),
            category: Category::Cache,
            safety: Safety::Safe,
            action: Action::Delete,
            origin: Origin::BuiltinRecipe,
            size: 0,
            items: paths.iter().map(|p| Item { path: p.into(), size: 10, modified: None, note: None }).collect(),
            preselected: true,
            warnings: vec![],
            processes: vec![],
        }
    }

    #[test]
    fn dedupe_drops_nested_and_duplicate_paths() {
        let out = dedupe(vec![
            f("a", &["/u/Library/Caches/Google/Chrome/x"]),
            f("b", &["/u/Library/Caches/Google", "/u/Library/Caches/Other"]),
            f("c", &["/u/Library/Caches/Other"]),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[1].items.len(), 1);
        assert_eq!(out[1].items[0].path, PathBuf::from("/u/Library/Caches/Other"));
    }
}
