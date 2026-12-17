# Rocofile

**Rocofile** es un explorador de archivos moderno y rápido desarrollado en **Rust** con [`eframe`](https://github.com/emilk/egui/tree/master/crates/eframe) / [`egui`](https://github.com/emilk/egui), inspirado en la estética oscura de Libadwaita / GNOME Files. Está diseñado para ofrecer navegación fluida por pestañas, vistas múltiples, previsualización rápida (*QuickLook*) —incluyendo modelos 3D, imágenes, PDF, texto y video— e integración con el sistema de archivos, unidades externas y almacenamiento en la nube.

---

## Características principales

- **Modos de vista**:
  - **Lista** (`List`): vista detallada con columnas ordenables.
  - **Cuadrícula** (`Grid`): miniaturas de archivos e iconos de sistema o personalizados.
  - **Columnas** (`Column`): navegación jerárquica tipo Finder.
- **Navegación por pestañas**: soporte completo para múltiples pestañas, atajos de teclado, menú contextual y apertura con clic central del ratón.
- **QuickLook integrado (`Espacio`)**: previsualización instantánea sin salir del explorador para:
  - **Imágenes**: PNG, JPEG, WebP, BMP, GIF e ICO.
  - **Modelos 3D**: `.obj`, `.stl` y `.3mf` con cámara orbital interactiva.
  - **Documentos y multimedia**: visores integrados para PDF, archivos de texto/código y video.
- **Barra lateral inteligente**:
  - Árbol de carpetas y accesos rápidos.
  - Detección, montaje y desmontaje asíncrono de **unidades y discos**.
  - Acceso a unidades en la nube (**Google Drive** / **OneDrive**).
  - Sistema de **etiquetas** personalizadas para organizar archivos y carpetas.
- **Operaciones de archivo y escritorio**:
  - Copiar, cortar, pegar, renombrar, crear carpetas, mover a la papelera (`trash`) y extraer archivos `.zip`.
  - Arrastrar y soltar (*Drag & Drop*) nativo del sistema operativo.
  - Vigilancia de cambios en el directorio en tiempo real (`notify`).
  - Diálogo **"Abrir con..."** (*Open With*) y ventana de **Propiedades**.
  - Soporte para temas de iconos del sistema, iconos personalizados para carpetas y personalización de apariencia.
- **Multiplataforma**: soporte nativo en **Linux** (Wayland y X11) y **Windows**.

---

## Requisitos previos

- [Rust](https://www.rust-lang.org/tools/install) (edición **2024**, toolchain estable).
- En **Linux**, las dependencias de sistema habituales para compilación de aplicaciones gráficas (`egui` / `wgpu` / Wayland / X11).

---

## Compilación y ejecución

### Ejecución en modo desarrollo

```bash
cargo run
```

### Compilación en modo release

```bash
cargo build --release
```

El binario generado quedará en `target/release/rocofile` (o `rocofile.exe` en Windows).

### Ejecución de pruebas unitarias

```bash
cargo test
```

---

## Instalación en escritorio (Linux)

El proyecto incluye el script [`install-desktop.sh`](install-desktop.sh), que compila el binario en modo release (si aún no existe) e instala el ejecutable, los iconos y el lanzador `.desktop` en tu usuario (`~/.local/bin` y `~/.local/share`):

```bash
./install-desktop.sh
```

---

## Compilación para Windows

### Desde Linux (compilación cruzada)

Puedes usar [`build-windows.sh`](build-windows.sh), que detecta automáticamente `cargo-xwin` (`x86_64-pc-windows-msvc`) o MinGW (`x86_64-pc-windows-gnu`):

```bash
./build-windows.sh
```

### Mediante GitHub Actions

El repositorio cuenta con el flujo [`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml), que ejecuta `cargo test`, compila `rocofile.exe` en `windows-latest` y sube el binario como artefacto descargable.

---

## Estructura del proyecto

```text
├── assets/                 # Iconos de la aplicación y archivo .desktop
├── .github/workflows/      # Flujos de CI (compilación para Windows)
├── src/
│   ├── main.rs             # Punto de entrada y configuración visual de eframe/egui
│   ├── app.rs              # Estado principal de RocofileApp y bucle de eventos
│   ├── config.rs           # Carga y persistencia de configuración
│   ├── os_dnd.rs           # Integración de Drag & Drop con el sistema operativo
│   ├── fs/                 # Escaneo asíncrono, operaciones, papelera, etiquetas,
│   │                       # miniaturas, unidades, nube y watcher de directorios
│   ├── renderer_3d/        # Cámara orbital, mallas y cargadores (.obj, .stl, .3mf)
│   └── ui/                 # Barra superior, pestañas, barra lateral, menús,
│                           # diálogos, vistas (lista/cuadrícula/columnas) y QuickLook
├── build-windows.sh        # Script de compilación cruzada a Windows desde Linux
├── install-desktop.sh      # Script de instalación en escritorio Linux
└── Cargo.toml              # Manifiesto y dependencias de Rust
```
