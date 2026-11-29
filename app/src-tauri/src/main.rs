// Oculta la consola en Windows en versiones release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use vernadisk_core::{clean, disks, platform, recipes, scan, Config, Finding, ScanReport};

/// Elementos por hallazgo que viajan a la interfaz (el resto se queda en el motor).
const MAX_ITEMS_UI: usize = 300;

#[derive(Default)]
struct AppState {
    report: Mutex<Option<ScanReport>>,
    cancel: Mutex<Option<Arc<AtomicBool>>>,
}

#[derive(Serialize, Clone)]
struct UiFinding {
    #[serde(flatten)]
    finding: Finding,
    item_count: usize,
}

#[derive(Serialize, Clone)]
struct UiReport {
    findings: Vec<UiFinding>,
    duration_ms: u64,
    files_seen: u64,
    errors: Vec<String>,
    cancelled: bool,
}

fn to_ui(r: &ScanReport) -> UiReport {
    UiReport {
        findings: r
            .findings
            .iter()
            .map(|f| {
                let mut f2 = f.clone();
                let n = f2.items.len();
                f2.items.truncate(MAX_ITEMS_UI);
                UiFinding { finding: f2, item_count: n }
            })
            .collect(),
        duration_ms: r.duration_ms,
        files_seen: r.files_seen,
        errors: r.errors.clone(),
        cancelled: r.cancelled,
    }
}

#[tauri::command]
fn get_volumes() -> Vec<disks::Volume> {
    disks::volumes()
}

#[tauri::command]
async fn get_physical_disks() -> Result<Vec<disks::PhysicalDisk>, String> {
    tauri::async_runtime::spawn_blocking(disks::physical_disks).await.map_err(|e| e.to_string())?
}

#[derive(serde::Deserialize, Default)]
struct ScanOptions {
    /// Analizar solo esta memoria o disco externo (punto de montaje).
    volume: Option<String>,
    /// Ejecutar solo estos detectores (p. ej. ["duplicates"]).
    only: Option<Vec<String>>,
}

#[tauri::command]
fn start_scan(app: AppHandle, state: State<'_, AppState>, options: Option<ScanOptions>) -> Result<(), String> {
    let opts = options.unwrap_or_default();
    let mut cfg = Config::load();
    if let Some(v) = opts.volume {
        // Solo se aceptan volúmenes externos conectados, nunca rutas sueltas.
        let vol = vernadisk_core::removable::list().into_iter().find(|x| x.mount == v).ok_or("esa memoria ya no está conectada")?;
        cfg.scan_roots = Some(vec![std::path::PathBuf::from(vol.mount)]);
    }
    cfg.only_detectors = opts.only;
    let cancel = Arc::new(AtomicBool::new(false));
    *state.cancel.lock().unwrap() = Some(cancel.clone());
    std::thread::spawn(move || {
        let (recipes, _) = recipes::load_all(None);
        let last = Mutex::new(std::time::Instant::now() - std::time::Duration::from_secs(1));
        let report = scan::run(&cfg, &recipes, cancel, &|p| {
            // Máximo ~12 actualizaciones por segundo hacia la interfaz.
            let mut l = last.lock().unwrap();
            if l.elapsed().as_millis() >= 80 {
                *l = std::time::Instant::now();
                let _ = app.emit("scan-progress", &p);
            }
        });
        let ui = to_ui(&report);
        use tauri::Manager;
        *app.state::<AppState>().report.lock().unwrap() = Some(report);
        let _ = app.emit("scan-done", &ui);
    });
    Ok(())
}

#[tauri::command]
fn cancel_scan(state: State<'_, AppState>) {
    if let Some(c) = state.cancel.lock().unwrap().as_ref() {
        c.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn clean_selected(app: AppHandle, selection: Vec<clean::Selection>) -> Result<clean::CleanResult, String> {
    let report = {
        use tauri::Manager;
        let st = app.state::<AppState>();
        let g = st.report.lock().unwrap();
        g.clone().ok_or("Primero analiza el disco.")?
    };
    let app2 = app.clone();
    let use_trash = Config::load().use_trash;
    let res = tauri::async_runtime::spawn_blocking(move || {
        clean::clean(&report, &selection, use_trash, &|frac, path| {
            let _ = app2.emit("clean-progress", serde_json::json!({ "fraction": frac, "path": path }));
        })
    })
    .await
    .map_err(|e| e.to_string())?;
    {
        use tauri::Manager;
        // Los elementos ya limpiados no deben poder limpiarse dos veces.
        *app.state::<AppState>().report.lock().unwrap() = None;
    }
    Ok(res)
}

#[derive(Serialize)]
struct RecipeInfo {
    id: String,
    name: String,
    description: String,
    safety: vernadisk_core::Safety,
    category: vernadisk_core::Category,
    author: Option<String>,
    community: bool,
    applies: bool,
    enabled: bool,
    os: Vec<platform::Os>,
    file: Option<String>,
}

#[derive(Serialize)]
struct RecipesView {
    recipes: Vec<RecipeInfo>,
    errors: Vec<recipes::RecipeError>,
    folder: String,
}

#[tauri::command]
fn list_recipes() -> RecipesView {
    let cfg = Config::load();
    let (rs, errors) = recipes::load_all(None);
    let recipes = rs
        .into_iter()
        .map(|r| {
            let mut os: Vec<_> = r.recipe.targets.iter().flat_map(|t| {
                if t.os.is_empty() { vec![platform::Os::Macos, platform::Os::Windows, platform::Os::Linux] } else { t.os.clone() }
            }).collect();
            os.sort_by_key(|o| *o as u8);
            os.dedup();
            RecipeInfo {
                enabled: !cfg.disabled_recipes.contains(&r.recipe.id),
                id: r.recipe.id,
                name: r.recipe.name,
                description: r.recipe.description,
                safety: r.recipe.safety,
                category: r.recipe.category,
                author: r.recipe.author,
                community: r.origin == vernadisk_core::Origin::CommunityRecipe,
                applies: r.applies,
                os,
                file: r.file.map(|f| f.display().to_string()),
            }
        })
        .collect();
    RecipesView { recipes, errors, folder: recipes::community_dir().display().to_string() }
}

#[tauri::command]
fn set_recipe_enabled(id: String, enabled: bool) -> Result<(), String> {
    let mut cfg = Config::load();
    cfg.disabled_recipes.retain(|x| x != &id);
    if !enabled {
        cfg.disabled_recipes.push(id);
    }
    cfg.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_config() -> Config {
    Config::load()
}

#[tauri::command]
fn save_config(config: Config) -> Result<(), String> {
    config.save().map_err(|e| e.to_string())
}

#[tauri::command]
fn open_recipes_folder() -> Result<(), String> {
    let dir = recipes::community_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let readme = dir.join("LEEME.txt");
    if !readme.exists() {
        let _ = std::fs::write(
            &readme,
            "Pon aquí archivos .toml con recetas de Vernadisk.\n\
             Vuelve a abrir la pestaña Recetas para verlas.\n\
             Guía: docs/recetas.md en el repositorio de Vernadisk.\n",
        );
    }
    platform::reveal(&readme).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    platform::reveal(std::path::Path::new(&path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_partition_tool() -> Result<(), String> {
    platform::open_partition_tool().map_err(|e| format!("No se encontró la herramienta de discos del sistema ({e})"))
}

#[tauri::command]
fn get_history() -> Vec<clean::HistoryEntry> {
    clean::history()
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({ "version": vernadisk_core::VERSION, "os": platform::Os::current(), "home": platform::home() })
}

#[tauri::command]
fn permission_status() -> vernadisk_core::permissions::PermissionStatus {
    vernadisk_core::permissions::status()
}

#[tauri::command]
fn open_permission_settings() -> Result<(), String> {
    vernadisk_core::permissions::open_settings().map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_health() -> Result<Vec<vernadisk_core::health::DiskHealth>, String> {
    tauri::async_runtime::spawn_blocking(vernadisk_core::health::all).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn list_removables() -> Vec<disks::Volume> {
    vernadisk_core::removable::list()
}

#[tauri::command]
async fn eject_volume(mount: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || vernadisk_core::removable::eject(&mount)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_store() -> Result<vernadisk_core::store::StoreView, String> {
    let url = Config::load().catalog();
    tauri::async_runtime::spawn_blocking(move || vernadisk_core::store::view(&url)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn install_plugin(id: String) -> Result<(), String> {
    let url = Config::load().catalog();
    tauri::async_runtime::spawn_blocking(move || vernadisk_core::store::install(&url, &id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn uninstall_plugin(id: String) -> Result<(), String> {
    vernadisk_core::store::uninstall(&id)
}

#[tauri::command]
fn install_plugin_file(path: String) -> Result<String, String> {
    vernadisk_core::store::install_file(std::path::Path::new(&path))
}

#[tauri::command]
fn check_plugin_file(path: String) -> Result<String, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    recipes::Recipe::parse(&text).map(|r| r.name)
}

#[tauri::command]
fn publish_plugin(path: String) -> Result<(), String> {
    let url = vernadisk_core::store::publish_url(std::path::Path::new(&path))?;
    platform::open_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    platform::open_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
async fn trash_size() -> Option<u64> {
    tauri::async_runtime::spawn_blocking(clean::trash_size).await.ok().flatten()
}

#[tauri::command]
async fn empty_trash() -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(clean::empty_trash).await.map_err(|e| e.to_string())?
}

fn main() {
    // Windows: si el instalador dejó la tarea elevada, ábrete por ella (sin aviso de UAC).
    if vernadisk_core::permissions::relaunch_elevated_if_possible() {
        return;
    }
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_volumes,
            get_physical_disks,
            start_scan,
            cancel_scan,
            clean_selected,
            list_recipes,
            set_recipe_enabled,
            get_config,
            save_config,
            open_recipes_folder,
            reveal,
            open_partition_tool,
            get_history,
            app_info,
            permission_status,
            open_permission_settings,
            get_health,
            list_removables,
            eject_volume,
            get_store,
            install_plugin,
            uninstall_plugin,
            install_plugin_file,
            check_plugin_file,
            publish_plugin,
            open_url,
            trash_size,
            empty_trash,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar Vernadisk");
}
