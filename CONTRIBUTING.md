# Cómo contribuir a Vernadisk

¡Gracias! Hay lugar para todo tipo de ayuda:

| Quiero… | Necesito saber | Dónde |
|---|---|---|
| Enseñarle a Vernadisk a limpiar una app | Nada de programación | [docs/recetas.md](docs/recetas.md) → `recipes/` |
| Traducir la app | Otro idioma | `app/ui/i18n.js` |
| Mejorar la interfaz | HTML, CSS, JS | `app/ui/` |
| Crear un detector nuevo | Rust | `crates/core/src/scan/` |
| Reportar un error | — | Issues |

## Reglas que no se negocian

1. **Analizar nunca borra.** Solo `clean.rs` borra, y siempre pasa por `Guard::check`.
2. **Nada que pueda costarle datos a alguien es `safe`.** Si dudas, es `review`.
3. **Nunca tocar sesiones ni contraseñas.** Si agregas un navegador o una app de chat, revisa que `PROTECTED_NAMES` en `safety.rs` cubra sus archivos de sesión.
4. **Los textos los lee cualquier persona.** Nada de jerga: "caché" sí, "artefactos de compilación intermedios" no.

## Preparar el entorno

```bash
# Rust: https://rustup.rs
npm install            # CLI de Tauri
cargo test             # motor + validación de recetas
npm run dev            # app con recarga
```

Solo interfaz, sin Rust: sirve `app/ui/` con cualquier servidor (`python3 -m http.server -d app/ui`). `mock.js` simula el motor con datos de ejemplo.

## Escribir un detector

Un detector implementa el trait `Detector` (`crates/core/src/scan/mod.rs`):

```rust
pub struct MiDetector;

impl Detector for MiDetector {
    fn id(&self) -> &'static str { "mi-detector" }
    fn stage(&self) -> &'static str { "Buscando …" }          // lo que ve la persona
    fn run(&self, ctx: &ScanContext) -> Vec<Finding> {
        // ctx.user_files()  → archivos personales ≥ 1 MB (ya recorridos, no recorras otra vez)
        // ctx.report(texto, 0.0..1.0) → progreso
        // ctx.cancelled()   → la persona canceló
        // ctx.guard.check(ruta, origen) → ¿se podría borrar?
        vec![]
    }
}
```

Regístralo en `detectors()`. El orden importa: si dos detectores proponen el mismo archivo, gana el primero.

Para un **editor de video nuevo** (Premiere, DaVinci, Final Cut), agrega una función a `editors()` en `media_projects.rs` que devuelva los proyectos y los archivos que usan.

## Pull requests

- Una cosa por PR.
- `cargo test` y `cargo clippy` sin errores.
- Explica cómo lo probaste y en qué sistema.
- Al contribuir aceptas las condiciones de la sección 3 de [LICENSE](LICENSE): ARCAYLABS puede usar tu aporte como parte de Vernadisk. Las recetas y plugins (`recipes/`, `catalog/`) se publican bajo MIT.
