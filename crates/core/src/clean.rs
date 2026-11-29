//! El único lugar de Vernadisk que borra archivos.
//!
//! Solo acepta elementos que salieron de un análisis (`ScanReport`), nunca
//! rutas sueltas, y vuelve a pasar cada una por el guardián justo antes.

use crate::config::data_dir;
use crate::model::{Action, ScanReport};
use crate::platform::{normalize_proc, now_secs, running_processes};
use crate::safety::Guard;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Selection {
    pub finding_id: String,
    /// `None` = todos los elementos del hallazgo.
    #[serde(default)]
    pub paths: Option<Vec<PathBuf>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CleanResult {
    pub freed: u64,
    pub deleted_bytes: u64,
    pub trashed_bytes: u64,
    pub deleted: usize,
    pub trashed: usize,
    pub skipped: Vec<Skipped>,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HistoryEntry {
    pub at: u64,
    pub freed: u64,
    pub trashed_bytes: u64,
    pub deleted_bytes: u64,
    pub findings: Vec<String>,
    pub skipped: usize,
}

/// `use_trash`: si es `true`, los archivos personales van a la Papelera; si es `false`,
/// todo se borra para siempre (no se puede deshacer).
pub fn clean(report: &ScanReport, selection: &[Selection], use_trash: bool, progress: &dyn Fn(f32, &str)) -> CleanResult {
    let guard = Guard::new().with_roots(report.roots.clone());
    let running = running_processes();
    let mut res = CleanResult { at: now_secs(), ..Default::default() };
    let mut titles = Vec::new();

    let total: usize = selection
        .iter()
        .filter_map(|s| report.findings.iter().find(|f| f.id == s.finding_id).map(|f| (s, f)))
        .map(|(s, f)| s.paths.as_ref().map_or(f.items.len(), |p| p.len()))
        .sum::<usize>()
        .max(1);
    let mut done = 0;

    for sel in selection {
        let Some(f) = report.findings.iter().find(|f| f.id == sel.finding_id) else { continue };
        if f.action == Action::None {
            continue;
        }
        let wanted: Option<HashSet<&PathBuf>> = sel.paths.as_ref().map(|v| v.iter().collect());
        let open: Vec<&String> = f.processes.iter().filter(|p| running.contains(&normalize_proc(p))).collect();
        titles.push(f.title.clone());
        for it in &f.items {
            if wanted.as_ref().is_some_and(|w| !w.contains(&it.path)) {
                continue;
            }
            done += 1;
            progress(done as f32 / total as f32, &it.path.to_string_lossy());
            if !open.is_empty() {
                res.skipped.push(Skipped {
                    path: it.path.clone(),
                    reason: format!("{} está abierto", open.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
                });
                continue;
            }
            if let Err(reason) = guard.check(&it.path, f.origin) {
                res.skipped.push(Skipped { path: it.path.clone(), reason });
                continue;
            }
            let to_trash = f.action == Action::Trash && use_trash;
            let outcome = if to_trash { trash::delete(&it.path).map_err(|e| e.to_string()) } else { remove(&it.path) };
            match outcome {
                Ok(()) => {
                    if !to_trash {
                        res.deleted += 1;
                        res.deleted_bytes += it.size;
                    } else {
                        res.trashed += 1;
                        res.trashed_bytes += it.size;
                    }
                }
                Err(reason) => res.skipped.push(Skipped { path: it.path.clone(), reason }),
            }
        }
    }
    res.freed = res.deleted_bytes;
    log_history(&HistoryEntry {
        at: res.at,
        freed: res.deleted_bytes + res.trashed_bytes,
        trashed_bytes: res.trashed_bytes,
        deleted_bytes: res.deleted_bytes,
        findings: titles,
        skipped: res.skipped.len(),
    });
    res
}

fn remove(p: &std::path::Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(p).map_err(|e| e.to_string())?;
    let r = if meta.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    r.map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "sin permiso".to_string(),
        _ => e.to_string(),
    })
}

fn history_path() -> PathBuf {
    data_dir().join("history.jsonl")
}

fn log_history(e: &HistoryEntry) {
    if cfg!(test) {
        return;
    }
    let p = history_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}", serde_json::to_string(e).unwrap());
    }
}

pub fn history() -> Vec<HistoryEntry> {
    let Ok(t) = std::fs::read_to_string(history_path()) else { return vec![] };
    let mut v: Vec<HistoryEntry> = t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    v.reverse();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn report_for(path: &std::path::Path) -> ScanReport {
        ScanReport {
            findings: vec![Finding {
                id: "t".into(),
                source: "t".into(),
                title: "t".into(),
                description: String::new(),
                category: Category::Duplicates,
                safety: Safety::Review,
                action: Action::Trash,
                origin: Origin::UserFile,
                size: 3,
                items: vec![Item { path: path.to_path_buf(), size: 3, modified: None, note: None }],
                preselected: true,
                warnings: vec![],
                processes: vec![],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn deletes_permanently_without_trash() {
        let dir = std::env::temp_dir().join("vernadisk-test-clean/a");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("copia.bin");
        std::fs::write(&f, b"abc").unwrap();
        let r = report_for(&f);
        let res = clean(&r, &[Selection { finding_id: "t".into(), paths: None }], false, &|_, _| {});
        assert!(!f.exists(), "el archivo debió borrarse");
        assert_eq!(res.deleted, 1);
        assert_eq!(res.trashed, 0);
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("vernadisk-test-clean"));
    }

    #[test]
    fn ignores_paths_not_in_report() {
        let dir = std::env::temp_dir().join("vernadisk-test-clean2/a");
        std::fs::create_dir_all(&dir).unwrap();
        let keep = dir.join("no-tocar.bin");
        std::fs::write(&keep, b"abc").unwrap();
        let r = report_for(&dir.join("otro.bin"));
        let sel = Selection { finding_id: "t".into(), paths: Some(vec![keep.clone()]) };
        clean(&r, &[sel], false, &|_, _| {});
        assert!(keep.exists(), "una ruta que no salió del análisis nunca se borra");
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("vernadisk-test-clean2"));
    }
}

/// Tamaño de la Papelera, si se puede medir.
pub fn trash_size() -> Option<u64> {
    let dir = trash_dir()?;
    std::fs::read_dir(&dir).ok()?;
    Some(crate::scan::walk::size_of(&dir, None, &[]))
}

fn trash_dir() -> Option<PathBuf> {
    match crate::platform::Os::current() {
        crate::platform::Os::Macos => Some(crate::platform::home().join(".Trash")),
        crate::platform::Os::Linux => Some(crate::platform::home().join(".local/share/Trash")),
        crate::platform::Os::Windows => None,
    }
}

/// Vacía la Papelera para siempre. Devuelve los bytes liberados.
pub fn empty_trash() -> Result<u64, String> {
    if crate::platform::Os::current() == crate::platform::Os::Windows {
        let ok = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        return if ok { Ok(0) } else { Err("no se pudo vaciar la Papelera de reciclaje".into()) };
    }
    let dir = trash_dir().ok_or("sin Papelera")?;
    let dirs: Vec<PathBuf> = if dir.ends_with("Trash") && crate::platform::Os::current() == crate::platform::Os::Linux {
        vec![dir.join("files"), dir.join("info")]
    } else {
        vec![dir]
    };
    let guard = Guard::new();
    let mut freed = 0;
    for d in dirs {
        let rd = std::fs::read_dir(&d).map_err(|_| {
            "Vernadisk no tiene permiso para la Papelera. En macOS, dale «Acceso total al disco».".to_string()
        })?;
        for e in rd.flatten() {
            let p = e.path();
            if guard.check(&p, crate::model::Origin::BuiltinRecipe).is_err() {
                continue;
            }
            let size = crate::scan::walk::size_of(&p, None, &[]);
            if remove(&p).is_ok() {
                freed += size;
            }
        }
    }
    Ok(freed)
}
