//! Cuánto ocupa la Papelera (solo informativo).

use super::walk::size_of;
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::{home, Os};

pub struct TrashSize;

impl Detector for TrashSize {
    fn id(&self) -> &'static str {
        "trash"
    }
    fn stage(&self) -> &'static str {
        "Midiendo la Papelera"
    }
    fn weight(&self) -> f32 {
        0.2
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let path = match Os::current() {
            Os::Macos => home().join(".Trash"),
            Os::Linux => home().join(".local/share/Trash/files"),
            Os::Windows => return vec![], // Pendiente: SHQueryRecycleBinW.
        };
        if std::fs::read_dir(&path).is_err() {
            if path.exists() {
                ctx.error("Vernadisk no tiene permiso para medir la Papelera. En macOS, dale «Acceso total al disco» en Ajustes › Privacidad.");
            }
            return vec![];
        }
        let size = size_of(&path, Some(ctx), &[]);
        if size == 0 {
            return vec![];
        }
        vec![Finding {
            id: "trash".into(),
            source: "trash".into(),
            title: "Papelera".into(),
            description: "Lo que está en la Papelera todavía ocupa espacio. Vacíala cuando estés seguro de que no necesitas nada de ahí.".into(),
            category: Category::Trash,
            safety: Safety::Info,
            action: Action::None,
            origin: Origin::UserFile,
            size,
            items: vec![Item { path, size, modified: None, note: None }],
            preselected: false,
            warnings: vec![],
            processes: vec![],
        }]
    }
}
