//! Memorias USB, tarjetas SD y discos externos.

use crate::disks::{volumes, Volume};
use crate::platform::Os;

/// Volúmenes que se pueden desconectar: memorias, tarjetas y discos externos.
pub fn list() -> Vec<Volume> {
    volumes().into_iter().filter(is_external).collect()
}

fn is_external(v: &Volume) -> bool {
    if v.is_system {
        return false;
    }
    if v.removable {
        return true;
    }
    match Os::current() {
        Os::Macos => v.mount.starts_with("/Volumes/"),
        Os::Linux => v.mount.starts_with("/media/") || v.mount.starts_with("/run/media/") || v.mount.starts_with("/mnt/"),
        Os::Windows => !v.mount.to_uppercase().starts_with("C:"),
    }
}

/// Expulsa un volumen de forma segura. Solo acepta volúmenes externos de la lista.
pub fn eject(mount: &str) -> Result<(), String> {
    if !list().iter().any(|v| v.mount == mount) {
        return Err("ese volumen no es una memoria o disco externo conectado".into());
    }
    let out = match Os::current() {
        Os::Macos => crate::platform::command("diskutil").args(["eject", mount]).output(),
        Os::Linux => crate::platform::command("gio").args(["mount", "-e", mount]).output().or_else(|_| crate::platform::command("umount").arg(mount).output()),
        Os::Windows => {
            let drive = mount.trim_end_matches('\\');
            let script = format!(
                "(New-Object -ComObject Shell.Application).Namespace(17).ParseName('{drive}').InvokeVerb('Eject')"
            );
            crate::platform::command("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script]).output()
        }
    }
    .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "no se pudo expulsar: cierra los archivos abiertos de esa memoria".into() } else { msg })
    }
}
