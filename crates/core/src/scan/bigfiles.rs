//! Archivos muy pesados en tus carpetas personales.

use super::walk::days_ago;
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};

pub struct BigFiles;

impl Detector for BigFiles {
    fn id(&self) -> &'static str {
        "big-files"
    }
    fn stage(&self) -> &'static str {
        "Buscando archivos muy pesados"
    }
    fn weight(&self) -> f32 {
        0.5
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let min = ctx.config.big_file_mb * 1_000_000;
        let mut files: Vec<_> = ctx.user_files().iter().filter(|f| f.size >= min).collect();
        files.sort_by_key(|x| std::cmp::Reverse(x.size));
        let items: Vec<Item> = files
            .into_iter()
            .take(60)
            .map(|f| Item {
                path: f.path.clone(),
                size: f.size,
                modified: f.modified,
                note: Some(kind(&f.path, days_ago(f.modified))),
            })
            .collect();
        if items.is_empty() {
            return vec![];
        }
        let mut f = Finding {
            id: "big-files".into(),
            source: "big-files".into(),
            title: "Archivos muy pesados".into(),
            description: format!(
                "Archivos de más de {} MB en tus carpetas. No son basura por fuerza: revisa si todavía los necesitas o si puedes pasarlos a un disco externo o a la nube.",
                ctx.config.big_file_mb
            ),
            category: Category::BigFiles,
            safety: Safety::Review,
            action: Action::Trash,
            origin: Origin::UserFile,
            size: 0,
            items,
            preselected: false,
            warnings: vec![],
            processes: vec![],
        };
        f.recompute_size();
        vec![f]
    }
}

fn kind(p: &std::path::Path, days: Option<u64>) -> String {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let what = match ext.as_str() {
        "mp4" | "mov" | "m4v" | "mkv" | "avi" | "mts" | "webm" => "Video",
        "vdi" | "vmdk" | "vhd" | "vhdx" | "qcow2" | "img" => "Disco de máquina virtual",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" => "Archivo comprimido",
        "iso" | "dmg" => "Imagen de disco",
        "wav" | "aif" | "aiff" | "flac" => "Audio sin comprimir",
        "psd" | "psb" | "ai" => "Diseño",
        _ => "Archivo",
    };
    match days {
        Some(d) if d >= 1 => format!("{what} · modificado hace {d} días"),
        _ => format!("{what} · modificado hoy"),
    }
}
