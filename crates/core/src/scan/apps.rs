//! Apps instaladas que casi no usas (solo informativo).

use super::walk::size_of;
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::{now_secs, Os};
use std::path::{Path, PathBuf};

pub struct UnusedApps;

impl Detector for UnusedApps {
    fn id(&self) -> &'static str {
        "unused-apps"
    }
    fn stage(&self) -> &'static str {
        "Revisando apps que no usas"
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        if Os::current() != Os::Macos {
            // Windows y Linux: pendiente (ver docs/roadmap.md). ¡Se aceptan contribuciones!
            return vec![];
        }
        let idle_days = ctx.config.app_idle_days;
        let mut apps: Vec<PathBuf> = Vec::new();
        for dir in [PathBuf::from("/Applications"), crate::platform::home().join("Applications")] {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "app") {
                    apps.push(p);
                } else if p.is_dir() {
                    // Carpetas como /Applications/Autodesk/AutoCAD 2027/*.app
                    for sub in walkdir::WalkDir::new(&p).max_depth(2).into_iter().flatten() {
                        if sub.path().extension().is_some_and(|x| x == "app") {
                            apps.push(sub.into_path());
                        }
                    }
                }
            }
        }
        let n = apps.len().max(1);
        let mut items = Vec::new();
        for (i, app) in apps.iter().enumerate() {
            if ctx.cancelled() {
                break;
            }
            let name = app.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if name.starts_with("Remove ") || name.contains("Uninstall") {
                continue;
            }
            ctx.report(name.clone(), i as f32 / n as f32);
            let last = last_used_macos(app);
            let days = last.map(|l| now_secs().saturating_sub(l) / 86_400);
            if days.is_some_and(|d| d < idle_days) {
                continue;
            }
            let size = size_of(app, Some(ctx), &[]);
            if size < 100_000_000 {
                continue;
            }
            let note = match days {
                Some(d) => format!("Última vez abierta hace {d} días"),
                None => "No hay registro de que la hayas abierto".into(),
            };
            items.push(Item { path: app.clone(), size, modified: last, note: Some(note) });
        }
        if items.is_empty() {
            return vec![];
        }
        items.sort_by_key(|x| std::cmp::Reverse(x.size));
        let mut f = Finding {
            id: "apps:unused".into(),
            source: "unused-apps".into(),
            title: "Apps que casi no usas".into(),
            description: format!(
                "Apps de más de 100 MB sin abrir en {idle_days} días o más. Vernadisk no las desinstala: si ya no las necesitas, arrástralas a la Papelera desde Aplicaciones."
            ),
            category: Category::Apps,
            safety: Safety::Info,
            action: Action::None,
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

/// Fecha de último uso según Spotlight; si no hay, la última vez que se ejecutó el binario.
fn last_used_macos(app: &Path) -> Option<u64> {
    let out = std::process::Command::new("mdls").args(["-raw", "-name", "kMDItemLastUsedDate"]).arg(app).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    if let Some(t) = parse_mdls_date(&s) {
        return Some(t);
    }
    let exe = std::fs::read_dir(app.join("Contents/MacOS")).ok()?.flatten().next()?.path();
    let meta = std::fs::metadata(exe).ok()?;
    meta.accessed().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// "2026-11-27 18:52:01 +0000" → segundos Unix.
fn parse_mdls_date(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.len() < 19 || s.starts_with('(') {
        return None;
    }
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (num(0, 4)?, num(5, 7)?, num(8, 10)?, num(11, 13)?, num(14, 16)?, num(17, 19)?);
    // Días desde 1970 (algoritmo de Howard Hinnant).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + se).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_mdls() {
        assert_eq!(super::parse_mdls_date("1970-01-02 00:00:00 +0000"), Some(86_400));
        assert_eq!(super::parse_mdls_date("2026-11-27 18:52:01 +0000"), Some(1_795_805_521));
        assert_eq!(super::parse_mdls_date("(null)"), None);
    }
}
