//! Recetas: archivos `.toml` que le enseñan a Vernadisk qué se puede limpiar.
//!
//! Cualquiera puede escribir una receta sin programar. El formato completo
//! está documentado en `docs/recetas.md`.

use crate::model::{Category, Origin, Safety};
use crate::platform::Os;
use include_dir::{include_dir, Dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

static BUILTIN: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../recipes");

/// Versión del formato de recetas que entiende este Vernadisk.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Borra lo que hay dentro de la carpeta, pero deja la carpeta.
    #[default]
    Contents,
    /// Borra la carpeta o archivo completo.
    Whole,
    /// Deja las `keep` versiones más nuevas y propone borrar las demás.
    OldVersions,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Sistemas donde aplica. Vacío = todos.
    #[serde(default)]
    pub os: Vec<Os>,
    /// Ruta con `~`, `%VAR%` o `$VAR`. Admite `*` y `**`.
    pub path: String,
    #[serde(default)]
    pub mode: Mode,
    /// Para `old-versions`: cuántas versiones nuevas se conservan.
    #[serde(default = "one")]
    pub keep: usize,
    /// Solo propone elementos sin cambios en estos días.
    #[serde(default)]
    pub min_age_days: u64,
    /// Nombres de archivos o carpetas que se saltan.
    #[serde(default)]
    pub exclude: Vec<String>,
}

fn one() -> usize {
    1
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: Category,
    pub safety: Safety,
    #[serde(default = "format_v")]
    pub format: u32,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    /// Procesos que deben estar cerrados antes de limpiar.
    #[serde(default)]
    pub processes: Vec<String>,
    /// Si se marca de entrada (solo para `safe`). Por defecto sí.
    #[serde(default)]
    pub preselect: Option<bool>,
    /// Texto extra que la interfaz muestra como aviso.
    #[serde(default)]
    pub warning: Option<String>,
    #[serde(rename = "target")]
    pub targets: Vec<Target>,
}

fn format_v() -> u32 {
    FORMAT_VERSION
}

#[derive(Serialize, Clone, Debug)]
pub struct LoadedRecipe {
    pub recipe: Recipe,
    pub origin: Origin,
    /// Archivo de donde se cargó (solo recetas de la comunidad).
    pub file: Option<PathBuf>,
    /// Si aplica a este sistema operativo.
    pub applies: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct RecipeError {
    pub file: String,
    pub error: String,
}

impl Recipe {
    pub fn parse(text: &str) -> Result<Recipe, String> {
        let r: Recipe = toml::from_str(text).map_err(|e| e.to_string())?;
        r.validate()?;
        Ok(r)
    }

    pub fn validate(&self) -> Result<(), String> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 64
            && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return Err(format!("id «{}» inválido: usa minúsculas, números y guiones", self.id));
        }
        if self.format > FORMAT_VERSION {
            return Err(format!(
                "la receta usa el formato {} y este Vernadisk entiende hasta el {}; actualiza la app",
                self.format, FORMAT_VERSION
            ));
        }
        if self.name.trim().is_empty() || self.description.trim().is_empty() {
            return Err("faltan name o description".into());
        }
        if self.safety == Safety::Info {
            return Err("una receta no puede ser «info»: usa safe o review".into());
        }
        if self.targets.is_empty() {
            return Err("la receta no tiene ningún [[target]]".into());
        }
        for t in &self.targets {
            let p = t.path.trim();
            if p.is_empty() {
                return Err("target con path vacío".into());
            }
            if p.contains("..") {
                return Err(format!("path «{p}» no puede contener '..'"));
            }
            let starts_ok = p.starts_with('~') || p.starts_with('%') || p.starts_with('$') || p.starts_with('/');
            if !starts_ok {
                return Err(format!("path «{p}» debe empezar con ~, %VAR%, $VAR o /"));
            }
            if t.mode == Mode::OldVersions && t.keep == 0 {
                return Err("old-versions necesita keep ≥ 1".into());
            }
        }
        Ok(())
    }

    pub fn applies_to(&self, os: Os) -> bool {
        self.targets.iter().any(|t| t.os.is_empty() || t.os.contains(&os))
    }
}

/// Carpeta donde la persona pone recetas de la comunidad.
pub fn community_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(crate::platform::home).join("vernadisk").join("recipes")
}

/// Carga las recetas incluidas y las de la comunidad.
/// Una receta de la comunidad con el mismo `id` que una incluida se ignora.
pub fn load_all(extra_dir: Option<&Path>) -> (Vec<LoadedRecipe>, Vec<RecipeError>) {
    let os = Os::current();
    let mut out = Vec::new();
    let mut errors = Vec::new();
    fn collect<'a>(d: &'a Dir<'a>, out: &mut Vec<&'a include_dir::File<'a>>) {
        out.extend(d.files().filter(|f| f.path().extension().is_some_and(|x| x == "toml")));
        for sub in d.dirs() {
            collect(sub, out);
        }
    }
    let mut files = Vec::new();
    collect(&BUILTIN, &mut files);
    files.sort_by_key(|f| f.path().to_path_buf());
    for file in files {
        let text = file.contents_utf8().unwrap_or_default();
        match Recipe::parse(text) {
            Ok(recipe) => {
                let applies = recipe.applies_to(os);
                out.push(LoadedRecipe { recipe, origin: Origin::BuiltinRecipe, file: None, applies })
            }
            Err(e) => errors.push(RecipeError { file: file.path().display().to_string(), error: e }),
        }
    }
    let dir = extra_dir.map(Path::to_path_buf).unwrap_or_else(community_dir);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
        paths.sort();
        for p in paths {
            let res = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Recipe::parse(&t));
            match res {
                Ok(recipe) => {
                    if out.iter().any(|r| r.recipe.id == recipe.id) {
                        errors.push(RecipeError {
                            file: p.display().to_string(),
                            error: format!("ya existe una receta con id «{}»", recipe.id),
                        });
                        continue;
                    }
                    let applies = recipe.applies_to(os);
                    out.push(LoadedRecipe { recipe, origin: Origin::CommunityRecipe, file: Some(p), applies })
                }
                Err(e) => errors.push(RecipeError { file: p.display().to_string(), error: e }),
            }
        }
    }
    (out, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_recipes_are_valid() {
        let (recipes, errors) = load_all(Some(Path::new("/nonexistent")));
        assert!(errors.is_empty(), "recetas inválidas: {errors:?}");
        assert!(recipes.len() >= 10);
        let mut ids: Vec<_> = recipes.iter().map(|r| r.recipe.id.clone()).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len(), "ids repetidos");
    }

    #[test]
    fn rejects_bad_recipes() {
        assert!(Recipe::parse("id='X'\nname='a'\ndescription='b'\ncategory='cache'\nsafety='safe'\n[[target]]\npath='~/a'").is_err());
        assert!(Recipe::parse("id='x'\nname='a'\ndescription='b'\ncategory='cache'\nsafety='safe'\n[[target]]\npath='relative'").is_err());
        assert!(Recipe::parse("id='x'\nname='a'\ndescription='b'\ncategory='cache'\nsafety='safe'\n[[target]]\npath='~/a/../b'").is_err());
        assert!(Recipe::parse("id='x'\nname='a'\ndescription='b'\ncategory='cache'\nsafety='safe'\nunknown=1\n[[target]]\npath='~/a'").is_err());
        assert!(Recipe::parse("id='x'\nname='a'\ndescription='b'\ncategory='cache'\nsafety='safe'\n[[target]]\npath='~/a'").is_ok());
    }
}
