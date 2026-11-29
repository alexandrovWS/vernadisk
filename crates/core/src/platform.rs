//! Detalles de cada sistema operativo: rutas, variables y procesos.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn mtime_secs(meta: &std::fs::Metadata) -> Option<u64> {
    meta.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Bytes que de verdad ocupa un archivo en disco (cuenta archivos dispersos bien).
pub fn disk_usage(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks() * 512
    }
    #[cfg(not(unix))]
    {
        meta.len()
    }
}

/// Carpetas personales donde vive el contenido de la persona.
pub fn user_content_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = [
        dirs::document_dir(),
        dirs::desktop_dir(),
        dirs::download_dir(),
        dirs::picture_dir(),
        dirs::video_dir(),
        dirs::audio_dir(),
    ]
    .into_iter()
    .flatten()
    .collect();
    v.sort();
    v.dedup();
    v.retain(|p| p != &home());
    v
}

pub fn downloads_dir() -> Option<PathBuf> {
    dirs::download_dir()
}

/// Expande `~`, `%VAR%` (Windows) y `$VAR` / `${VAR}` (Unix) en una ruta de receta.
/// Devuelve `None` si una variable no existe (la ruta no aplica en esta máquina).
pub fn expand(raw: &str) -> Option<PathBuf> {
    let mut s = raw.trim().to_string();
    if s == "~" || s.starts_with("~/") || s.starts_with("~\\") {
        s = format!("{}{}", home().display(), &s[1..]);
    }
    // %VAR%
    while let Some(start) = s.find('%') {
        let rest = &s[start + 1..];
        let end = rest.find('%')?;
        let name = &rest[..end];
        let val = env_or_default(name)?;
        s = format!("{}{}{}", &s[..start], val, &rest[end + 1..]);
    }
    // ${VAR} y $VAR
    while let Some(start) = s.find('$') {
        let rest = &s[start + 1..];
        let (name, consumed) = if let Some(r) = rest.strip_prefix('{') {
            let end = r.find('}')?;
            (r[..end].to_string(), end + 2)
        } else {
            let n: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if n.is_empty() {
                break;
            }
            let l = n.len();
            (n, l)
        };
        let val = env_or_default(&name)?;
        s = format!("{}{}{}", &s[..start], val, &rest[consumed..]);
    }
    let p = PathBuf::from(s.replace('\\', std::path::MAIN_SEPARATOR_STR));
    if p.is_absolute() {
        Some(p)
    } else {
        None
    }
}

fn env_or_default(name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(name) {
        if !v.is_empty() {
            return Some(v);
        }
    }
    let h = home();
    let d = match name {
        "XDG_CACHE_HOME" => h.join(".cache"),
        "XDG_CONFIG_HOME" => h.join(".config"),
        "XDG_DATA_HOME" => h.join(".local/share"),
        "HOME" | "USERPROFILE" => h,
        "TMPDIR" | "TEMP" | "TMP" => std::env::temp_dir(),
        "LOCALAPPDATA" => dirs::data_local_dir()?,
        "APPDATA" => dirs::data_dir()?,
        _ => return None,
    };
    Some(d.to_string_lossy().into_owned())
}

/// Nombres de procesos que están corriendo ahora (en minúsculas, sin `.exe`).
pub fn running_processes() -> std::collections::HashSet<String> {
    use sysinfo::{ProcessRefreshKind, RefreshKind, System};
    let Ok(sys) = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing())) else {
        return Default::default();
    };
    sys.processes().values().map(|p| normalize_proc(&p.name().to_string_lossy())).collect()
}

pub fn normalize_proc(name: &str) -> String {
    name.trim().trim_end_matches(".exe").trim_end_matches(".EXE").to_lowercase()
}

/// Muestra un archivo en el Finder / Explorador / gestor de archivos.
pub fn reveal(path: &Path) -> std::io::Result<()> {
    use std::process::Command;
    match Os::current() {
        Os::Macos => Command::new("open").arg("-R").arg(path).spawn().map(|_| ()),
        Os::Windows => Command::new("explorer").arg(format!("/select,{}", path.display())).spawn().map(|_| ()),
        Os::Linux => {
            let dir = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
            Command::new("xdg-open").arg(dir).spawn().map(|_| ())
        }
    }
}

/// Abre la herramienta de particiones del sistema.
pub fn open_partition_tool() -> std::io::Result<()> {
    use std::process::Command;
    match Os::current() {
        Os::Macos => Command::new("open").args(["-a", "Disk Utility"]).spawn().map(|_| ()),
        Os::Windows => Command::new("mmc").arg("diskmgmt.msc").spawn().map(|_| ()),
        Os::Linux => Command::new("gnome-disks")
            .spawn()
            .or_else(|_| Command::new("gparted").spawn())
            .or_else(|_| Command::new("partitionmanager").spawn())
            .map(|_| ()),
    }
}

/// Abre una dirección web en el navegador predeterminado.
pub fn open_url(url: &str) -> std::io::Result<()> {
    use std::process::Command;
    if !url.starts_with("https://") {
        return Err(std::io::Error::other("solo se abren direcciones https"));
    }
    match Os::current() {
        Os::Macos => Command::new("open").arg(url).spawn().map(|_| ()),
        Os::Windows => Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn().map(|_| ()),
        Os::Linux => Command::new("xdg-open").arg(url).spawn().map(|_| ()),
    }
}

/// Crea un comando del sistema que en Windows corre **sin abrir ventana de consola**.
/// Úsalo siempre para herramientas de consola (PowerShell, diskutil, smartctl…);
/// las apps con ventana propia (Explorador, navegador) pueden usar `Command::new`.
pub fn command(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(test)]
mod tests {
    /// En Windows, `Command::new` abre una ventana de consola. Todo comando de
    /// consola debe crearse con `platform::command`. Solo se permiten apps con
    /// ventana propia (Explorador, navegador, ajustes del sistema).
    #[test]
    fn console_commands_use_hidden_helper() {
        let allowed = ["\"open\"", "\"explorer\"", "\"xdg-open\"", "\"mmc\"", "\"gnome-disks\"", "\"gparted\"", "\"partitionmanager\"", "\"rundll32\"", "(program)"];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for e in walkdir::WalkDir::new(&src).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")) {
            let text = std::fs::read_to_string(e.path()).unwrap();
            for (n, line) in text.lines().enumerate() {
                if let Some(i) = line.find("Command::new(") {
                    let rest = &line[i + 13..];
                    if line.trim_start().starts_with("//") || line.contains("\"Command::new(") {
                        continue;
                    }
                    assert!(
                        allowed.iter().any(|a| rest.starts_with(a.trim_start_matches('('))),
                        "{}:{} usa Command::new; usa platform::command para que no abra consola en Windows",
                        e.path().display(),
                        n + 1
                    );
                }
            }
        }
    }
}
