<p align="center"><img src="assets/banner.png" alt="Vernadisk: tu disco vuelve a florecer" width="100%"></p>

<p align="center">
  <img alt="Versión" src="https://img.shields.io/badge/versi%C3%B3n-0.1.0--beta.2-f2a3b3?style=flat-square">
  <img alt="Licencia" src="https://img.shields.io/badge/licencia-c%C3%B3digo%20visible-1f7a55?style=flat-square">
  <img alt="Plugins" src="https://img.shields.io/badge/plugins-MIT-8ce28c?style=flat-square">
  <img alt="Plataformas" src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux-6ccb77?style=flat-square">
  <img alt="Hecho con Rust y Tauri" src="https://img.shields.io/badge/Rust%20%2B%20Tauri%202-16221c?style=flat-square">
</p>

<p align="center"><strong>Tu disco vuelve a florecer.</strong><br>
Analiza tu disco, te dice qué se puede borrar y qué no, y limpia con un guardián de seguridad.<br>
Para macOS, Windows y Linux. Gratis, con código visible y plugins de la comunidad.</p>

<p align="center"><a href="https://arcaylabs.com/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/arcaylabs/logo-horizontal-blanco.png">
  <img src="assets/arcaylabs/logo-horizontal.png" alt="ARCAYLABS" height="40">
</picture></a><br><sub>DESIGNED BY <a href="https://arcaylabs.com/"><b>ARCAYLABS</b></a></sub></p>

---

<p align="center"><img src="docs/img/inicio.png" alt="Inicio de Vernadisk: botón con el porcentaje del disco y panel de optimización" width="88%"></p>

<table>
  <tr>
    <td width="50%"><img src="docs/img/resultados.png" alt="Resultados del análisis en tres grupos"><p align="center"><sub><b>Resultados claros:</b> seguro, revisa tú y para que lo sepas</sub></p></td>
    <td width="50%"><img src="docs/img/salud.png" alt="Salud del disco al estilo CrystalDiskInfo"><p align="center"><sub><b>Salud del disco:</b> temperatura, vida útil y errores</sub></p></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/tienda.png" alt="Tienda de plugins de la comunidad"><p align="center"><sub><b>Tienda de plugins</b> hecha por la comunidad</sub></p></td>
    <td width="50%"><img src="docs/img/inicio-claro.png" alt="Inicio en tema claro"><p align="center"><sub><b>Tema claro y oscuro</b>, en español e inglés</sub></p></td>
  </tr>
</table>

## Qué hace

El **Inicio** muestra un botón grande con el porcentaje de tu disco (tócalo para analizar), la salud del disco y un **panel de optimización**: limpieza rápida, duplicados, archivos pesados, clips ya usados, apps sin uso, vaciar Papelera, memorias USB y tienda de plugins.

1. **Pulsas «Analizar mi disco».** Analizar nunca borra nada.
2. **Vernadisk ordena lo que encontró en tres grupos:**
   - 🟢 **Seguro de borrar:** cachés, temporales y versiones viejas de apps. Se regeneran solos.
   - 🟡 **Revisa tú:** duplicados, archivos pesados, instaladores, clips de video ya usados. Te explica por qué los sugiere; van a la Papelera.
   - ⚪ **Para que lo sepas:** apps que casi no usas y la Papelera. Vernadisk no los toca.
3. **Eliges y pulsas «Liberar».** Antes te confirma cuánto se borra. Por defecto se borra para siempre (el espacio se libera al instante); en Ajustes puedes elegir mandar tus archivos personales a la Papelera.

### Qué detecta

| Detector | Qué busca |
|---|---|
| **Recetas** | Cachés y restos de apps: navegadores, Spotify, Discord, Slack, CapCut, Adobe, VS Code, npm, pip, Xcode, Fusion 360… ([lista](recipes/)) |
| **Duplicados** | Archivos idénticos byte por byte (huella BLAKE3), no solo con el mismo nombre. Separa las copias en Descargas que ya guardaste en otra carpeta. |
| **Versiones viejas** | Apps que guardan cada versión anterior completa (como Fusion 360, que guarda 11 GB por actualización). Siempre deja la versión activa. |
| **Proyectos de video** | Lee tus proyectos de CapCut y encuentra los clips crudos que ya usaste en un video terminado. |
| **Archivos pesados** | Lo más grande de tus carpetas, con su tipo y antigüedad. |
| **Instaladores** | `.dmg`, `.exe`, `.msi`, `.pkg`, `.deb`… olvidados en Descargas. |
| **Apps sin uso** | Apps grandes que no abres desde hace meses (macOS). |
| **Salud del disco** | Al estilo CrystalDiskInfo: estado, temperatura, vida restante, horas encendido, datos escritos y errores. En Mac lo lee directo del SSD, sin instalar nada. |
| **Memorias USB** | Detecta memorias, tarjetas SD y discos externos al conectarlos; los analiza, limpia la basura oculta (`.Trashes`, `._*`, `.DS_Store`, `$RECYCLE.BIN`) y los expulsa. |
| **Discos** | Volúmenes, discos físicos y particiones. |

### El guardián: por qué es seguro

Ningún detector ni receta borra nada. Solo **proponen**. El borrado lo hace un solo módulo ([`clean.rs`](crates/core/src/clean.rs)), y antes de tocar cada ruta la revisa el guardián ([`safety.rs`](crates/core/src/safety.rs)):

- Nunca toca la raíz, tu carpeta de usuario ni Documentos, Escritorio, Fotos, etc. como carpetas completas.
- Nunca toca zonas del sistema (`/System`, `C:\Windows\System32`, `/usr`…), llaves SSH, llaveros ni iCloud.
- **Nunca borra sesiones ni contraseñas:** salta `Cookies`, `Login Data`, `Local Storage`, etc. Limpiar una caché no te obliga a volver a iniciar sesión.
- Una receta de la comunidad no puede tocar tus archivos personales, salvo carpetas que sean claramente caché.
- No sigue enlaces simbólicos y no limpia una app mientras está abierta.
- Solo borra lo que salió de un análisis: nunca una ruta suelta enviada por la interfaz o un plugin.

## Descargar

Descárgalo desde **[arcaylabs.com](https://arcaylabs.com/)** y baja el archivo de tu sistema:

| Sistema | Archivo |
|---|---|
| macOS 11+ (Apple Silicon e Intel) | `Vernadisk_0.1.0-beta.2_macOS.dmg` |
| Windows 10/11 (64 bits) | `Vernadisk_0.1.0-beta.2_Windows_x64-setup.exe` |
| Ubuntu, Debian, Mint | `Vernadisk_0.1.0-beta.2_Linux_Ubuntu-Debian.deb` |
| Fedora, openSUSE | `Vernadisk_0.1.0-beta.2_Linux_Fedora.rpm` |
| Cualquier Linux | `Vernadisk_0.1.0-beta.2_Linux.AppImage` |

### Permisos (una sola vez)

- **macOS:** Apple no permite que un instalador otorgue permisos de privacidad. La primera vez, Vernadisk te muestra un botón para activar **Acceso total al disco**; con eso ya no pregunta carpeta por carpeta.
- **Windows:** al instalar con el `-setup.exe` apruebas una vez como administrador. El instalador deja una tarea programada para que Vernadisk abra con permisos y limpie archivos de Windows sin volver a mostrar el aviso de UAC. Se borra al desinstalar.
- **Linux:** tus archivos no necesitan permisos especiales.

> **Primera vez:** las versiones todavía no tienen firma digital de Apple ni de Microsoft.
> - **macOS:** clic derecho en Vernadisk → **Abrir** → **Abrir**.
> - **Windows:** en «Windows protegió su PC», pulsa **Más información → Ejecutar de todas formas**.

### Línea de comandos

```bash
vernadisk scan                 # analiza, no borra nada
vernadisk clean --safe --yes   # borra solo lo «seguro»
vernadisk disks                # discos y particiones
vernadisk recipe-check x.toml  # valida una receta
```

## Comunidad: tienda de plugins

Vernadisk está hecho para crecer con su comunidad, como OrcaSlicer con sus perfiles.

**La tienda (pestaña Plugins):** con internet muestra los plugins publicados por la comunidad y se instalan con un clic; sin internet muestra solo los instalados. Cada plugin dice qué carpetas revisa antes de instalarlo, y se verifica su huella SHA-256.

**Publicar un plugin, sin servidores propios:**
1. En **Plugins → Publicar el mío**, arrastra tu `.toml`. Vernadisk lo valida.
2. Pulsa **Publicar en la tienda**: se abre la página oficial de GitHub con tu archivo listo. Inicias sesión ahí (Vernadisk nunca ve tu contraseña) y pulsas «Proponer cambios».
3. El equipo lo revisa y lo aprueba. Un GitHub Action ([`catalog.yml`](.github/workflows/catalog.yml)) valida todo y regenera [`catalog/index.json`](catalog/); aparece en la tienda de todos sin sacar otra versión de la app.

¿Sin GitHub? Usa el formulario «Publicar un plugin» de Issues.

- **Plugins / recetas** (sin programar): un archivo `.toml` le enseña a Vernadisk a limpiar una app nueva. → [Guía de recetas](docs/recetas.md)
- **Detectores** (Rust): para análisis más complejos, como leer proyectos de Premiere o DaVinci. → [CONTRIBUTING.md](CONTRIBUTING.md)
- **Traducciones:** copia el bloque `es` de [`app/ui/i18n.js`](app/ui/i18n.js) y tradúcelo.
- **Interfaz:** HTML, CSS y JS sin compilación. Abre `app/ui/index.html` con un servidor local y funciona con datos de ejemplo, sin Rust.

Lo que viene: [docs/roadmap.md](docs/roadmap.md).

## Compilar desde el código

Requisitos: [Rust](https://rustup.rs) 1.80+, Node 18+ (solo para la CLI de Tauri) y, en Linux, `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`.

```bash
npm install
npm run dev        # app en modo desarrollo
npm run build      # instaladores en target/release/bundle/
cargo test         # pruebas del motor
cargo run -p vernadisk-cli -- scan
```

## Estructura

```
crates/core/     motor: análisis, guardián, limpieza, recetas, discos
crates/cli/      línea de comandos `vernadisk`
app/src-tauri/   app de escritorio (Tauri 2)
app/ui/          interfaz (HTML/CSS/JS)
recipes/         recetas incluidas (.toml)
catalog/         plugins de la tienda + index.json
docs/            guías para la comunidad
```

## Versiones

Vernadisk usa versionado semántico **MAYOR.MENOR.PARCHE**, con sufijo para las pruebas:

- `0.1.0-beta.1` fue la **primera beta**; `0.1.0-beta.2` es la actual. Las siguientes serán `-beta.3`, `-beta.4`…
- `0.1.0` será la primera versión estable; `0.1.1` corrige errores; `0.2.0` agrega funciones; `1.0.0` marca el formato de recetas y la app como estables.

Para publicar: actualiza la versión en `Cargo.toml`, `app/src-tauri/tauri.conf.json` y `package.json`, y sube la etiqueta `v0.1.0-beta.1`. GitHub Actions compila los instaladores y crea un borrador de release (marcado como *pre-release* si lleva sufijo).

## Licencia

Vernadisk tiene **código visible**, no es código abierto. Ver la [licencia completa](LICENSE).

| Puedes | No puedes (sin permiso de ARCAYLABS) |
|---|---|
| Usar Vernadisk gratis, en casa o en el trabajo | Redistribuir la app o versiones modificadas |
| Leer y estudiar el código | Publicar forks, "mods" o apps basadas en el código |
| Compilarlo para probarlo | Usar el nombre Vernadisk, ARCAYLABS o sus logos |
| Proponer mejoras con pull requests | Venderlo o quitar el crédito |
| **Crear y compartir plugins y recetas (MIT)** | |

Las carpetas [`recipes/`](recipes/) y [`catalog/`](catalog/) son **MIT**: tus plugins son tuyos y la comunidad puede reutilizarlos libremente.

---

<p align="center"><a href="https://arcaylabs.com/"><picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/arcaylabs/logo-horizontal-blanco.png">
  <img src="assets/arcaylabs/logo-horizontal.png" alt="ARCAYLABS" height="56">
</picture></a><br><sub>DESIGNED BY <a href="https://arcaylabs.com/"><b>ARCAYLABS</b></a></sub></p>
<p align="center"><sub><b>Vernadisk</b> · Hecho con su comunidad</sub></p>
