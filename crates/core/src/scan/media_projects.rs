//! Clips de video y audio que ya usa un proyecto de edición terminado.
//!
//! Lee los proyectos de CapCut y encuentra qué archivos usan. Si el proyecto
//! lleva tiempo sin editarse, esos clips crudos probablemente ya cumplieron su
//! función (el video ya se exportó). Para agregar otro editor (Premiere,
//! DaVinci, Final Cut), agrega una función como `capcut_projects` en `editors()`.

use super::walk::{days_ago, human};
use super::{Detector, ScanContext};
use crate::model::{Action, Category, Finding, Item, Origin, Safety};
use crate::platform::{disk_usage, expand, mtime_secs, Os};
use regex::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct MediaProjects;

/// Un proyecto de edición y los archivos que usa.
pub struct Project {
    pub editor: &'static str,
    pub name: String,
    pub modified: Option<u64>,
    pub media: BTreeSet<PathBuf>,
}

impl Detector for MediaProjects {
    fn id(&self) -> &'static str {
        "media-projects"
    }
    fn stage(&self) -> &'static str {
        "Revisando proyectos de video"
    }

    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        let min_days = ctx.config.project_idle_days;
        let mut projects: Vec<Project> = editors().into_iter().flat_map(|f| f(ctx)).collect();
        // Más recientes primero: si un clip lo usan dos proyectos, cuenta para el más nuevo.
        projects.sort_by_key(|x| std::cmp::Reverse(x.modified));
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for p in projects {
            let idle = days_ago(p.modified).unwrap_or(0);
            let fresh: Vec<PathBuf> = p.media.into_iter().filter(|m| seen.insert(m.clone())).collect();
            if idle < min_days {
                continue;
            }
            let items: Vec<Item> = fresh
                .into_iter()
                .filter(|m| ctx.guard.in_user_dir(m))
                .filter_map(|m| {
                    let meta = std::fs::metadata(&m).ok()?;
                    meta.is_file().then(|| Item { size: disk_usage(&meta), modified: mtime_secs(&meta), path: m, note: None })
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            let mut f = Finding {
                id: format!("media:{}:{}", p.editor.to_lowercase(), p.name),
                source: "media-projects".into(),
                title: format!("Clips del proyecto «{}» ({})", p.name, p.editor),
                description: format!(
                    "Videos y audios que usa este proyecto, que no editas desde hace {idle} días. Si ya exportaste el video final, estos archivos crudos ya cumplieron su función."
                ),
                category: Category::MediaProjects,
                safety: Safety::Review,
                action: Action::Trash,
                origin: Origin::UserFile,
                size: 0,
                items,
                preselected: false,
                warnings: vec![format!("{} ya no podrá abrir estos clips. Bórralos solo si el video ya está terminado.", p.editor)],
                processes: vec![],
            };
            f.items.sort_by_key(|x| std::cmp::Reverse(x.size));
            f.recompute_size();
            ctx.report(format!("«{}»: {}", p.name, human(f.size)), 0.8);
            out.push(f);
        }
        out
    }
}

type EditorFn = fn(&ScanContext) -> Vec<Project>;

fn editors() -> Vec<EditorFn> {
    vec![capcut_projects]
}

fn media_regex() -> Regex {
    Regex::new(
        r#"(?i)"((?:/|[a-z]:[\\/]{1,2})[^"]+?\.(?:mp4|mov|m4v|mkv|avi|mts|mp3|wav|m4a|aac|flac|webm))""#,
    )
    .unwrap()
}

fn capcut_projects(ctx: &ScanContext) -> Vec<Project> {
    let roots: &[&str] = match Os::current() {
        Os::Macos => &[
            "~/Movies/CapCut/User Data/Projects/com.lveditor.draft",
            "~/Library/Containers/com.lemon.lvoverseas/Data/Movies/CapCut/User Data/Projects/com.lveditor.draft",
        ],
        Os::Windows => &["%LOCALAPPDATA%/CapCut/User Data/Projects/com.lveditor.draft"],
        Os::Linux => &[],
    };
    let re = media_regex();
    let mut out = Vec::new();
    for root in roots.iter().filter_map(|r| expand(r)) {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for d in rd.flatten().filter(|d| d.path().is_dir() && !d.file_name().to_string_lossy().starts_with('.')) {
            if ctx.cancelled() {
                return out;
            }
            let dir = d.path();
            let (name, modified) = capcut_meta(&dir);
            let mut media = BTreeSet::new();
            for e in WalkDir::new(&dir).max_depth(4).into_iter().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "json") && e.metadata().is_ok_and(|m| m.len() < 64_000_000) {
                    if let Ok(text) = std::fs::read_to_string(p) {
                        for c in re.captures_iter(&text) {
                            let raw = c[1].replace("\\\\", "\\").replace("\\/", "/");
                            let pb = PathBuf::from(raw);
                            if !pb.starts_with(&dir) && pb.exists() {
                                media.insert(pb);
                            }
                        }
                    }
                }
            }
            if !media.is_empty() {
                out.push(Project { editor: "CapCut", name, modified, media });
            }
        }
    }
    out
}

fn capcut_meta(dir: &Path) -> (String, Option<u64>) {
    let fallback = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let meta: Option<serde_json::Value> =
        std::fs::read_to_string(dir.join("draft_meta_info.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    let name = meta
        .as_ref()
        .and_then(|m| m.get("draft_name"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or(fallback);
    // tm_draft_modified viene en microsegundos.
    let modified = meta
        .as_ref()
        .and_then(|m| m.get("tm_draft_modified"))
        .and_then(|v| v.as_u64())
        .map(|us| if us > 10_000_000_000_000 { us / 1_000_000 } else { us })
        .or_else(|| std::fs::metadata(dir).ok().and_then(|m| mtime_secs(&m)));
    (name, modified)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regex_finds_unix_and_windows_paths() {
        let re = media_regex();
        let t = r#"{"path":"/Users/a/Desktop/VLOG/clip 1.MP4","x":"C:\\Users\\a\\Videos\\b.mov","y":"not/a/path.mp4"}"#;
        let v: Vec<_> = re.captures_iter(t).map(|c| c[1].to_string()).collect();
        assert_eq!(v.len(), 2);
        assert!(v[0].ends_with("clip 1.MP4"));
    }
}
