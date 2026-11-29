//! Archivos idénticos (mismo contenido byte por byte), no solo mismo nombre.

use super::walk::{human, FileEntry};
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::downloads_dir;
use rayon::prelude::*;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct Duplicates;

const MIN_SIZE: u64 = 1_000_000;
const SAMPLE: usize = 64 * 1024;

impl Detector for Duplicates {
    fn id(&self) -> &'static str {
        "duplicates"
    }
    fn stage(&self) -> &'static str {
        "Buscando archivos duplicados"
    }
    fn weight(&self) -> f32 {
        4.0
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let files: Vec<FileEntry> = ctx.user_files().iter().filter(|f| f.size >= MIN_SIZE).cloned().collect();
        let groups = find_groups(files, ctx);
        let downloads = downloads_dir();
        let in_dl = |p: &Path| downloads.as_ref().is_some_and(|d| p.starts_with(d));

        let mut dl_items = Vec::new();
        let mut other_items = Vec::new();
        for mut g in groups {
            // Se queda: la copia fuera de Descargas, luego la de ruta más corta, luego la más vieja.
            g.sort_by(|a, b| {
                in_dl(&a.path)
                    .cmp(&in_dl(&b.path))
                    .then(a.path.components().count().cmp(&b.path.components().count()))
                    .then(a.modified.unwrap_or(u64::MAX).cmp(&b.modified.unwrap_or(u64::MAX)))
            });
            let keep = g.remove(0);
            for d in g {
                let note = Some(format!("Se queda la copia en {}", keep.path.display()));
                let it = Item { path: d.path.clone(), size: d.size, modified: d.modified, note };
                if in_dl(&d.path) && !in_dl(&keep.path) {
                    dl_items.push(it);
                } else {
                    other_items.push(it);
                }
            }
        }
        let mut out = Vec::new();
        if !dl_items.is_empty() {
            out.push(finding(
                "duplicates:downloads",
                "Copias en Descargas que ya tienes en otra carpeta",
                "Son idénticas, byte por byte, a un archivo que ya guardaste en Documentos, Escritorio u otra carpeta. La otra copia se queda.",
                dl_items,
                true,
            ));
        }
        if !other_items.is_empty() {
            out.push(finding(
                "duplicates:other",
                "Otros archivos duplicados",
                "Archivos idénticos guardados en dos o más lugares. Revisa cuál copia quieres conservar; Vernadisk sugiere quedarse con la de ruta más corta.",
                other_items,
                false,
            ));
        }
        let total: u64 = out.iter().map(|f| f.items.iter().map(|i| i.size).sum::<u64>()).sum();
        ctx.report(format!("{} en duplicados", human(total)), 1.0);
        out
    }
}

fn finding(id: &str, title: &str, desc: &str, mut items: Vec<Item>, preselected: bool) -> Finding {
    items.sort_by_key(|x| std::cmp::Reverse(x.size));
    let mut f = Finding {
        id: id.into(),
        source: "duplicates".into(),
        title: title.into(),
        description: desc.into(),
        category: Category::Duplicates,
        safety: Safety::Review,
        action: Action::Trash,
        origin: Origin::UserFile,
        size: 0,
        items,
        preselected,
        warnings: vec![],
        processes: vec![],
    };
    f.recompute_size();
    f
}

/// Agrupa por tamaño, luego por muestra (inicio y final), luego por huella completa.
fn find_groups(files: Vec<FileEntry>, ctx: &ScanContext) -> Vec<Vec<FileEntry>> {
    let mut by_size: HashMap<u64, Vec<FileEntry>> = HashMap::new();
    for f in files {
        by_size.entry(f.size).or_default().push(f);
    }
    let candidates: Vec<Vec<FileEntry>> = by_size.into_values().filter(|v| v.len() > 1).collect();
    let n = candidates.len().max(1);
    let done = std::sync::atomic::AtomicUsize::new(0);
    candidates
        .into_par_iter()
        .flat_map_iter(|group| {
            if ctx.cancelled() {
                return Vec::new();
            }
            let k = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if k.is_multiple_of(16) {
                ctx.report(group[0].path.display().to_string(), 0.5 + 0.5 * k as f32 / n as f32);
            }
            let mut by_sample: HashMap<[u8; 32], Vec<FileEntry>> = HashMap::new();
            for f in group {
                if let Ok(h) = hash(&f.path, true) {
                    by_sample.entry(h).or_default().push(f);
                }
            }
            let mut res = Vec::new();
            for g in by_sample.into_values().filter(|v| v.len() > 1) {
                let mut by_full: HashMap<[u8; 32], Vec<FileEntry>> = HashMap::new();
                for f in g {
                    if let Ok(h) = hash(&f.path, false) {
                        by_full.entry(h).or_default().push(f);
                    }
                }
                res.extend(by_full.into_values().filter(|v| v.len() > 1));
            }
            res
        })
        .collect()
}

fn hash(path: &Path, sample_only: bool) -> std::io::Result<[u8; 32]> {
    let mut f = std::fs::File::open(path)?;
    let mut h = blake3::Hasher::new();
    if sample_only {
        let len = f.metadata()?.len();
        let mut buf = vec![0u8; SAMPLE];
        let n = f.read(&mut buf)?;
        h.update(&buf[..n]);
        if len > SAMPLE as u64 * 2 {
            f.seek(SeekFrom::End(-(SAMPLE as i64)))?;
            let n = f.read(&mut buf)?;
            h.update(&buf[..n]);
        }
    } else {
        h.update_reader(&mut f)?;
    }
    Ok(*h.finalize().as_bytes())
}
