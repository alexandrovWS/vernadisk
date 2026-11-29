# Hoja de ruta

## v0.1.0-beta.2
- [x] Windows: los comandos del sistema (salud del disco, particiones, memorias, Papelera) ya no abren ventanas de consola

## v0.1.0-beta.1 (primera beta)
- [x] Inicio con botón grande de porcentaje y panel de optimización
- [x] Salud del disco al estilo CrystalDiskInfo (macOS nativo vía IOKit, Windows, Linux y smartctl)
- [x] Memorias USB: detección al conectar, análisis, limpieza de basura oculta y expulsión
- [x] Tienda de plugins con catálogo en línea, instalación verificada y publicación vía GitHub
- [x] Borrado permanente por defecto (Papelera opcional)
- [x] Permisos una sola vez (Acceso total al disco en macOS; tarea elevada en Windows)
- [x] Análisis con recetas, duplicados, archivos pesados, instaladores, proyectos de CapCut, apps sin uso y Papelera
- [x] Guardián de seguridad: solo borra lo que salió de un análisis
- [x] Recetas de la comunidad (`.toml`) con validación
- [x] Discos, volúmenes, particiones y salud SMART (solo lectura)
- [x] Interfaz en español e inglés, modo claro y oscuro
- [x] CLI `vernadisk`
- [x] Instaladores para macOS, Windows y Linux con GitHub Actions

## v0.2
- [ ] Reseñas y número de instalaciones en la tienda
- [ ] Apps sin uso en Windows (registro de desinstalación) y Linux (Flatpak/Snap)
- [ ] Papelera de reciclaje de Windows (tamaño y vaciado)
- [ ] Proyectos de Premiere Pro, DaVinci Resolve y Final Cut Pro
- [ ] Carpetas de código viejas: `node_modules`, `target`, `venv` de proyectos sin cambios en meses
- [ ] Docker, Snap y Flatpak: imágenes y versiones sin usar
- [ ] Recetas traducibles (`name.en`, `description.en`)
- [ ] Mapa visual del disco (treemap)

## v0.3
- [ ] **Particiones:** asistente paso a paso para crear, redimensionar y formatear, con verificación de respaldo previo y simulación antes de aplicar
- [ ] **Detectores como plugins WebAssembly:** código de la comunidad que corre aislado, con permisos declarados (qué carpetas puede leer); solo propone, nunca borra
- [ ] Limpieza programada y aviso cuando el disco pase de cierto %
- [ ] Firma digital de Apple y Microsoft, y actualizaciones automáticas

## Ideas abiertas
- Integración con iCloud / OneDrive / Google Drive: "solo en la nube" para archivos pesados
- Detección de fotos casi idénticas (ráfagas)
- Vista para técnicos: limpiar varias computadoras de un salón o una empresa
