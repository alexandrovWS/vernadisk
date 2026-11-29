//! `vernadisk` — la versión de línea de comandos.
//!
//! Útil para servidores, scripts y para quien escribe recetas.

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use vernadisk_core::{clean, disks, recipes, scan, Config, Safety};

const HELP: &str = "\
vernadisk — limpia y entiende tu disco

USO:
  vernadisk scan [--json] [--volume <ruta>]  Analiza (no borra nada); --volume: una memoria USB
  vernadisk clean --safe --yes      Borra solo lo marcado como «seguro»
  vernadisk disks [--json]          Discos, volúmenes y particiones
  vernadisk recipes                 Lista las recetas cargadas
  vernadisk recipe-check <archivo>  Valida una receta antes de compartirla
  vernadisk catalog-index [carpeta] Genera index.json de la tienda
  vernadisk health                  Salud de los discos (JSON)
  vernadisk --version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    match args.first().map(String::as_str) {
        Some("scan") => cmd_scan(has("--json")),
        Some("clean") => cmd_clean(has("--safe"), has("--yes")),
        Some("disks") => cmd_disks(has("--json")),
        Some("health") => {
            println!("{}", serde_json::to_string_pretty(&vernadisk_core::health::all()).unwrap());
            ExitCode::SUCCESS
        }
        Some("recipes") => cmd_recipes(),
        Some("recipe-check") => cmd_check(args.get(1)),
        Some("catalog-index") => {
            let dir = args.get(1).map(String::as_str).unwrap_or("catalog");
            match vernadisk_core::store::build_index(std::path::Path::new(dir)) {
                Ok(idx) => {
                    println!("{}", serde_json::to_string_pretty(&idx).unwrap());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("✗ {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--version") | Some("-V") => {
            println!("vernadisk {}", vernadisk_core::VERSION);
            ExitCode::SUCCESS
        }
        _ => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
    }
}

fn h(b: u64) -> String {
    scan::walk::human(b)
}

fn run_scan(quiet: bool) -> vernadisk_core::ScanReport {
    let mut cfg = Config::load();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--volume") {
        cfg.scan_roots = args.get(i + 1).map(|p| vec![std::path::PathBuf::from(p)]);
    }
    let (recipes, errors) = recipes::load_all(None);
    for e in &errors {
        eprintln!("receta inválida {}: {}", e.file, e.error);
    }
    let last = std::sync::Mutex::new(String::new());
    scan::run(&cfg, &recipes, Arc::new(AtomicBool::new(false)), &|p| {
        if quiet {
            return;
        }
        let mut l = last.lock().unwrap();
        if *l != p.stage {
            eprintln!("· {}", p.stage);
            *l = p.stage.clone();
        }
    })
}

fn cmd_scan(json: bool) -> ExitCode {
    let r = run_scan(json);
    if json {
        println!("{}", serde_json::to_string_pretty(&r).unwrap());
        return ExitCode::SUCCESS;
    }
    for (safety, label) in [(Safety::Safe, "SEGURO DE BORRAR"), (Safety::Review, "REVISA TÚ"), (Safety::Info, "PARA QUE LO SEPAS")] {
        let fs: Vec<_> = r.findings.iter().filter(|f| f.safety == safety).collect();
        if fs.is_empty() {
            continue;
        }
        println!("\n{label} — {}", h(r.total(safety)));
        for f in fs {
            let mark = if f.preselected { "[x]" } else { "[ ]" };
            println!("  {mark} {:>9}  {}  ({} elementos)", h(f.size), f.title, f.items.len());
            for w in &f.warnings {
                println!("                ⚠ {w}");
            }
        }
    }
    println!(
        "\n{} archivos revisados en {:.1} s. Analizar no borró nada.",
        r.files_seen,
        r.duration_ms as f64 / 1000.0
    );
    for e in &r.errors {
        eprintln!("aviso: {e}");
    }
    ExitCode::SUCCESS
}

fn cmd_clean(safe: bool, yes: bool) -> ExitCode {
    if !safe {
        eprintln!("Por ahora la CLI solo limpia lo seguro: usa `vernadisk clean --safe --yes`.\nPara revisar lo demás, usa la app.");
        return ExitCode::from(2);
    }
    let r = run_scan(false);
    let sel: Vec<clean::Selection> = r
        .findings
        .iter()
        .filter(|f| f.safety == Safety::Safe && f.preselected)
        .map(|f| clean::Selection { finding_id: f.id.clone(), paths: None })
        .collect();
    let total: u64 = r.findings.iter().filter(|f| sel.iter().any(|s| s.finding_id == f.id)).map(|f| f.size).sum();
    if !yes {
        println!("Se borrarían {} de cachés y temporales. Repite con --yes para hacerlo.", h(total));
        return ExitCode::SUCCESS;
    }
    let res = clean::clean(&r, &sel, false, &|_, _| {});
    println!("Liberado: {}  ({} elementos)", h(res.deleted_bytes + res.trashed_bytes), res.deleted + res.trashed);
    for s in res.skipped.iter().take(20) {
        eprintln!("  omitido {} — {}", s.path.display(), s.reason);
    }
    ExitCode::SUCCESS
}

fn cmd_disks(json: bool) -> ExitCode {
    let vols = disks::volumes();
    let phys = disks::physical_disks();
    if json {
        let v = serde_json::json!({ "volumes": vols, "disks": phys.as_ref().ok(), "error": phys.as_ref().err() });
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return ExitCode::SUCCESS;
    }
    println!("VOLÚMENES");
    for v in &vols {
        let used = v.total - v.available;
        println!("  {:<24} {:>9} de {:>9} usados  ({:.0}%)  {} {}", v.mount, h(used), h(v.total), used as f64 * 100.0 / v.total as f64, v.fs, v.kind);
    }
    match phys {
        Ok(ds) => {
            println!("\nDISCOS FÍSICOS");
            for d in ds {
                println!("  {} — {} {}  salud: {}", d.name, h(d.size), if d.ssd == Some(true) { "SSD" } else { "" }, d.health.unwrap_or("—".into()));
                for p in d.partitions {
                    println!("     {:<10} {:>9}  {:<24} {}", p.id, h(p.size), p.kind, p.label.unwrap_or_default());
                }
            }
        }
        Err(e) => eprintln!("No se pudieron leer las particiones: {e}"),
    }
    ExitCode::SUCCESS
}

fn cmd_recipes() -> ExitCode {
    let (rs, errs) = recipes::load_all(None);
    for r in &rs {
        let tag = match r.origin {
            vernadisk_core::Origin::BuiltinRecipe => "oficial  ",
            _ => "comunidad",
        };
        println!("{} {} {:<28} {}", if r.applies { "●" } else { "○" }, tag, r.recipe.id, r.recipe.name);
    }
    for e in &errs {
        eprintln!("✗ {}: {}", e.file, e.error);
    }
    println!("\nRecetas de la comunidad: {}", recipes::community_dir().display());
    ExitCode::SUCCESS
}

fn cmd_check(file: Option<&String>) -> ExitCode {
    let Some(file) = file else {
        eprintln!("Uso: vernadisk recipe-check <archivo.toml>");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("No se pudo leer {file}: {e}");
            return ExitCode::FAILURE;
        }
    };
    match recipes::Recipe::parse(&text) {
        Ok(r) => {
            println!("✓ «{}» es válida.", r.name);
            for t in &r.targets {
                let p = vernadisk_core::platform::expand(&t.path);
                let state = match &p {
                    Some(p) if p.exists() => "existe en esta computadora",
                    Some(_) => "no existe aquí",
                    None => "no aplica aquí",
                };
                println!("  {:?} {} → {}", t.os, t.path, state);
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}
