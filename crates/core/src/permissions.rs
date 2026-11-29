//! Permisos del sistema.
//!
//! - macOS: el instalador no puede otorgar permisos de privacidad (Apple lo
//!   prohíbe). Con «Acceso total al disco» activado una vez, macOS deja de
//!   preguntar carpeta por carpeta.
//! - Windows: el instalador crea una tarea programada con privilegios
//!   elevados (el administrador la aprueba una sola vez al instalar). La app
//!   se relanza por esa tarea y ya no muestra el aviso de UAC.
//! - Linux: tus archivos no requieren permisos especiales.

use crate::platform::{home, Os};
use serde::Serialize;

/// Nombre de la tarea programada que crea el instalador de Windows.
pub const WINDOWS_TASK: &str = "Vernadisk";
/// Argumento con el que la tarea abre la app ya elevada.
pub const ELEVATED_ARG: &str = "--elevated";

#[derive(Serialize, Clone, Debug)]
pub struct PermissionStatus {
    pub os: Os,
    /// macOS: si tiene «Acceso total al disco». `None` en otros sistemas.
    pub full_disk_access: Option<bool>,
    /// Windows: si corre como administrador. `None` en otros sistemas.
    pub elevated: Option<bool>,
}

pub fn status() -> PermissionStatus {
    let os = Os::current();
    PermissionStatus {
        os,
        full_disk_access: (os == Os::Macos).then(has_full_disk_access),
        elevated: (os == Os::Windows).then(is_elevated),
    }
}

/// La base de datos de privacidad de macOS solo se puede abrir con Acceso total al disco.
pub fn has_full_disk_access() -> bool {
    let h = home();
    std::fs::File::open(h.join("Library/Application Support/com.apple.TCC/TCC.db")).is_ok()
        || std::fs::read_dir(h.join("Library/Safari")).is_ok()
}

/// Abre la pantalla de ajustes donde se da el permiso.
pub fn open_settings() -> std::io::Result<()> {
    use std::process::Command;
    match Os::current() {
        Os::Macos => Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn()
            .map(|_| ()),
        _ => Ok(()),
    }
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

/// `net session` solo funciona como administrador.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("net");
        c.arg("session").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        hidden(&mut c).status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Windows: si la app no está elevada, intenta relanzarse por la tarea del
/// instalador (sin aviso de UAC). Devuelve `true` si la otra instancia arrancó
/// y esta debe cerrarse.
pub fn relaunch_elevated_if_possible() -> bool {
    #[cfg(windows)]
    {
        if std::env::args().any(|a| a == ELEVATED_ARG) || is_elevated() {
            return false;
        }
        let mut c = std::process::Command::new("schtasks");
        c.args(["/Run", "/TN", WINDOWS_TASK]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        hidden(&mut c).status().map(|s| s.success()).unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
