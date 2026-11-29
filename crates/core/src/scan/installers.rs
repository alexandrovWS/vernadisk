//! Instaladores viejos en Descargas (.dmg, .exe, .msi, .pkg, .deb…).

use super::walk::days_ago;
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::downloads_dir;

pub struct Installers;

const EXT: &[&str] = &["dmg", "pkg", "mpkg", "exe", "msi", "msix", "appx", "deb", "rpm", "appimage", "iso", "flatpakref", "snap"];

impl Detector for Installers {
    fn id(&self) -> &'static str {
        "installers"
    }
    fn stage(&self) -> &'static str {
        "Buscando instaladores viejos"
    }
    fn weight(&self) -> f32 {
        0.5
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let Some(dl) = downloads_dir() else { return vec![] };
        let min_age = ctx.config.installer_min_age_days;
        let mut items: Vec<Item> = ctx
            .user_files()
            .iter()
            .filter(|f| f.path.starts_with(&dl) && f.path.components().count() <= dl.components().count() + 2)
            .filter(|f| {
                f.path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .is_some_and(|e| EXT.contains(&e.as_str()))
            })
            .filter(|f| days_ago(f.modified).unwrap_or(0) >= min_age)
            .map(|f| Item {
                path: f.path.clone(),
                size: f.size,
                modified: f.modified,
                note: days_ago(f.modified).map(|d| format!("Descargado hace {d} días")),
            })
            .collect();
        if items.is_empty() {
            return vec![];
        }
        items.sort_by_key(|x| std::cmp::Reverse(x.size));
        let mut f = Finding {
            id: "installers:downloads".into(),
            source: "installers".into(),
            title: "Instaladores en Descargas".into(),
            description: format!(
                "Archivos para instalar programas, descargados hace más de {min_age} días. Si el programa ya está instalado, el instalador ya no hace falta."
            ),
            category: Category::Installers,
            safety: Safety::Review,
            action: Action::Trash,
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
