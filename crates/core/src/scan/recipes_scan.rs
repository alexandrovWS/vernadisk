//! Convierte recetas en hallazgos.

use super::walk::size_of;
use super::{Detector, ScanContext};
use crate::model::{Action, Finding, Item, Safety};
use crate::platform::{expand, mtime_secs, normalize_proc, now_secs, running_processes, Os};
use crate::recipes::{Mode, Target};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct RecipeDetector;

impl Detector for RecipeDetector {
    fn id(&self) -> &'static str {
        "recipes"
    }
    fn stage(&self) -> &'static str {
        "Revisando cachés y restos de apps"
    }
    fn weight(&self) -> f32 {
        3.0
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let os = Os::current();
        let running = running_processes();
        let active: Vec<_> = ctx
            .recipes
            .iter()
            .filter(|r| r.applies && !ctx.config.disabled_recipes.contains(&r.recipe.id))
            .collect();
        let mut out = Vec::new();
        for (n, lr) in active.iter().enumerate() {
            if ctx.cancelled() {
                break;
            }
            let r = &lr.recipe;
            ctx.report(r.name.clone(), n as f32 / active.len().max(1) as f32);
            let mut items = Vec::new();
            for t in r.targets.iter().filter(|t| t.os.is_empty() || t.os.contains(&os)) {
                items.extend(target_items(t, ctx));
            }
            // Solo se proponen rutas que el guardián aceptaría borrar.
            items.retain(|i| match ctx.guard.check(&i.path, lr.origin) {
                Ok(()) => true,
                Err(e) => {
                    if lr.origin != crate::model::Origin::BuiltinRecipe {
                        ctx.error(format!("{}: {} — {}", r.id, i.path.display(), e));
                    }
                    false
                }
            });
            if items.is_empty() {
                continue;
            }
            let open: Vec<String> =
                r.processes.iter().filter(|p| running.contains(&normalize_proc(p))).cloned().collect();
            let mut warnings = Vec::new();
            if !open.is_empty() {
                warnings.push(format!("Cierra {} antes de limpiar.", open.join(", ")));
            }
            if let Some(w) = &r.warning {
                warnings.push(w.clone());
            }
            let preselect = r.safety == Safety::Safe && r.preselect.unwrap_or(true) && open.is_empty();
            let mut f = Finding {
                id: format!("recipe:{}", r.id),
                source: r.id.clone(),
                title: r.name.clone(),
                description: r.description.clone(),
                category: r.category,
                safety: r.safety,
                action: if r.safety == Safety::Safe { Action::Delete } else { Action::Trash },
                origin: lr.origin,
                size: 0,
                items,
                preselected: preselect,
                warnings,
                processes: r.processes.clone(),
            };
            f.items.sort_by_key(|x| std::cmp::Reverse(x.size));
            f.recompute_size();
            out.push(f);
        }
        out
    }
}

fn target_items(t: &Target, ctx: &ScanContext) -> Vec<Item> {
    let Some(base) = expand(&t.path) else { return vec![] };
    let pattern = base.to_string_lossy().into_owned();
    let matches: Vec<PathBuf> = if pattern.contains('*') || pattern.contains('?') || pattern.contains('[') {
        glob::glob(&pattern).map(|g| g.flatten().collect()).unwrap_or_default()
    } else {
        vec![base]
    };
    let min_age = t.min_age_days * 86_400;
    let old_enough = |p: &Path| -> bool {
        if min_age == 0 {
            return true;
        }
        std::fs::symlink_metadata(p)
            .ok()
            .and_then(|m| mtime_secs(&m))
            .is_some_and(|m| now_secs().saturating_sub(m) >= min_age)
    };
    let excluded = |p: &Path| p.file_name().is_some_and(|n| t.exclude.iter().any(|x| *x == n.to_string_lossy()));
    let mut out = Vec::new();
    match t.mode {
        Mode::Whole => {
            for m in matches.iter().filter(|m| m.exists() && !excluded(m) && old_enough(m)) {
                out.push(item(m, ctx, &t.exclude, None));
            }
        }
        Mode::Contents => {
            for m in matches.iter().filter(|m| m.is_dir()) {
                let Ok(rd) = std::fs::read_dir(m) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    if !excluded(&p) && old_enough(&p) {
                        out.push(item(&p, ctx, &t.exclude, None));
                    }
                }
            }
        }
        Mode::OldVersions => {
            for m in matches.iter().filter(|m| m.is_dir()) {
                out.extend(old_versions(m, t.keep, ctx, &t.exclude).into_iter().filter(|i| old_enough(&i.path)));
            }
        }
    }
    out.retain(|i| i.size > 0);
    out
}

fn item(p: &Path, ctx: &ScanContext, exclude: &[String], note: Option<String>) -> Item {
    let modified = std::fs::symlink_metadata(p).ok().and_then(|m| mtime_secs(&m));
    Item { path: p.to_path_buf(), size: size_of(p, Some(ctx), exclude), modified, note }
}

/// Subcarpetas de `dir` que son versiones viejas: deja las `keep` más nuevas
/// y nunca propone una carpeta a la que apunta un enlace en la misma carpeta
/// (así es como Fusion y otros marcan la versión activa).
fn old_versions(dir: &Path, keep: usize, ctx: &ScanContext, exclude: &[String]) -> Vec<Item> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut linked: HashSet<PathBuf> = HashSet::new();
    let mut versions = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.file_type().is_symlink() {
            if let Ok(target) = std::fs::canonicalize(&p) {
                // El enlace puede apuntar dentro de la versión (p. ej. .../<hash>/App.app).
                for anc in target.ancestors() {
                    linked.insert(anc.to_path_buf());
                }
            }
            continue;
        }
        if meta.is_dir() && !exclude.iter().any(|x| *x == e.file_name().to_string_lossy()) {
            versions.push((p, mtime_secs(&meta).unwrap_or(0)));
        }
    }
    versions.sort_by_key(|x| std::cmp::Reverse(x.1));
    let mut kept = 0;
    let mut out = Vec::new();
    for (p, _) in versions {
        let canon = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if linked.contains(&canon) {
            kept += 1;
            continue;
        }
        if kept < keep {
            kept += 1;
            continue;
        }
        out.push(item(&p, ctx, exclude, Some("Versión anterior".into())));
    }
    out
}
