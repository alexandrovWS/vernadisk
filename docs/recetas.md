# Guía de recetas

Una receta es un archivo `.toml` que le dice a Vernadisk **qué carpetas de una app se pueden limpiar** y **qué tan seguro es**. No hace falta saber programar.

## Ejemplo completo

```toml
id = "mi-app-cache"                 # único: minúsculas, números y guiones
name = "Caché de Mi App"            # lo que ve la persona
description = "Imágenes temporales. Mi App las vuelve a descargar. No cierra tu sesión."
category = "cache"                  # cache | logs | old-versions | dev | installers | other
safety = "safe"                     # safe | review
author = "Tu nombre"
homepage = "https://miapp.com"      # opcional
processes = ["Mi App", "miapp"]     # opcional: deben estar cerradas para limpiar
preselect = true                    # opcional (solo safe): marcar de entrada
warning = "Texto de aviso extra"    # opcional

[[target]]
os = ["macos"]                      # macos | windows | linux; vacío = todos
path = "~/Library/Caches/com.miapp"
mode = "contents"                   # contents | whole | old-versions
min_age_days = 0                    # solo lo que no cambió en N días
exclude = ["Settings.json"]         # nombres que se saltan

[[target]]
os = ["windows"]
path = "%LOCALAPPDATA%/MiApp/Cache"

[[target]]
os = ["linux"]
path = "$XDG_CACHE_HOME/miapp"
```

## Campos

### `safety`: qué tan seguro es
- **`safe`**: se regenera solo y no hay nada personal. Se **borra para siempre** al limpiar. Úsalo solo para cachés, temporales, registros y versiones viejas.
- **`review`**: puede importarle a la persona (modelos de IA que tardan en bajar, respaldos, cachés que hacen lento el siguiente arranque). Va a la **Papelera** y no se marca de entrada.

Si dudas, usa `review`.

### `mode`: cómo se limpia cada `path`
| Modo | Qué hace | Ejemplo |
|---|---|---|
| `contents` (por defecto) | Propone cada cosa **dentro** de la carpeta; la carpeta se queda. | Cachés |
| `whole` | Propone la carpeta o archivo completo. | `~/.ollama/models` |
| `old-versions` | Mira las subcarpetas, deja las `keep` más nuevas (por fecha) y propone las demás. Nunca propone una subcarpeta a la que apunte un enlace simbólico en la misma carpeta (así marcan muchas apps su versión activa). | Fusion 360, VS Code `CachedData` |

### Rutas
- `~` es tu carpeta de usuario.
- Windows: `%LOCALAPPDATA%`, `%APPDATA%`, `%TEMP%`, `%USERPROFILE%`, `%PROGRAMDATA%`, `%SystemRoot%`.
- Unix: `$HOME`, `$XDG_CACHE_HOME` (por defecto `~/.cache`), `$XDG_CONFIG_HOME`, `$XDG_DATA_HOME`, `$TMPDIR`.
- Comodines: `*` (cualquier nombre) y `**` (cualquier profundidad), p. ej. `%LOCALAPPDATA%/Google/Chrome/User Data/*/Cache`.
- Usa `/` también en Windows.
- No se permite `..`.

## Lo que el guardián nunca deja hacer

Aunque una receta lo pida, Vernadisk **rechaza** estas rutas:
- La raíz, tu carpeta de usuario y Documentos, Escritorio, Descargas, Fotos, Videos y Música como carpetas completas.
- Zonas del sistema, llaves SSH/GPG, llaveros, iCloud Drive.
- Cualquier ruta que contenga `Cookies`, `Login Data`, `Local Storage`, `Bookmarks`, `logins.json`… (sesiones y contraseñas).
- **Recetas de la comunidad:** nada dentro de tus carpetas personales, salvo que la ruta sea claramente caché (contiene `Cache`, `Temp`, `Logs`…).
- Enlaces simbólicos a carpetas.

Las rutas rechazadas aparecen como aviso; la receta no falla.

## Probar tu receta

```bash
vernadisk recipe-check mi-app.toml
```

Te dice si es válida y si cada ruta existe en tu computadora. Luego:

1. Abre Vernadisk → **Recetas** → **Abrir carpeta de recetas**.
2. Copia ahí tu `.toml`.
3. Vuelve a abrir la pestaña Recetas: aparece con la etiqueta **Comunidad**.
4. Analiza y revisa que encuentre lo que esperabas.

## Compartirla con todos

Haz un pull request agregando tu archivo a `recipes/<grupo>/` (`apps`, `browsers`, `dev`, `media`, `system`). Antes:

- [ ] `cargo test` pasa (valida todas las recetas incluidas).
- [ ] La descripción dice en lenguaje sencillo qué es y qué pasa si se borra.
- [ ] Probaste en al menos un sistema y lo dices en el PR.
- [ ] Si borra algo que tarda en recuperarse, usaste `safety = "review"`.

## Versiones del formato

Este documento describe el **formato 1**. Si un día cambia, se agregará `format = 2` y Vernadisk avisará cuando una receta pida un formato más nuevo que el que entiende.
