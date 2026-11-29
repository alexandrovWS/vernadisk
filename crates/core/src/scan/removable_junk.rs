//! Basura oculta que macOS y Windows dejan en memorias y discos externos.
//! Solo corre cuando se analiza un volumen externo.

use super::walk::size_of;
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::mtime_secs;
use walkdir::WalkDir;

pub struct RemovableJunk;

/// Carpetas completas de sistema que no son datos de la persona.
const DIRS: &[(&str, &str)] = &[
    (".Trashes", "Papelera de macOS en esta memoria"),
    ("$RECYCLE.BIN", "Papelera de Windows en esta memoria"),
    (".Spotlight-V100", "Índice de búsqueda de macOS"),
    (".fseventsd", "Registro de cambios de macOS"),
    (".TemporaryItems", "Temporales de macOS"),
    (".DocumentRevisions-V100", "Versiones de documentos de macOS"),
];

/// Archivos sueltos de sistema.
const FILES: &[&str] = &[".DS_Store", "Thumbs.db", "ehthumbs.db"];

impl Detector for RemovableJunk {
    fn id(&self) -> &'static str {
        "removable-junk"
    }
    fn stage(&self) -> &'static str {
        "Buscando basura oculta en la memoria"
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let Some(roots) = ctx.config.scan_roots.as_ref() else { return vec![] };
        let mut items = Vec::new();
        for root in roots {
            let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
                // No entres a las carpetas de sistema: se proponen completas.
                e.depth() == 0 || !DIRS.iter().any(|(d, _)| e.file_name() == *d)
            });
            for e in walker.flatten() {
                if ctx.cancelled() {
                    break;
                }
                let name = e.file_name().to_string_lossy();
                let p = e.path();
                let note = if FILES.contains(&name.as_ref()) {
                    Some("Archivo de vista de carpeta o miniaturas".to_string())
                } else if name.starts_with("._") && e.file_type().is_file() {
                    Some("Copia de metadatos de macOS («._»)".to_string())
                } else {
                    None
                };
                if let Some(note) = note {
                    let meta = e.metadata().ok();
                    items.push(Item {
                        path: p.to_path_buf(),
                        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                        modified: meta.as_ref().and_then(mtime_secs),
                        note: Some(note),
                    });
                }
            }
            // Carpetas de sistema en la raíz del volumen.
            for (d, note) in DIRS {
                let p = root.join(d);
                if p.is_dir() {
                    items.push(Item { size: size_of(&p, Some(ctx), &[]), path: p, modified: None, note: Some((*note).into()) });
                }
            }
        }
        items.retain(|i| i.size > 0);
        if items.is_empty() {
            return vec![];
        }
        items.sort_by_key(|x| std::cmp::Reverse(x.size));
        let mut f = Finding {
            id: "removable-junk".into(),
            source: "removable-junk".into(),
            title: "Basura oculta en la memoria".into(),
            description: "Papeleras, índices y archivos ocultos que macOS y Windows dejan en memorias USB. Ocupan espacio y aparecen como archivos raros en teles, autos y cámaras. Tus archivos no se tocan.".into(),
            category: Category::Other,
            safety: Safety::Safe,
            action: Action::Delete,
            origin: Origin::UserFile,
            size: 0,
            items,
            preselected: true,
            warnings: vec![],
            processes: vec![],
        };
        f.recompute_size();
        vec![f]
    }
}
