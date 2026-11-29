//! El guardián: valida cada ruta justo antes de borrarla.
//!
//! Ninguna receta, detector o plugin borra nada por su cuenta. Solo proponen
//! rutas; el borrado lo hace `clean.rs` y siempre pasa por `Guard::check`.
//! Si una regla de aquí rechaza una ruta, no se toca, venga de donde venga.

use crate::model::Origin;
use crate::platform::{home, user_content_dirs};
use std::path::{Component, Path, PathBuf};

/// Nombres que nunca se borran: sesiones, contraseñas, llaves.
/// Así limpiar una caché nunca te obliga a volver a iniciar sesión.
pub const PROTECTED_NAMES: &[&str] = &[
    "Cookies",
    "Cookies-journal",
    "Login Data",
    "Login Data-journal",
    "Web Data",
    "Local State",
    "Local Storage",
    "Session Storage",
    "IndexedDB",
    "Bookmarks",
    "Preferences",
    "key4.db",
    "logins.json",
    "cookies.sqlite",
    "Keychains",
    ".ssh",
    ".gnupg",
    ".aws",
    ".kube",
    "wallet.dat",
];

/// Palabras que indican contenido regenerable dentro de una carpeta personal.
const CACHE_HINTS: &[&str] = &["cache", "caches", "temp", "tmp", "logs", "log", "shadercache", "gpucache"];

pub struct Guard {
    home: PathBuf,
    /// Volúmenes externos que la persona eligió analizar (memorias, discos).
    extra_roots: Vec<PathBuf>,
    user_dirs: Vec<PathBuf>,
    allowed_roots: Vec<PathBuf>,
    forbidden_prefixes: Vec<PathBuf>,
}

impl Default for Guard {
    fn default() -> Self {
        Self::new()
    }
}

impl Guard {
    pub fn new() -> Self {
        let home = home();
        let mut allowed_roots = vec![home.clone(), std::env::temp_dir()];
        let mut forbidden = vec![
            home.join(".ssh"),
            home.join(".gnupg"),
            home.join("Library/Keychains"),
            home.join("Library/Mobile Documents"),
        ];
        if cfg!(target_os = "macos") {
            allowed_roots.push(PathBuf::from("/Library/Caches"));
            allowed_roots.push(PathBuf::from("/private/var/folders"));
            forbidden.extend(["/System", "/usr", "/bin", "/sbin", "/private/etc", "/Library/Keychains"].map(PathBuf::from));
        } else if cfg!(windows) {
            let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            let win = PathBuf::from(win);
            allowed_roots.push(win.join("Temp"));
            allowed_roots.push(win.join("SoftwareDistribution").join("Download"));
            allowed_roots.push(win.join("Logs"));
            if let Ok(pd) = std::env::var("ProgramData") {
                allowed_roots.push(PathBuf::from(pd));
            }
            forbidden.push(win.join("System32"));
            forbidden.push(win.join("WinSxS"));
        } else {
            allowed_roots.push(PathBuf::from("/var/tmp"));
            allowed_roots.push(PathBuf::from("/var/cache"));
            forbidden.extend(["/usr", "/bin", "/sbin", "/etc", "/boot", "/proc", "/sys", "/dev"].map(PathBuf::from));
        }
        Guard { home, extra_roots: vec![], user_dirs: user_content_dirs(), allowed_roots, forbidden_prefixes: forbidden }
    }

    /// Acepta también rutas dentro de estos volúmenes externos (nunca su raíz).
    pub fn with_roots(mut self, roots: Vec<PathBuf>) -> Self {
        self.extra_roots = roots;
        self
    }

    /// `Ok(())` si la ruta se puede borrar desde este origen. Si no, el motivo.
    pub fn check(&self, path: &Path, origin: Origin) -> Result<(), String> {
        if !path.is_absolute() {
            return Err("ruta no absoluta".into());
        }
        if path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err("la ruta contiene '..'".into());
        }
        let meta = std::fs::symlink_metadata(path).map_err(|e| format!("no existe: {e}"))?;
        if meta.file_type().is_symlink() && meta.is_dir() {
            return Err("es un enlace simbólico a una carpeta".into());
        }
        if let Some(root) = self.extra_roots.iter().find(|r| path.starts_with(r)) {
            if path == root {
                return Err("es la raíz de la memoria".into());
            }
            return protected_name(path).map_or(Ok(()), |n| Err(format!("contiene datos protegidos ({n})")));
        }
        // Profundidad mínima: nunca algo como /Users o C:\Users\ana.
        let depth = path.components().filter(|c| matches!(c, Component::Normal(_))).count();
        if depth < 3 {
            return Err("ruta demasiado cerca de la raíz".into());
        }
        if path == self.home || self.user_dirs.iter().any(|d| d == path) {
            return Err("es una carpeta principal del usuario".into());
        }
        if self.forbidden_prefixes.iter().any(|f| path.starts_with(f)) {
            return Err("zona protegida del sistema".into());
        }
        if !self.allowed_roots.iter().any(|r| path.starts_with(r)) {
            return Err("fuera de las carpetas que Vernadisk puede limpiar".into());
        }
        if let Some(name) = protected_name(path) {
            return Err(format!("contiene datos protegidos ({name})"));
        }
        match origin {
            Origin::BuiltinRecipe => Ok(()),
            Origin::CommunityRecipe => {
                // Una receta de la comunidad solo entra a Documentos, Escritorio, etc.
                // si la ruta es claramente una caché o temporales.
                if self.in_user_dir(path) && !looks_like_cache(path) {
                    Err("receta de la comunidad intentando borrar archivos personales".into())
                } else {
                    Ok(())
                }
            }
            Origin::UserFile => {
                if meta.is_dir() && !self.in_user_dir(path) {
                    return Err("carpeta fuera de tus carpetas personales".into());
                }
                Ok(())
            }
        }
    }

    pub fn in_user_dir(&self, path: &Path) -> bool {
        self.user_dirs.iter().any(|d| path.starts_with(d))
    }
}

fn protected_name(path: &Path) -> Option<&'static str> {
    path.components().find_map(|c| match c {
        Component::Normal(n) => PROTECTED_NAMES.iter().copied().find(|p| n.to_string_lossy() == *p),
        _ => None,
    })
}

fn looks_like_cache(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(n) => {
            let n = n.to_string_lossy().to_lowercase();
            CACHE_HINTS.iter().any(|h| n == *h || n.ends_with(&format!(" {h}")) || n.ends_with(&format!("_{h}")))
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_root_home_and_user_dirs() {
        let g = Guard::new();
        assert!(g.check(Path::new("/"), Origin::BuiltinRecipe).is_err());
        assert!(g.check(&home(), Origin::BuiltinRecipe).is_err());
        if let Some(d) = dirs::document_dir() {
            assert!(g.check(&d, Origin::UserFile).is_err());
        }
    }

    #[test]
    fn rejects_relative_and_parent() {
        let g = Guard::new();
        assert!(g.check(Path::new("foo/bar"), Origin::BuiltinRecipe).is_err());
        let p = home().join("a/../b");
        assert!(g.check(&p, Origin::BuiltinRecipe).is_err());
    }

    #[test]
    fn protects_login_data() {
        let dir = std::env::temp_dir().join("vernadisk-test-guard/Profile/Cookies");
        std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
        std::fs::write(&dir, b"x").unwrap();
        let g = Guard::new();
        let r = g.check(&dir, Origin::BuiltinRecipe);
        assert!(r.unwrap_err().contains("protegidos"));
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("vernadisk-test-guard"));
    }

    #[test]
    fn extra_roots_allow_inside_but_not_root() {
        let root = std::env::temp_dir().join("vernadisk-test-usb");
        let junk = root.join(".Trashes");
        std::fs::create_dir_all(&junk).unwrap();
        let g = Guard::new().with_roots(vec![root.clone()]);
        assert!(g.check(&junk, Origin::UserFile).is_ok());
        assert!(g.check(&root, Origin::UserFile).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cache_hint_detection() {
        assert!(looks_like_cache(Path::new("/u/Movies/CapCut/User Data/Cache/x")));
        assert!(!looks_like_cache(Path::new("/u/Movies/vacaciones/clip.mp4")));
    }
}
