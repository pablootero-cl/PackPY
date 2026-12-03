# packpy

[Español](#español) · [English](#english)

---

## Español

**packpy** es un empaquetador inteligente y ligero desarrollado en **Rust** (`eframe` / `egui`) que automatiza la conversión de scripts y proyectos modulares de **Python** (`.py`) en ejecutables nativos independientes (`.AppImage` para **Linux** y `.exe` para **Windows**).

### Enfoque y funciones principales
- **De Python a nativo en pocos pasos:** convierte un script individual (`.py`) o un proyecto modular completo (incluyendo carpetas y paquetes adicionales) en un único archivo ejecutable listo para distribuir.
- **Personalización e íconos automáticos:** permite definir el nombre del programa final, elegir si se muestra o no la ventana de consola/terminal al ejecutarse, y adapta automáticamente el ícono seleccionado al formato requerido por cada sistema (`.png` para Linux y `.ico` para Windows mediante `Pillow`).
- **Generación de AppImage y lanzador en Linux:** construye automáticamente la estructura `AppDir`, crea los archivos `AppRun` y `.desktop`, empaqueta el binario final con `appimagetool` (`-x86_64.AppImage`) y opcionalmente genera un acceso directo en el Escritorio.
- **Detección e instalación automática de dependencias:** verifica al iniciar si el entorno cuenta con `Python`, `pip`, `PyInstaller`, `Pillow` y `appimagetool` (en Linux), notificando cualquier herramienta faltante y ofreciendo reparación/instalación en un clic.
- **Interfaz adaptable e integración de escritorio:** incluye selector de idioma (**Español** e **English**), temas **Oscuro** y **Claro**, manual de ayuda integrado, visor de logs en tiempo real, y creación automática de accesos directos en el Escritorio y Menú de Inicio/Aplicaciones.
- **Estado de pruebas y compatibilidad:** **packpy** está diseñado y probado para **Linux** y **Windows**.

### Capturas de pantalla
![Captura en Español](screenshots/1_es.png)

### Detalles técnicos
- **Arquitectura y concurrencia:** interfaz gráfica construida con `eframe` / `egui`, ejecutando la instalación de dependencias y el proceso de empaquetado en hilos de trabajo (`std::thread`) comunicados con la interfaz mediante canales (`std::sync::mpsc`) para mostrar los registros en tiempo real sin bloquear la ventana.
- **Motor de empaquetado:** utiliza `PyInstaller` (`--onefile`) para compilar el código Python y sus módulos; en **Linux** empaqueta el resultado en formato `.AppImage` mediante `appimagetool`.
- **Integración de escritorio e íconos:** incrusta `assets/icono.ico` en el ejecutable de Windows en tiempo de compilación mediante `build.rs` (`winresource`) y embebe `assets/icono.png` dentro del binario (`include_bytes!`) para registrar automáticamente los lanzadores en el Escritorio y en el Menú de Aplicaciones/Inicio.

### Requisitos
- **Sistemas operativos:** **Linux** (`x86_64`) y **Windows** (`x86_64`).
- **Dependencias en tiempo de ejecución:** `Python` (`python3` en Linux / `python` en Windows), `pip`, `PyInstaller`, `Pillow` y `appimagetool` (en Linux). **packpy** detecta si falta alguno de estos componentes y permite instalarlos automáticamente desde su interfaz.
- **Para compilar desde el código fuente:** toolchain de Rust (`cargo` y `rustc`) y las librerías gráficas del sistema requeridas por `eframe` / `egui`.

### Descarga, compilación y uso
- **Descarga (GitHub Releases):** [Descargar desde GitHub Releases](https://github.com/pablootero-cl/PackPY/releases)
  - Linux (`x86_64`): `PackPY-v0.1.0-linux-x86_64.zip`
  - Windows (`x86_64`): `PackPY-v0.1.0-windows-x86_64.zip`

- **Compilación y ejecución desde el código fuente (Linux / Windows):**

```bash
cargo build --release
./target/release/packpy
```

*(En Windows, el ejecutable compilado se generará en `target\release\packpy.exe`).*

---

## English

**packpy** is a smart, lightweight packager built in **Rust** (`eframe` / `egui`) that automates converting **Python** scripts and modular projects (`.py`) into standalone native executables (`.AppImage` for **Linux** and `.exe` for **Windows**).

### Focus and Core Features
- **From Python to Native in a Few Steps:** packages either a single script (`.py`) or a full modular project (including extra folders and packages) into a single distributable executable.
- **Customization & Automatic Icon Adaptation:** lets you set the final output name, toggle whether the console/terminal window is shown at runtime, and automatically adapts the selected icon to the target OS format (`.png` for Linux and `.ico` for Windows using `Pillow`).
- **AppImage Generation & Linux Launcher:** automatically builds the `AppDir` structure, creates `AppRun` and `.desktop` files, packages the final binary with `appimagetool` (`-x86_64.AppImage`), and optionally creates a Desktop shortcut.
- **Automatic Dependency Detection & Setup:** checks at startup for `Python`, `pip`, `PyInstaller`, `Pillow`, and `appimagetool` (on Linux), notifying you of any missing tools and providing one-click installation/repair.
- **Customizable UI & Desktop Integration:** features a language switcher (**Español** and **English**), **Dark** and **Light** themes, a built-in help manual, real-time build logs, and automatic shortcut registration on the Desktop and Start/Applications Menu.
- **Testing Status & Platform Compatibility:** **packpy** is built and supported for **Linux** and **Windows**.

### Screenshots
![English Screenshot](screenshots/1_en.png)

### Technical Details
- **Architecture & Concurrency:** GUI built with `eframe` / `egui`, running dependency installation and packaging tasks on background worker threads (`std::thread`) connected to the UI via message channels (`std::sync::mpsc`) to stream real-time logs without freezing the interface.
- **Packaging Engine:** uses `PyInstaller` (`--onefile`) to bundle Python code and modules; on **Linux**, wraps the resulting binary into an `.AppImage` using `appimagetool`.
- **Desktop Integration & Icons:** embeds `assets/icono.ico` into the Windows executable at build time via `build.rs` (`winresource`) and embeds `assets/icono.png` inside the binary (`include_bytes!`) to automatically register Desktop and Start/Applications Menu launchers.

### Requirements
- **Operating Systems:** **Linux** (`x86_64`) and **Windows** (`x86_64`).
- **Runtime Dependencies:** `Python` (`python3` on Linux / `python` on Windows), `pip`, `PyInstaller`, `Pillow`, and `appimagetool` (on Linux). **packpy** automatically detects missing components and allows installing them directly from the UI.
- **Build Dependencies:** Rust toolchain (`cargo` and `rustc`) along with the system GUI libraries required by `eframe` / `egui`.

### Download, Build and Run
- **Download (GitHub Releases):** [Download from GitHub Releases](https://github.com/pablootero-cl/PackPY/releases)
  - Linux (`x86_64`): `PackPY-v0.1.0-linux-x86_64.zip`
  - Windows (`x86_64`): `PackPY-v0.1.0-windows-x86_64.zip`

- **Build and run from source (Linux / Windows):**

```bash
cargo build --release
./target/release/packpy
```

*(On Windows, the compiled binary is generated at `target\release\packpy.exe`).*
