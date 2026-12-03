use eframe::egui;
use rfd::FileDialog;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

// Embebe assets/icono.png dentro del binario para crear los accesos directos/lanzadores
// sin depender de que exista la carpeta assets junto al ejecutable.
const ICONO_PNG_BYTES: &[u8] = include_bytes!("../assets/icono.png");

fn main() -> eframe::Result<()> {
    // Ventana sin icono propio (el icono se usa en el .exe y en los lanzadores/menús)
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([780.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "packpy - Empaquetador Inteligente Python",
        options,
        Box::new(|_cc| Ok(Box::new(PackpyApp::default()))),
    )
}

#[derive(PartialEq, Clone, Copy)]
enum Idioma {
    Español,
    English,
}

#[derive(PartialEq, Clone, Copy)]
enum Tema {
    Oscuro,
    Claro,
}

struct PackpyApp {
    es_linux: bool,
    es_windows: bool,

    idioma: Idioma,
    tema: Tema,
    mostrar_ayuda: bool,

    script_principal: String,
    carpeta_modular: String,
    nombre_salida: String,
    ruta_icono: String,
    modo_modular: bool,
    mostrar_consola: bool,
    crear_acceso_escritorio: bool,

    herramientas_listas: bool,
    esta_empaquetando: bool,
    logs: Vec<String>,
    log_rx: Option<Receiver<String>>,
}

impl Default for PackpyApp {
    fn default() -> Self {
        let os = std::env::consts::OS;
        let es_linux = os == "linux";
        let es_windows = os == "windows";

        let mut app = Self {
            es_linux,
            es_windows,
            idioma: Idioma::Español,
            tema: Tema::Oscuro,
            mostrar_ayuda: false,
            script_principal: String::new(),
            carpeta_modular: String::new(),
            nombre_salida: String::from("MiPrograma"),
            ruta_icono: String::new(),
            modo_modular: false,
            mostrar_consola: false,
            crear_acceso_escritorio: true,
            herramientas_listas: false,
            esta_empaquetando: false,
            logs: vec![String::from("Iniciando verificación del entorno...")],
            log_rx: None,
        };

        app.integrar_en_sistema();
        app.verificar_entorno();
        app
    }
}

impl PackpyApp {
    fn ruta_appimagetool_local() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home).join(".local/bin/appimagetool-x86_64.AppImage")
    }

    fn comando_existe(cmd: &str, args: &[&str]) -> bool {
        Command::new(cmd)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Crea el lanzador en Escritorio y Menú de Aplicaciones / Menú Inicio usando icono.png
    fn integrar_en_sistema(&mut self) {
        let exe_path = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return,
        };

        if self.es_linux {
            let home = match std::env::var("HOME") {
                Ok(h) => PathBuf::from(h),
                Err(_) => return,
            };

            // 1. Guardar icono persistente en ~/.local/share/icons/packpy.png
            let icons_dir = home.join(".local/share/icons");
            let _ = fs::create_dir_all(&icons_dir);
            let icon_dest = icons_dir.join("packpy.png");
            if !icon_dest.exists() {
                let _ = fs::write(&icon_dest, ICONO_PNG_BYTES);
            }

            // Determinar el binario real (si se ejecuta desde AppImage, usar $APPIMAGE)
            let exec_target = std::env::var("APPIMAGE")
                .map(PathBuf::from)
                .unwrap_or_else(|_| exe_path.clone());

            let desktop_content = format!(
                "[Desktop Entry]\n\
                 Version=1.0\n\
                 Type=Application\n\
                 Name=packpy\n\
                 GenericName=Empaquetador Python\n\
                 Comment=Convierte scripts Python en ejecutables nativos\n\
                 Exec=\"{}\"\n\
                 Icon={}\n\
                 Terminal=false\n\
                 Categories=Development;Utility;\n\
                 StartupNotify=true\n",
                exec_target.display(),
                icon_dest.display()
            );

            // 2. Incorporar al Menú de Aplicaciones (~/.local/share/applications/packpy.desktop)
            let apps_dir = home.join(".local/share/applications");
            let _ = fs::create_dir_all(&apps_dir);
            let menu_desktop = apps_dir.join("packpy.desktop");
            let menu_nuevo = !menu_desktop.exists();
            if fs::write(&menu_desktop, &desktop_content).is_ok() {
                let _ = Command::new("chmod").arg("+x").arg(&menu_desktop).status();
                let _ = Command::new("update-desktop-database")
                    .arg(&apps_dir)
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }

            // 3. Crear lanzador en el Escritorio (~/Escritorio o ~/Desktop)
            let desktop_dir = if home.join("Escritorio").exists() {
                Some(home.join("Escritorio"))
            } else if home.join("Desktop").exists() {
                Some(home.join("Desktop"))
            } else {
                None
            };

            let mut escritorio_nuevo = false;
            if let Some(d_dir) = desktop_dir {
                let sc_path = d_dir.join("packpy.desktop");
                escritorio_nuevo = !sc_path.exists();
                if fs::write(&sc_path, &desktop_content).is_ok() {
                    let _ = Command::new("chmod").arg("+x").arg(&sc_path).status();
                }
            }

            if menu_nuevo || escritorio_nuevo {
                self.logs.push(
                    "[OK] Lanzador creado en Escritorio y Menú (Programación / Herramientas)."
                        .into(),
                );
            }
        } else if self.es_windows {
            let local_appdata = match std::env::var("LOCALAPPDATA") {
                Ok(v) => PathBuf::from(v),
                Err(_) => return,
            };
            let appdata = match std::env::var("APPDATA") {
                Ok(v) => PathBuf::from(v),
                Err(_) => return,
            };

            // 1. Guardar icono.png en %LOCALAPPDATA%\packpy\icono.png
            let data_dir = local_appdata.join("packpy");
            let _ = fs::create_dir_all(&data_dir);
            let icon_png = data_dir.join("icono.png");
            if !icon_png.exists() {
                let _ = fs::write(&icon_png, ICONO_PNG_BYTES);
            }

            // Carpeta de sección en Menú Inicio: Programs\Programacion
            let start_menu_section = appdata
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Programacion");
            let _ = fs::create_dir_all(&start_menu_section);

            let start_lnk = start_menu_section.join("packpy.lnk");
            let ya_existia = start_lnk.exists();

            let exe_str = exe_path.to_string_lossy().replace('\'', "''");
            let png_str = icon_png.to_string_lossy().replace('\'', "''");
            let start_lnk_str = start_lnk.to_string_lossy().replace('\'', "''");

            // Crea los accesos directos en Escritorio y Menú Inicio usando icono.png
            let ps_script = format!(
                "$ws = New-Object -ComObject WScript.Shell; \
                 $desk = [Environment]::GetFolderPath('Desktop'); \
                 $s1 = $ws.CreateShortcut(\"$desk\\packpy.lnk\"); \
                 $s1.TargetPath = '{exe}'; \
                 $s1.IconLocation = '{ico}'; \
                 $s1.Description = 'packpy - Empaquetador Python'; \
                 $s1.Save(); \
                 $s2 = $ws.CreateShortcut('{start}'); \
                 $s2.TargetPath = '{exe}'; \
                 $s2.IconLocation = '{ico}'; \
                 $s2.Description = 'packpy - Empaquetador Python'; \
                 $s2.Save();",
                exe = exe_str,
                ico = png_str,
                start = start_lnk_str
            );

            let ok = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_script])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            if ok && !ya_existia {
                self.logs.push(
                    "[OK] Accesos directos creados en Escritorio y Menú Inicio (Programacion)."
                        .into(),
                );
            }
        }
    }

    fn verificar_entorno(&mut self) {
        let python_bin = if self.es_linux { "python3" } else { "python" };

        // 1. Verificar Python y pip
        let tiene_python = Self::comando_existe(python_bin, &["--version"]);
        if tiene_python {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[OK] Python detectado.",
                    Idioma::English => "[OK] Python detected.",
                }
                .into(),
            );
        } else {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Falta] Python no está instalado o no está en el PATH.",
                    Idioma::English => "[Missing] Python is not installed or not in PATH.",
                }
                .into(),
            );
        }

        let tiene_pip = tiene_python && Self::comando_existe(python_bin, &["-m", "pip", "--version"]);
        if tiene_pip {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[OK] pip detectado.",
                    Idioma::English => "[OK] pip detected.",
                }
                .into(),
            );
        } else {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Falta] pip no está instalado.",
                    Idioma::English => "[Missing] pip is not installed.",
                }
                .into(),
            );
        }

        // 2. Verificar PyInstaller (por comando directo o vía python -m PyInstaller)
        let tiene_pyinstaller = Self::comando_existe("pyinstaller", &["--version"])
            || (tiene_python && Self::comando_existe(python_bin, &["-m", "PyInstaller", "--version"]));

        if tiene_pyinstaller {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[OK] PyInstaller detectado.",
                    Idioma::English => "[OK] PyInstaller detected.",
                }
                .into(),
            );
        } else {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Falta] PyInstaller no está instalado.",
                    Idioma::English => "[Missing] PyInstaller is not installed.",
                }
                .into(),
            );
        }

        // 3. Verificar Pillow
        let tiene_pillow =
            tiene_python && Self::comando_existe(python_bin, &["-c", "import PIL"]);

        if tiene_pillow {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[OK] Pillow (gestión de iconos) detectado.",
                    Idioma::English => "[OK] Pillow (icon management) detected.",
                }
                .into(),
            );
        } else {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Falta] Pillow no está instalado.",
                    Idioma::English => "[Missing] Pillow is not installed.",
                }
                .into(),
            );
        }

        // 4. Verificar appimagetool (solo Linux)
        let mut tiene_appimagetool = true;
        if self.es_linux {
            let local_tool = Self::ruta_appimagetool_local();
            let en_path = Self::comando_existe("appimagetool", &["--version"]);
            tiene_appimagetool = en_path || local_tool.exists();

            if tiene_appimagetool {
                self.logs.push(
                    match self.idioma {
                        Idioma::Español => "[OK] appimagetool detectado para generar .AppImage.",
                        Idioma::English => "[OK] appimagetool detected for .AppImage generation.",
                    }
                    .into(),
                );
            } else {
                self.logs.push(
                    match self.idioma {
                        Idioma::Español => "[Falta] appimagetool no encontrado en el sistema.",
                        Idioma::English => "[Missing] appimagetool not found on the system.",
                    }
                    .into(),
                );
            }
        }

        self.herramientas_listas =
            tiene_python && tiene_pip && tiene_pyinstaller && tiene_pillow && tiene_appimagetool;

        if self.herramientas_listas {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "Listo. Todas las herramientas están operativas.",
                    Idioma::English => "Ready. All tools are operational.",
                }
                .into(),
            );
        } else {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => {
                        "Haz clic en '🔧 Instalar / Reparar Todo' arriba para configurar automáticamente."
                    }
                    Idioma::English => {
                        "Click '🔧 Install / Repair All' above to configure automatically."
                    }
                }
                .into(),
            );
        }
    }

    fn instalar_dependencias(&mut self) {
        if self.esta_empaquetando {
            return;
        }
        self.esta_empaquetando = true;
        let es_linux = self.es_linux;
        let idioma = self.idioma;
        let (tx, rx): (Sender<String>, Receiver<String>) = mpsc::channel();
        self.log_rx = Some(rx);

        thread::spawn(move || {
            let python_bin = if es_linux { "python3" } else { "python" };

            // Si en Linux falta python3 o pip, intentar instalar con el gestor del sistema (pkexec)
            if es_linux
                && (!Self::comando_existe("python3", &["--version"])
                    || !Self::comando_existe("python3", &["-m", "pip", "--version"]))
            {
                let _ = tx.send(
                    match idioma {
                        Idioma::Español => {
                            ">>> Intentando instalar python3, python3-pip y curl del sistema..."
                        }
                        Idioma::English => {
                            ">>> Attempting to install system python3, python3-pip and curl..."
                        }
                    }
                    .into(),
                );

                if Self::comando_existe("apt-get", &["--version"]) {
                    let _ = Command::new("pkexec")
                        .args([
                            "sh",
                            "-c",
                            "apt-get update && apt-get install -y python3 python3-pip curl",
                        ])
                        .status();
                } else if Self::comando_existe("dnf", &["--version"]) {
                    let _ = Command::new("pkexec")
                        .args(["dnf", "install", "-y", "python3", "python3-pip", "curl"])
                        .status();
                } else if Self::comando_existe("pacman", &["--version"]) {
                    let _ = Command::new("pkexec")
                        .args([
                            "pacman",
                            "-Sy",
                            "--noconfirm",
                            "python",
                            "python-pip",
                            "curl",
                        ])
                        .status();
                }
            }

            if !Self::comando_existe(python_bin, &["--version"]) {
                let _ = tx.send(
                    match idioma {
                        Idioma::Español => {
                            "[Error] No se encontró Python. Instálalo manualmente (python.org) y reinicia."
                        }
                        Idioma::English => {
                            "[Error] Python not found. Install it manually (python.org) and restart."
                        }
                    }
                    .into(),
                );
                let _ = tx.send("__FIN_INSTALACION__".into());
                return;
            }

            // Intentar habilitar pip con ensurepip si no estuviera presente
            if !Self::comando_existe(python_bin, &["-m", "pip", "--version"]) {
                let _ = Command::new(python_bin)
                    .args(["-m", "ensurepip", "--upgrade"])
                    .status();
            }

            let _ = tx.send(
                match idioma {
                    Idioma::Español => ">>> Instalando PyInstaller y Pillow...",
                    Idioma::English => ">>> Installing PyInstaller and Pillow...",
                }
                .into(),
            );

            let mut cmd = Command::new(python_bin);
            cmd.args(["-m", "pip", "install", "--upgrade", "pyinstaller", "Pillow"]);
            if es_linux {
                cmd.arg("--break-system-packages");
            }

            match cmd.output() {
                Ok(out) if out.status.success() => {
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => "[OK] PyInstaller y Pillow instalados correctamente.",
                            Idioma::English => {
                                "[OK] PyInstaller and Pillow installed successfully."
                            }
                        }
                        .into(),
                    );
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr);
                    let _ = tx.send(format!("[Error pip] {}", err));
                }
                Err(e) => {
                    let _ = tx.send(format!("[Error] pip: {}", e));
                }
            }

            if es_linux {
                let tool_path = Self::ruta_appimagetool_local();
                let en_path = Self::comando_existe("appimagetool", &["--version"]);

                if !en_path && !tool_path.exists() {
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => {
                                ">>> Descargando appimagetool-x86_64.AppImage (~10 MB)..."
                            }
                            Idioma::English => {
                                ">>> Downloading appimagetool-x86_64.AppImage (~10 MB)..."
                            }
                        }
                        .into(),
                    );

                    if let Some(parent) = tool_path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    let url = "https://github.com/AppImage/AppImageKit/releases/download/continuous/appimagetool-x86_64.AppImage";
                    let dl = Command::new("curl")
                        .args(["-fL", url, "-o"])
                        .arg(&tool_path)
                        .status();

                    match dl {
                        Ok(s) if s.success() => {
                            let _ = Command::new("chmod").arg("+x").arg(&tool_path).status();
                            let _ = tx.send(format!("[OK] appimagetool guardado en {:?}", tool_path));
                        }
                        _ => {
                            let _ = tx.send(
                                match idioma {
                                    Idioma::Español => "[Error] Falló la descarga de appimagetool.",
                                    Idioma::English => "[Error] Failed to download appimagetool.",
                                }
                                .into(),
                            );
                        }
                    }
                }
            }

            let _ = tx.send("__FIN_INSTALACION__".into());
        });
    }

    fn ejecutar_empaquetado(&mut self) {
        if self.script_principal.is_empty() {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Aviso] Primero selecciona un archivo .py en la Sección 1.",
                    Idioma::English => "[Notice] First select a .py file in Section 1.",
                }
                .into(),
            );
            return;
        }
        if self.nombre_salida.trim().is_empty() {
            self.logs.push(
                match self.idioma {
                    Idioma::Español => "[Aviso] Indica un nombre de salida válido.",
                    Idioma::English => "[Notice] Indicate a valid output name.",
                }
                .into(),
            );
            return;
        }

        self.esta_empaquetando = true;
        self.logs.clear();
        let (tx, rx) = mpsc::channel();
        self.log_rx = Some(rx);

        let es_linux = self.es_linux;
        let script = self.script_principal.clone();
        let es_modular = self.modo_modular;
        let carpeta_mod = self.carpeta_modular.clone();
        let nombre_out = self.nombre_salida.trim().replace(' ', "_");
        let icono = self.ruta_icono.clone();
        let consola = self.mostrar_consola;
        let crear_escritorio = self.crear_acceso_escritorio;
        let idioma = self.idioma;

        thread::spawn(move || {
            let script_path = PathBuf::from(&script);
            let dir_proyecto = script_path.parent().unwrap_or_else(|| Path::new("."));
            let work_dir = dir_proyecto.join("build_packpy");
            let _ = fs::create_dir_all(&work_dir);

            let _ = tx.send(match idioma {
                Idioma::Español => format!(">>> [Paso 1/4] Carpeta temporal de trabajo: {:?}", work_dir),
                Idioma::English => format!(">>> [Step 1/4] Temporary work folder: {:?}", work_dir),
            });

            let mut icono_preparado: Option<PathBuf> = None;
            if !icono.is_empty() && Path::new(&icono).exists() {
                let ext_destino = if es_linux { "png" } else { "ico" };
                let ruta_destino = work_dir.join(format!("icono_adaptado.{}", ext_destino));

                let _ = tx.send(match idioma {
                    Idioma::Español => {
                        format!(">>> Adaptando icono al formato requerido (.{})...", ext_destino)
                    }
                    Idioma::English => {
                        format!(">>> Adapting icon to required format (.{})...", ext_destino)
                    }
                });

                let py_conv = format!(
                    "from PIL import Image; img = Image.open(r'{}').convert('RGBA'); img.save(r'{}')",
                    icono,
                    ruta_destino.display()
                );
                let python_bin = if es_linux { "python3" } else { "python" };
                let ok_conv = Command::new(python_bin)
                    .args(["-c", &py_conv])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);

                if ok_conv && ruta_destino.exists() {
                    icono_preparado = Some(ruta_destino);
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => "[OK] Icono adaptado correctamente.",
                            Idioma::English => "[OK] Icon adapted successfully.",
                        }
                        .into(),
                    );
                } else {
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => {
                                "[Aviso] No se pudo convertir el icono; se usará uno por defecto."
                            }
                            Idioma::English => {
                                "[Notice] Could not convert icon; using default."
                            }
                        }
                        .into(),
                    );
                }
            }

            let _ = tx.send(
                match idioma {
                    Idioma::Español => ">>> [Paso 2/4] Empaquetando código con PyInstaller...",
                    Idioma::English => ">>> [Step 2/4] Packaging code with PyInstaller...",
                }
                .into(),
            );

            let dist_dir = work_dir.join("dist");
            let build_tmp = work_dir.join("build");
            let python_bin = if es_linux { "python3" } else { "python" };

            let mut args = vec![
                String::from("-m"),
                String::from("PyInstaller"),
                String::from("--noconfirm"),
                String::from("--onefile"),
                format!("--name={}", nombre_out),
                format!("--distpath={}", dist_dir.display()),
                format!("--workpath={}", build_tmp.display()),
                format!("--specpath={}", work_dir.display()),
            ];

            if consola {
                args.push("--console".into());
            } else {
                args.push("--noconsole".into());
            }

            if es_modular && !carpeta_mod.is_empty() && Path::new(&carpeta_mod).exists() {
                let sep = if es_linux { ":" } else { ";" };
                let nom_carpeta = Path::new(&carpeta_mod)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                args.push(format!("--add-data={}{}{}", carpeta_mod, sep, nom_carpeta));
                args.push(format!("--paths={}", carpeta_mod));
            }

            if !es_linux {
                if let Some(ref ico) = icono_preparado {
                    args.push(format!("--icon={}", ico.display()));
                }
            }

            args.push(script.clone());

            let mut child = match Command::new(python_bin)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(format!("[Error] PyInstaller: {}", e));
                    let _ = tx.send("__FIN_BUILD__".into());
                    return;
                }
            };

            if let Some(stderr) = child.stderr.take() {
                let reader = BufReader::new(stderr);
                for line in reader.lines().flatten() {
                    let _ = tx.send(line);
                }
            }

            let ok_py = child.wait().map(|s| s.success()).unwrap_or(false);
            if !ok_py {
                let _ = tx.send(
                    match idioma {
                        Idioma::Español => "[Error] PyInstaller falló.",
                        Idioma::English => "[Error] PyInstaller failed.",
                    }
                    .into(),
                );
                let _ = tx.send("__FIN_BUILD__".into());
                return;
            }

            if !es_linux {
                let exe_src = dist_dir.join(format!("{}.exe", nombre_out));
                let exe_dst = dir_proyecto.join(format!("{}.exe", nombre_out));
                if fs::copy(&exe_src, &exe_dst).is_ok() {
                    let _ = tx.send(match idioma {
                        Idioma::Español => {
                            format!("\n🎉 ¡COMPLETADO! Archivo generado en:\n{:?}", exe_dst)
                        }
                        Idioma::English => {
                            format!("\n🎉 COMPLETED! File generated at:\n{:?}", exe_dst)
                        }
                    });
                } else {
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => "[Error] No se pudo copiar el .exe final.",
                            Idioma::English => "[Error] Could not copy final .exe.",
                        }
                        .into(),
                    );
                }
            } else {
                let _ = tx.send(
                    match idioma {
                        Idioma::Español => ">>> [Paso 3/4] Armado de estructura AppDir para Linux...",
                        Idioma::English => ">>> [Step 3/4] Building AppDir structure for Linux...",
                    }
                    .into(),
                );

                let appdir = work_dir.join(format!("{}.AppDir", nombre_out));
                let _ = fs::remove_dir_all(&appdir);
                let usr_bin = appdir.join("usr/bin");
                let _ = fs::create_dir_all(&usr_bin);

                let bin_src = dist_dir.join(&nombre_out);
                let bin_dst = usr_bin.join(&nombre_out);
                if fs::copy(&bin_src, &bin_dst).is_err() {
                    let _ = tx.send(
                        match idioma {
                            Idioma::Español => "[Error] No se encontró el binario compilado.",
                            Idioma::English => "[Error] Compiled binary not found.",
                        }
                        .into(),
                    );
                    let _ = tx.send("__FIN_BUILD__".into());
                    return;
                }
                let _ = Command::new("chmod").arg("+x").arg(&bin_dst).status();

                let apprun_path = appdir.join("AppRun");
                let apprun = format!(
                    "#!/bin/sh\nHERE=\"$(dirname \"$(readlink -f \"${{0}}\")\")\"\nexec \"${{HERE}}/usr/bin/{}\" \"$@\"\n",
                    nombre_out
                );
                let _ = fs::write(&apprun_path, apprun);
                let _ = Command::new("chmod").arg("+x").arg(&apprun_path).status();

                let desktop_path = appdir.join(format!("{}.desktop", nombre_out));
                let term = if consola { "true" } else { "false" };
                let desktop = format!(
                    "[Desktop Entry]\nName={}\nExec={}\nIcon={}\nType=Application\nCategories=Utility;\nTerminal={}\n",
                    nombre_out, nombre_out, nombre_out, term
                );
                let _ = fs::write(&desktop_path, desktop);

                let icon_dst = appdir.join(format!("{}.png", nombre_out));
                if let Some(ref png) = icono_preparado {
                    let _ = fs::copy(png, &icon_dst);
                } else {
                    let py_gen = format!(
                        "from PIL import Image; Image.new('RGBA', (256, 256), (40, 115, 185, 255)).save(r'{}')",
                        icon_dst.display()
                    );
                    let _ = Command::new("python3").args(["-c", &py_gen]).status();
                }

                let _ = tx.send(
                    match idioma {
                        Idioma::Español => ">>> [Paso 4/4] Generando .AppImage final...",
                        Idioma::English => ">>> [Step 4/4] Generating final .AppImage...",
                    }
                    .into(),
                );

                let tool_bin = if Self::ruta_appimagetool_local().exists() {
                    Self::ruta_appimagetool_local()
                } else {
                    PathBuf::from("appimagetool")
                };

                let final_appimage = dir_proyecto.join(format!("{}-x86_64.AppImage", nombre_out));
                let res = Command::new(&tool_bin)
                    .env("ARCH", "x86_64")
                    .arg(&appdir)
                    .arg(&final_appimage)
                    .output();

                match res {
                    Ok(out) if out.status.success() => {
                        let _ = Command::new("chmod").arg("+x").arg(&final_appimage).status();
                        let _ = tx.send(match idioma {
                            Idioma::Español => {
                                format!("\n🎉 ¡COMPLETADO! Tu AppImage está listo en:\n{:?}", final_appimage)
                            }
                            Idioma::English => {
                                format!("\n🎉 COMPLETED! Your AppImage is ready at:\n{:?}", final_appimage)
                            }
                        });

                        if crear_escritorio {
                            if let Ok(home_str) = std::env::var("HOME") {
                                let home = PathBuf::from(&home_str);
                                let desktop_dir = if home.join("Escritorio").exists() {
                                    home.join("Escritorio")
                                } else {
                                    home.join("Desktop")
                                };

                                if desktop_dir.exists() {
                                    // Copiar icono a ~/.local/share/icons/ para que no dependa de build_packpy
                                    let user_icons = home.join(".local/share/icons");
                                    let _ = fs::create_dir_all(&user_icons);
                                    let persistent_icon = user_icons.join(format!("{}.png", nombre_out));
                                    let _ = fs::copy(&icon_dst, &persistent_icon);

                                    let shortcut_path = desktop_dir.join(format!("{}.desktop", nombre_out));
                                    let shortcut_content = format!(
                                        "[Desktop Entry]\nName={}\nExec=\"{}\"\nIcon={}\nType=Application\nCategories=Utility;\nTerminal={}\n",
                                        nombre_out,
                                        final_appimage.display(),
                                        persistent_icon.display(),
                                        term
                                    );

                                    if fs::write(&shortcut_path, shortcut_content).is_ok() {
                                        let _ = Command::new("chmod")
                                            .arg("+x")
                                            .arg(&shortcut_path)
                                            .status();
                                        let _ = tx.send(match idioma {
                                            Idioma::Español => format!(
                                                ">>> Acceso directo creado en el Escritorio: {:?}",
                                                shortcut_path
                                            ),
                                            Idioma::English => format!(
                                                ">>> Desktop shortcut created: {:?}",
                                                shortcut_path
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                    }
                    Ok(out) => {
                        let err = String::from_utf8_lossy(&out.stderr);
                        let _ = tx.send(format!("[Error appimagetool] {}", err));
                    }
                    Err(e) => {
                        let _ = tx.send(format!("[Error] appimagetool: {}", e));
                    }
                }
            }

            let _ = tx.send("__FIN_BUILD__".into());
        });
    }
}

impl eframe::App for PackpyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut visuals = if self.tema == Tema::Oscuro {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        if self.tema == Tema::Claro {
            visuals.window_fill = egui::Color32::from_rgb(245, 247, 250);
            visuals.panel_fill = egui::Color32::from_rgb(250, 252, 255);
        }
        ctx.set_visuals(visuals);

        let mut mensajes_nuevos = Vec::new();
        let mut proceso_terminado = false;

        if let Some(rx) = &self.log_rx {
            while let Ok(msg) = rx.try_recv() {
                mensajes_nuevos.push(msg);
            }
        }

        for msg in mensajes_nuevos {
            if msg == "__FIN_INSTALACION__" {
                self.esta_empaquetando = false;
                proceso_terminado = true;
                self.verificar_entorno();
            } else if msg == "__FIN_BUILD__" {
                self.esta_empaquetando = false;
                proceso_terminado = true;
            } else {
                self.logs.push(msg);
            }
        }

        if proceso_terminado {
            self.log_rx = None;
        } else if self.log_rx.is_some() {
            ctx.request_repaint();
        }

        if self.mostrar_ayuda {
            let titulo_ayuda = match self.idioma {
                Idioma::Español => "📖 Manual de Ayuda - packpy",
                Idioma::English => "📖 Help Guide - packpy",
            };

            egui::Window::new(titulo_ayuda)
                .collapsible(false)
                .resizable(false)
                .fixed_size([520.0, 420.0])
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().show(ui, |ui| match self.idioma {
                        Idioma::Español => {
                            ui.heading("¿Qué es packpy?");
                            ui.label("packpy es una herramienta inteligente y de fácil uso escrita en Rust que automatiza la conversión de tus scripts de Python (.py) en ejecutables nativos independientes (.AppImage para Linux y .exe para Windows).");
                            ui.add_space(8.0);

                            ui.heading("¿Cómo utilizarlo paso a paso?");
                            ui.label("1. Selecciona tu Script: Haz clic en 'Examinar...' en la Sección 1 para elegir tu archivo .py principal. El nombre de salida se completará automáticamente.");
                            ui.label("2. Proyectos Modulares: Si tu programa consta de múltiples carpetas o archivos de código, marca la casilla modular y selecciona la carpeta raíz.");
                            ui.label("3. Personalización e Iconos: Cambia el nombre de tu programa si lo deseas y selecciona una imagen (.png para Linux, .ico para Windows) para darle identidad visual.");
                            ui.label("4. Opciones extra: Elige si deseas mostrar una ventana de terminal (consola) al abrir tu app o generar un acceso directo automático en el Escritorio.");
                            ui.label("5. Generar: Haz clic en el botón inferior para compilar tu aplicación de forma totalmente segura.");
                            ui.add_space(8.0);

                            ui.heading("Gestión de dependencias");
                            ui.label("Si el programa detecta que falta alguna herramienta como PyInstaller o appimagetool, haz clic en '🔧 Instalar / Reparar Todo' y se configurará solo.");
                        }
                        Idioma::English => {
                            ui.heading("What is packpy?");
                            ui.label("packpy is a smart, user-friendly tool written in Rust that automates converting Python scripts (.py) into standalone native executables (.AppImage for Linux and .exe for Windows).");
                            ui.add_space(8.0);

                            ui.heading("How to use it step by step?");
                            ui.label("1. Select your Script: Click 'Browse...' in Section 1 to pick your main .py file. The output name will autofill.");
                            ui.label("2. Modular Projects: If your program has multiple folders/packages, check the modular box and select your root folder.");
                            ui.label("3. Customization & Icons: Rename your app if desired and pick an icon image (.png for Linux, .ico for Windows).");
                            ui.label("4. Extra options: Choose whether to show a console window or auto-create a Desktop shortcut.");
                            ui.label("5. Generate: Click the bottom button to compile your app securely.");
                            ui.add_space(8.0);

                            ui.heading("Dependency Management");
                            ui.label("If any tool like PyInstaller or appimagetool is missing, click '🔧 Install / Repair All' and it will configure automatically.");
                        }
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let btn_cerrar = match self.idioma {
                            Idioma::Español => "Cerrar Ayuda",
                            Idioma::English => "Close Help",
                        };
                        if ui.button(btn_cerrar).clicked() {
                            self.mostrar_ayuda = false;
                        }
                    });
                });
        }

        egui::TopBottomPanel::bottom("footer_autor").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let lbl_modo = match self.idioma {
                    Idioma::Español => "Modo:",
                    Idioma::English => "Mode:",
                };
                ui.label(lbl_modo);

                let tema_txt = match self.tema {
                    Tema::Oscuro => "🌙 Oscuro",
                    Tema::Claro => "☀️ Claro",
                };
                if ui.selectable_label(true, tema_txt).clicked() {
                    self.tema = match self.tema {
                        Tema::Oscuro => Tema::Claro,
                        Tema::Claro => Tema::Oscuro,
                    };
                }

                ui.separator();

                let lang_txt = match self.idioma {
                    Idioma::Español => "🇪🇸 Español",
                    Idioma::English => "🇬🇧 English",
                };
                if ui.selectable_label(true, lang_txt).clicked() {
                    self.idioma = match self.idioma {
                        Idioma::Español => Idioma::English,
                        Idioma::English => Idioma::Español,
                    };
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("Pablo Otero M. 2026 - (Rust)")
                            .size(11.0)
                            .weak()
                            .italics(),
                    );
                });
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("packpy - De Python a Nativo");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_ayuda_txt = match self.idioma {
                        Idioma::Español => "❓ Ayuda / Manual",
                        Idioma::English => "❓ Help / Manual",
                    };
                    if ui.button(btn_ayuda_txt).clicked() {
                        self.mostrar_ayuda = true;
                    }

                    let (badge_texto, badge_color) = if self.es_linux {
                        match self.idioma {
                            Idioma::Español => {
                                ("🐧 LINUX (Salida: .AppImage)", egui::Color32::from_rgb(46, 139, 87))
                            }
                            Idioma::English => {
                                ("🐧 LINUX (Output: .AppImage)", egui::Color32::from_rgb(46, 139, 87))
                            }
                        }
                    } else if self.es_windows {
                        match self.idioma {
                            Idioma::Español => {
                                ("🪟 WINDOWS (Salida: .exe)", egui::Color32::from_rgb(30, 144, 255))
                            }
                            Idioma::English => {
                                ("🪟 WINDOWS (Output: .exe)", egui::Color32::from_rgb(30, 144, 255))
                            }
                        }
                    } else {
                        ("💻 SO No Soportado", egui::Color32::YELLOW)
                    };
                    ui.label(egui::RichText::new(badge_texto).strong().color(badge_color));
                });
            });
            ui.separator();
            ui.add_space(6.0);

            if !self.herramientas_listas {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        let aviso_herramientas = match self.idioma {
                            Idioma::Español => "⚠️ Faltan dependencias necesarias para empaquetar.",
                            Idioma::English => "⚠️ Missing required dependencies for packaging.",
                        };
                        let btn_reparar = match self.idioma {
                            Idioma::Español => "🔧 Instalar / Reparar Todo",
                            Idioma::English => "🔧 Install / Repair All",
                        };

                        ui.label(egui::RichText::new(aviso_herramientas).color(egui::Color32::GOLD));
                        if ui
                            .add_enabled(!self.esta_empaquetando, egui::Button::new(btn_reparar))
                            .clicked()
                        {
                            self.instalar_dependencias();
                        }
                    });
                });
                ui.add_space(6.0);
            }

            ui.group(|ui| {
                let titulo_s1 = match self.idioma {
                    Idioma::Español => "1. Selecciona tu código Python",
                    Idioma::English => "1. Select your Python code",
                };
                ui.label(egui::RichText::new(titulo_s1).strong());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let lbl_script = match self.idioma {
                        Idioma::Español => "Script Principal (.py):",
                        Idioma::English => "Main Script (.py):",
                    };
                    let btn_exam = match self.idioma {
                        Idioma::Español => "📂 Examinar...",
                        Idioma::English => "📂 Browse...",
                    };

                    ui.label(lbl_script);
                    ui.text_edit_singleline(&mut self.script_principal);
                    if ui.button(btn_exam).clicked() {
                        let filtro_txt = match self.idioma {
                            Idioma::Español => "Archivos Python",
                            Idioma::English => "Python Files",
                        };
                        if let Some(path) = FileDialog::new()
                            .add_filter(filtro_txt, &["py"])
                            .pick_file()
                        {
                            if let Some(stem) = path.file_stem() {
                                self.nombre_salida = stem.to_string_lossy().into_owned();
                            }
                            self.script_principal = path.to_string_lossy().into_owned();
                            let log_sel = match self.idioma {
                                Idioma::Español => {
                                    format!("Script seleccionado: {}", self.script_principal)
                                }
                                Idioma::English => {
                                    format!("Selected script: {}", self.script_principal)
                                }
                            };
                            self.logs.push(log_sel);
                        }
                    }
                });

                let chk_modular = match self.idioma {
                    Idioma::Español => "El proyecto es modular (incluye carpetas/paquetes adicionales)",
                    Idioma::English => "Project is modular (includes additional folders/packages)",
                };
                ui.checkbox(&mut self.modo_modular, chk_modular);

                if self.modo_modular {
                    ui.horizontal(|ui| {
                        let lbl_carpeta = match self.idioma {
                            Idioma::Español => "Carpeta del proyecto:",
                            Idioma::English => "Project folder:",
                        };
                        let btn_carpeta = match self.idioma {
                            Idioma::Español => "📁 Elegir Carpeta...",
                            Idioma::English => "📁 Choose Folder...",
                        };

                        ui.label(lbl_carpeta);
                        ui.text_edit_singleline(&mut self.carpeta_modular);
                        if ui.button(btn_carpeta).clicked() {
                            if let Some(folder) = FileDialog::new().pick_folder() {
                                self.carpeta_modular = folder.to_string_lossy().into_owned();
                                let log_mod = match self.idioma {
                                    Idioma::Español => {
                                        format!("Carpeta modular: {}", self.carpeta_modular)
                                    }
                                    Idioma::English => {
                                        format!("Modular folder: {}", self.carpeta_modular)
                                    }
                                };
                                self.logs.push(log_mod);
                            }
                        }
                    });
                }
            });
            ui.add_space(8.0);

            ui.group(|ui| {
                let titulo_s2 = match self.idioma {
                    Idioma::Español => "2. Personalización e Iconos",
                    Idioma::English => "2. Customization and Icons",
                };
                ui.label(egui::RichText::new(titulo_s2).strong());
                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    let lbl_nombre = match self.idioma {
                        Idioma::Español => "Nombre del programa final:",
                        Idioma::English => "Final program name:",
                    };
                    ui.label(lbl_nombre);
                    ui.text_edit_singleline(&mut self.nombre_salida);
                    let ext_vista = if self.es_linux {
                        "-x86_64.AppImage"
                    } else if self.es_windows {
                        ".exe"
                    } else {
                        ""
                    };
                    ui.label(egui::RichText::new(ext_vista).weak());
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let lbl_icono = match self.idioma {
                        Idioma::Español => "Icono personalizado:",
                        Idioma::English => "Custom icon:",
                    };
                    let btn_icono = match self.idioma {
                        Idioma::Español => "🖼️ Elegir Icono...",
                        Idioma::English => "🖼️ Choose Icon...",
                    };

                    ui.label(lbl_icono);
                    ui.text_edit_singleline(&mut self.ruta_icono);
                    if ui.button(btn_icono).clicked() {
                        let dialogo = if self.es_linux {
                            FileDialog::new().add_filter("Imagen PNG (o ICO)", &["png", "ico"])
                        } else {
                            FileDialog::new().add_filter("Icono ICO (o PNG)", &["ico", "png"])
                        };

                        if let Some(img_path) = dialogo.pick_file() {
                            self.ruta_icono = img_path.to_string_lossy().into_owned();
                            let log_ico = match self.idioma {
                                Idioma::Español => format!("Icono seleccionado: {}", self.ruta_icono),
                                Idioma::English => format!("Selected icon: {}", self.ruta_icono),
                            };
                            self.logs.push(log_ico);
                        }
                    }
                });

                ui.indent("ayuda_icono", |ui| {
                    ui.horizontal(|ui| {
                        let guia_lbl = match self.idioma {
                            Idioma::Español => "💡 Guía de formato:",
                            Idioma::English => "💡 Format guide:",
                        };
                        ui.label(egui::RichText::new(guia_lbl).weak());

                        if self.es_linux {
                            let txt = match self.idioma {
                                Idioma::Español => {
                                    "Usa obligatoriamente .png (ideal cuadrado, 256x256 px)."
                                }
                                Idioma::English => {
                                    "Must use .png (square, ideally 256x256 px)."
                                }
                            };
                            ui.label(
                                egui::RichText::new(txt).color(egui::Color32::from_rgb(46, 139, 87)),
                            );
                        } else if self.es_windows {
                            let txt = match self.idioma {
                                Idioma::Español => {
                                    "Usa obligatoriamente .ico (PyInstaller lo requiere directo)."
                                }
                                Idioma::English => {
                                    "Must use .ico (required directly by PyInstaller)."
                                }
                            };
                            ui.label(
                                egui::RichText::new(txt)
                                    .color(egui::Color32::from_rgb(30, 144, 255)),
                            );
                        } else {
                            ui.label("SO no soportado.");
                        }
                    });
                });

                ui.add_space(6.0);
                let chk_term = match self.idioma {
                    Idioma::Español => "Mostrar terminal/consola al ejecutar el programa final",
                    Idioma::English => "Show terminal/console when running final program",
                };
                ui.checkbox(&mut self.mostrar_consola, chk_term);

                if self.es_linux {
                    let chk_esc = match self.idioma {
                        Idioma::Español => {
                            "Crear automáticamente acceso directo en el Escritorio (Linux)"
                        }
                        Idioma::English => "Automatically create Desktop shortcut (Linux)",
                    };
                    ui.checkbox(&mut self.crear_acceso_escritorio, chk_esc);
                }
            });

            ui.add_space(12.0);
            ui.separator();

            ui.horizontal(|ui| {
                let texto_boton = if self.es_linux {
                    match self.idioma {
                        Idioma::Español => "🚀 Generar .AppImage y Lanzador",
                        Idioma::English => "🚀 Generate .AppImage & Launcher",
                    }
                } else if self.es_windows {
                    match self.idioma {
                        Idioma::Español => "🚀 Generar .exe",
                        Idioma::English => "🚀 Generate .exe",
                    }
                } else {
                    "🚀 Compilación No Soportada"
                };

                if ui
                    .add_enabled(
                        self.herramientas_listas && !self.esta_empaquetando,
                        egui::Button::new(egui::RichText::new(texto_boton).size(16.0)),
                    )
                    .clicked()
                {
                    self.ejecutar_empaquetado();
                }

                if self.esta_empaquetando {
                    ui.spinner();
                    let msg_proc = match self.idioma {
                        Idioma::Español => "Procesando, por favor espera...",
                        Idioma::English => "Processing, please wait...",
                    };
                    ui.label(msg_proc);
                }
            });

            ui.add_space(8.0);
            let lbl_logs = match self.idioma {
                Idioma::Español => "Logs / Progreso:",
                Idioma::English => "Logs / Progress:",
            };
            ui.label(lbl_logs);

            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for log in &self.logs {
                        ui.label(egui::RichText::new(log).monospace().size(12.0));
                    }
                });
        });
    }
}
