// Motor falso para trabajar en la interfaz desde un navegador, sin Rust.
// Abre app/ui/index.html directamente. Solo se usa si no hay motor de Tauri.
(function () {
  if (window.__TAURI__) return;
  const H = "/Users/ana";
  const listeners = {};
  let usb = [{ name: "KINGSTON", mount: "/Volumes/KINGSTON", fs: "exfat", total: 32e9, available: 21e9, removable: true, kind: "unknown", is_system: false }];
  const installed = new Set();
  const emit = (ev, payload) => (listeners[ev] || []).forEach((cb) => cb({ payload }));
  const it = (path, size, note) => ({ path, size, note });
  const report = {
    duration_ms: 4200, files_seen: 98004, errors: [], cancelled: false,
    findings: [
      { id: "recipe:user-logs", title: "Registros y reportes de fallos", description: "Archivos de registro de hace más de una semana. Solo sirven para diagnosticar problemas viejos.", category: "logs", safety: "safe", action: "delete", origin: "builtin-recipe", size: 107e6, preselected: true, warnings: [], processes: [], item_count: 13, items: [it(H + "/Library/Logs/DiagnosticReports", 80e6), it(H + "/Library/Logs/Adobe", 27e6)] },
      { id: "recipe:capcut-cache", title: "Caché de CapCut", description: "Miniaturas, ondas de audio y efectos descargados. CapCut los regenera. Tus proyectos no se tocan.", category: "cache", safety: "safe", action: "delete", origin: "builtin-recipe", size: 1.1e9, preselected: true, warnings: [], processes: ["CapCut"], item_count: 22, items: [it(H + "/Movies/CapCut/User Data/Cache/effect", 700e6), it(H + "/Movies/CapCut/User Data/Cache/music", 400e6)] },
      { id: "recipe:fusion360-old-versions", title: "Versiones viejas de Autodesk Fusion", description: "Fusion guarda la versión anterior completa cada vez que se actualiza. Se conserva la que usas ahora.", category: "old-versions", safety: "safe", action: "delete", origin: "builtin-recipe", size: 11e9, preselected: true, warnings: [], processes: [], item_count: 1, items: [it(H + "/Library/Application Support/Autodesk/webdeploy/production/5b508d94", 11e9, "Versión anterior")] },
      { id: "recipe:firefox-cache", title: "Caché de Firefox", description: "Copias temporales de páginas web. Tus sesiones y contraseñas no se tocan.", category: "cache", safety: "safe", action: "delete", origin: "builtin-recipe", size: 530e6, preselected: false, warnings: ["Cierra firefox antes de limpiar."], processes: ["firefox"], item_count: 3, items: [it(H + "/Library/Caches/Firefox/Profiles/x.default/cache2", 530e6)] },
      { id: "duplicates:downloads", title: "Copias en Descargas que ya tienes en otra carpeta", description: "Son idénticas, byte por byte, a un archivo que ya guardaste en otra carpeta. La otra copia se queda.", category: "duplicates", safety: "review", action: "trash", origin: "user-file", size: 190e6, preselected: true, warnings: [], processes: [], item_count: 3, items: [it(H + "/Downloads/video-cumpleanos.mp4", 25e6, "Se queda la copia en " + H + "/Documents/video-cumpleanos.mp4"), it(H + "/Downloads/IMG_0347.jpg", 3e6, "Se queda la copia en " + H + "/Documents/Apuntes/IMG_0347.jpg"), it(H + "/Downloads/Reporte final.pdf", 4e6, "Se queda la copia en " + H + "/Documents/Escuela/Reporte final.pdf")] },
      { id: "media:capcut:vlog", title: "Clips del proyecto «Vlog septiembre» (CapCut)", description: "Videos que usa este proyecto, que no editas desde hace 76 días. Si ya exportaste el video final, estos archivos crudos ya cumplieron su función.", category: "media-projects", safety: "review", action: "trash", origin: "user-file", size: 5.1e9, preselected: false, warnings: ["CapCut ya no podrá abrir estos clips. Bórralos solo si el video ya está terminado."], processes: [], item_count: 93, items: [it(H + "/Desktop/VLOG/dji_mimo_0910_005400.MP4", 350e6), it(H + "/Desktop/VLOG/IMG_9381.MOV", 220e6)] },
      { id: "big-files", title: "Archivos muy pesados", description: "Archivos de más de 1 GB en tus carpetas. No son basura por fuerza: revisa si todavía los necesitas.", category: "big-files", safety: "review", action: "trash", origin: "user-file", size: 3.5e9, preselected: false, warnings: [], processes: [], item_count: 2, items: [it(H + "/Documents/Grabación de pantalla 2026-11-20.mov", 1.5e9, "Video · modificado hace 7 días"), it(H + "/Downloads/ubuntu-24.04.iso", 2e9, "Imagen de disco · modificado hace 90 días")] },
      { id: "apps:unused", title: "Apps que casi no usas", description: "Apps de más de 100 MB sin abrir en 180 días o más. Vernadisk no las desinstala.", category: "apps", safety: "info", action: "none", origin: "user-file", size: 1.4e9, preselected: false, warnings: [], processes: [], item_count: 2, items: [it("/Applications/Keynote.app", 474e6, "Última vez abierta hace 920 días"), it("/Applications/Roblox.app", 230e6, "Última vez abierta hace 520 días")] },
    ],
  };
  window.VERNADISK_MOCK = {
    async listen(ev, cb) { (listeners[ev] = listeners[ev] || []).push(cb); },
    async invoke(cmd, args) {
      switch (cmd) {
        case "app_info": return { version: "0.1.0-beta.2", os: "macos", home: H };
        case "permission_status": return { os: "macos", full_disk_access: false, elevated: null };
        case "open_permission_settings": return null;
        case "get_config": return { big_file_mb: 1000, installer_min_age_days: 14, project_idle_days: 14, disabled_detectors: [], disabled_recipes: [], language: "", use_trash: false };
        case "save_config": return null;
        case "get_volumes": return [
          { name: "Macintosh HD", mount: "/", fs: "apfs", total: 245e9, available: 16e9, removable: false, kind: "ssd", is_system: true },
          { name: "Respaldo", mount: "/Volumes/Respaldo", fs: "exfat", total: 1e12, available: 620e9, removable: true, kind: "hdd", is_system: false },
        ];
        case "get_physical_disks": return [{ id: "disk0", name: "APPLE SSD AP0256Z", size: 251e9, ssd: true, health: "Verified", internal: true, partitions: [
          { id: "disk0s1", size: 524e6, kind: "Sistema / recuperación" }, { id: "disk0s2", size: 245e9, kind: "APFS", label: "Macintosh HD", mount: "/" }, { id: "disk0s3", size: 5.4e9, kind: "Sistema / recuperación" }] }];
        case "start_scan": {
          const stages = ["Revisando cachés y restos de apps", "Buscando instaladores viejos", "Buscando archivos duplicados", "Revisando proyectos de video", "Buscando archivos muy pesados"];
          let i = 0;
          const tick = setInterval(() => {
            i++;
            emit("scan-progress", { stage: stages[Math.min(4, Math.floor(i / 6))], detail: H + "/Documents/Proyecto/archivo_" + i + ".mp4", fraction: Math.min(1, i / 30), files_seen: i * 3300 });
            if (i >= 30) { clearInterval(tick); emit("scan-done", report); }
          }, 70);
          return null;
        }
        case "cancel_scan": return null;
        case "get_health": return [{ id: "disk0", model: "APPLE SSD AP0256Q", serial: "0ba01463c4c0f635", firmware: "561.100.", interface: "NVMe", ssd: true, capacity: 251e9, status: "good", reasons: [], temperature_c: 38.9, life_left_pct: 99, available_spare_pct: 100, power_on_hours: 385, power_cycles: 254, unsafe_shutdowns: 10, data_read_bytes: 29.0e12, data_written_bytes: 10.2e12, media_errors: 0, reallocated_sectors: null, trim: true, source: "macos-nvme" }];
        case "list_removables": return usb;
        case "eject_volume": usb = []; return null;
        case "trash_size": return 3.2e9;
        case "empty_trash": return 3.2e9;
        case "get_store": return { online: true, catalog_url: "", error: null, published: [
          { id: "prueba-vernadisk", name: "Plugin de prueba: caché de Vernadisk", description: "Plugin de ejemplo para probar la tienda.", author: "Equipo Vernadisk (prueba)", category: "cache", safety: "safe", os: [], paths: ["~/Library/Caches/org.vernadisk.app"], file: "prueba-vernadisk.toml", sha256: "x", installed: installed.has("prueba-vernadisk"), update_available: false, builtin: false, applies: true },
          { id: "obsidian-cache", name: "Caché de Obsidian", description: "Imágenes y datos temporales de la app de Obsidian. Tus notas no se tocan.", author: "Comunidad Vernadisk", category: "cache", safety: "safe", os: ["macos", "windows", "linux"], paths: ["~/Library/Application Support/obsidian/Cache"], file: "obsidian.toml", sha256: "x", installed: installed.has("obsidian-cache"), update_available: false, builtin: false, applies: true },
          { id: "conda-pkgs", name: "Paquetes descargados de Conda", description: "Copias de paquetes que Conda guarda después de instalar.", author: "Comunidad Vernadisk", category: "dev", safety: "review", os: [], paths: ["~/miniconda3/pkgs"], file: "conda.toml", sha256: "x", installed: false, update_available: false, builtin: false, applies: true },
        ] };
        case "install_plugin": installed.add(args.id); return null;
        case "uninstall_plugin": installed.delete(args.id); return null;
        case "check_plugin_file": return "Mi plugin";
        case "install_plugin_file": return "Mi plugin";
        case "publish_plugin": case "open_url": return null;
        case "clean_selected": {
          for (let k = 1; k <= 10; k++) { await new Promise((r) => setTimeout(r, 60)); emit("clean-progress", { fraction: k / 10, path: H + "/Library/Caches/x" + k }); }
          return { freed: 12.2e9, deleted_bytes: 12.2e9, trashed_bytes: 190e6, deleted: 36, trashed: 3, skipped: [], at: Date.now() / 1000 };
        }
        case "list_recipes": return { folder: H + "/Library/Application Support/vernadisk/recipes", errors: [], recipes: [
          { id: "chrome-cache", name: "Caché de Google Chrome", description: "Copias temporales de páginas, imágenes y videos.", safety: "safe", category: "cache", author: "Vernadisk", community: false, applies: true, enabled: true, os: ["macos", "windows", "linux"] },
          { id: "fusion360-old-versions", name: "Versiones viejas de Autodesk Fusion", description: "Se conserva la versión que usas ahora.", safety: "safe", category: "old-versions", author: "Vernadisk", community: false, applies: true, enabled: true, os: ["macos", "windows"] },
          { id: "davinci-cache", name: "Caché de DaVinci Resolve", description: "Render cache y proxies generados.", safety: "safe", category: "cache", author: "comunidad", community: true, applies: true, enabled: true, os: ["macos", "windows", "linux"] },
          { id: "windows-update-downloads", name: "Descargas de Windows Update ya instaladas", description: "Paquetes que Windows ya instaló.", safety: "safe", category: "cache", author: "Vernadisk", community: false, applies: false, enabled: true, os: ["windows"] },
        ] };
        case "get_history": return [{ at: Date.now() / 1000 - 86400, freed: 15.8e9, trashed_bytes: 0, deleted_bytes: 15.8e9, findings: ["Versiones viejas de Autodesk Fusion", "Caché de CapCut"], skipped: 0 }];
        default: return null;
      }
    },
  };
})();
