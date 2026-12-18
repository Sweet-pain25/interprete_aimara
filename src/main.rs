//! Ventana del compilador aimara:
//! a la izquierda el código aimara, a la derecha la traducción a Rust y abajo la salida.

// En la versión final (release) no se abre la consola negra de Windows junto a la ventana.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod resaltado;
mod rustc;

use aimara::interprete::{Limites, ResultadoEjecucion, ejecutar_en_hilo};
use aimara::{Compilado, compilar};
use eframe::egui::{self, Color32, FontId, Key, KeyboardShortcut, Modifiers, RichText};
use resaltado::{Lenguaje, colorear, numeros_de_linea};
use rustc::ResultadoRustc;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

const EJEMPLOS: &[(&str, &str)] = &[
    ("Hola (variables y jisa)", include_str!("../ejemplos/01_hola.aym")),
    ("Funciones (lurawi)", include_str!("../ejemplos/02_funciones.aym")),
    ("Bucles (muyu)", include_str!("../ejemplos/03_bucles.aym")),
    ("Factorial y Fibonacci", include_str!("../ejemplos/04_factorial.aym")),
    ("Notas (janiwa jisa)", include_str!("../ejemplos/05_notas.aym")),
];

const ATAJO_GUARDAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const ATAJO_ABRIR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const ATAJO_NUEVO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const ATAJO_EJECUTAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);

fn main() -> eframe::Result {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Compilador Aimara → Rust")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Compilador Aimara",
        opciones,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}

/// Acción que quedó esperando porque hay cambios sin guardar.
#[derive(Clone, Copy)]
enum Accion {
    Nuevo,
    Abrir,
    Ejemplo(usize),
    Cerrar,
}

struct Ejecucion {
    receptor: Receiver<ResultadoEjecucion>,
    cancelar: Arc<AtomicBool>,
}

struct App {
    codigo: String,
    ruta: Option<PathBuf>,
    modificado: bool,

    compilado: Compilado,
    /// Última traducción correcta (se sigue mostrando mientras hay errores).
    ultimo_rust: String,

    ejecucion_auto: bool,
    resultado: Option<ResultadoEjecucion>,
    ejecutando: Option<Ejecucion>,
    /// La salida mostrada corresponde a una versión anterior del código.
    salida_desactualizada: bool,

    rustc: Option<ResultadoRustc>,
    rustc_receptor: Option<Receiver<ResultadoRustc>>,

    tamano_fuente: f32,
    mostrar_ayuda: bool,
    pendiente: Option<Accion>,
    puede_cerrar: bool,
    aviso: Option<String>,
    titulo_actual: String,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        ctx.set_theme(egui::ThemePreference::Dark);
        let mut app = App {
            codigo: EJEMPLOS[0].1.to_string(),
            ruta: None,
            modificado: false,
            compilado: Compilado::default(),
            ultimo_rust: String::new(),
            ejecucion_auto: true,
            resultado: None,
            ejecutando: None,
            salida_desactualizada: false,
            rustc: None,
            rustc_receptor: None,
            tamano_fuente: 15.0,
            mostrar_ayuda: false,
            pendiente: None,
            puede_cerrar: false,
            aviso: None,
            titulo_actual: String::new(),
        };
        // `compilador_aimara archivo.aym` abre ese archivo
        if let Some(ruta) = std::env::args_os().nth(1).map(PathBuf::from) {
            match std::fs::read_to_string(&ruta) {
                Ok(texto) => {
                    app.codigo = texto.replace("\r\n", "\n");
                    app.ruta = Some(ruta);
                }
                Err(e) => app.aviso = Some(format!("No se pudo abrir {}: {e}", ruta.display())),
            }
        }
        app.recompilar(ctx);
        app
    }

    // -----------------------------------------------------------------
    // Compilar y ejecutar
    // -----------------------------------------------------------------

    fn recompilar(&mut self, ctx: &egui::Context) {
        self.compilado = compilar(&self.codigo);
        if let Some(rust) = &self.compilado.rust {
            self.ultimo_rust = rust.clone();
        }
        self.rustc = None;
        self.rustc_receptor = None; // un resultado de rustc pendiente sería de la versión anterior
        self.salida_desactualizada = true;
        if self.ejecucion_auto {
            self.ejecutar(ctx);
        }
    }

    fn ejecutar(&mut self, ctx: &egui::Context) {
        if let Some(anterior) = self.ejecutando.take() {
            anterior.cancelar.store(true, Ordering::Relaxed);
        }
        let Some(programa) = self.compilado.programa.clone() else {
            return;
        };
        let (tx, rx) = channel();
        let cancelar = Arc::new(AtomicBool::new(false));
        let cancelar_hilo = cancelar.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let resultado = ejecutar_en_hilo(programa, Limites::default(), Some(cancelar_hilo));
            let _ = tx.send(resultado);
            ctx.request_repaint();
        });
        self.ejecutando = Some(Ejecucion { receptor: rx, cancelar });
    }

    fn verificar_con_rustc(&mut self, ctx: &egui::Context) {
        let Some(rust) = self.compilado.rust.clone() else {
            return;
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rustc::compilar_y_ejecutar(&rust));
            ctx.request_repaint();
        });
        self.rustc = None;
        self.rustc_receptor = Some(rx);
    }

    fn revisar_hilos(&mut self) {
        if let Some(ej) = &self.ejecutando {
            if let Ok(r) = ej.receptor.try_recv() {
                if !r.cancelado {
                    self.resultado = Some(r);
                    self.salida_desactualizada = false;
                }
                self.ejecutando = None;
            }
        }
        if let Some(rx) = &self.rustc_receptor {
            if let Ok(r) = rx.try_recv() {
                self.rustc = Some(r);
                self.rustc_receptor = None;
            }
        }
    }

    // -----------------------------------------------------------------
    // Archivos
    // -----------------------------------------------------------------

    fn pedir(&mut self, accion: Accion, ctx: &egui::Context) {
        if self.modificado {
            self.pendiente = Some(accion);
        } else {
            self.hacer(accion, ctx);
        }
    }

    fn hacer(&mut self, accion: Accion, ctx: &egui::Context) {
        match accion {
            Accion::Nuevo => {
                self.cargar(String::new(), None, ctx);
            }
            Accion::Abrir => {
                let elegido = rfd::FileDialog::new()
                    .add_filter("Programa aimara", &["aym", "txt"])
                    .add_filter("Todos los archivos", &["*"])
                    .pick_file();
                if let Some(ruta) = elegido {
                    match std::fs::read_to_string(&ruta) {
                        Ok(texto) => self.cargar(texto.replace("\r\n", "\n"), Some(ruta), ctx),
                        Err(e) => self.aviso = Some(format!("No se pudo abrir el archivo: {e}")),
                    }
                }
            }
            Accion::Ejemplo(i) => {
                self.cargar(EJEMPLOS[i].1.to_string(), None, ctx);
            }
            Accion::Cerrar => {
                self.puede_cerrar = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn cargar(&mut self, texto: String, ruta: Option<PathBuf>, ctx: &egui::Context) {
        self.codigo = texto;
        self.ruta = ruta;
        self.modificado = false;
        self.resultado = None;
        self.recompilar(ctx);
    }

    /// Guarda el archivo. Devuelve `false` si el usuario canceló.
    fn guardar(&mut self, como: bool) -> bool {
        let ruta = match (&self.ruta, como) {
            (Some(r), false) => r.clone(),
            _ => {
                let nombre = self
                    .ruta
                    .as_ref()
                    .and_then(|r| r.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "programa.aym".into());
                match rfd::FileDialog::new()
                    .add_filter("Programa aimara", &["aym"])
                    .set_file_name(nombre)
                    .save_file()
                {
                    Some(r) => r,
                    None => return false,
                }
            }
        };
        match std::fs::write(&ruta, &self.codigo) {
            Ok(()) => {
                self.ruta = Some(ruta);
                self.modificado = false;
                true
            }
            Err(e) => {
                self.aviso = Some(format!("No se pudo guardar: {e}"));
                false
            }
        }
    }

    fn nombre_archivo(&self) -> String {
        self.ruta
            .as_ref()
            .and_then(|r| r.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "sin título.aym".into())
    }

    // -----------------------------------------------------------------
    // Interfaz
    // -----------------------------------------------------------------

    fn barra_superior(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Archivo", |ui| {
                if ui.add(egui::Button::new("Nuevo").shortcut_text(ctx.format_shortcut(&ATAJO_NUEVO))).clicked() {
                    self.pedir(Accion::Nuevo, &ctx);
                }
                if ui.add(egui::Button::new("Abrir…").shortcut_text(ctx.format_shortcut(&ATAJO_ABRIR))).clicked() {
                    self.pedir(Accion::Abrir, &ctx);
                }
                if ui.add(egui::Button::new("Guardar").shortcut_text(ctx.format_shortcut(&ATAJO_GUARDAR))).clicked() {
                    self.guardar(false);
                }
                if ui.button("Guardar como…").clicked() {
                    self.guardar(true);
                }
                ui.separator();
                if ui.button("Guardar traducción Rust (.rs)…").clicked() {
                    self.guardar_rust();
                }
                ui.separator();
                if ui.button("Salir").clicked() {
                    self.pedir(Accion::Cerrar, &ctx);
                }
            });
            ui.menu_button("Ejemplos", |ui| {
                for (i, (nombre, _)) in EJEMPLOS.iter().enumerate() {
                    if ui.button(*nombre).clicked() {
                        self.pedir(Accion::Ejemplo(i), &ctx);
                    }
                }
            });
            ui.menu_button("Ver", |ui| {
                if ui.button("Letra más grande").clicked() {
                    self.tamano_fuente = (self.tamano_fuente + 1.0).min(32.0);
                }
                if ui.button("Letra más pequeña").clicked() {
                    self.tamano_fuente = (self.tamano_fuente - 1.0).max(9.0);
                }
                ui.separator();
                egui::widgets::global_theme_preference_buttons(ui);
            });
            if ui.button("📖 Palabras clave").clicked() {
                self.mostrar_ayuda = !self.mostrar_ayuda;
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let hay_programa = self.compilado.programa.is_some();
            let boton = egui::Button::new(RichText::new("▶  Ejecutar (F5)").strong());
            if ui.add_enabled(hay_programa, boton).clicked() {
                self.ejecutar(&ctx);
            }
            if ui.checkbox(&mut self.ejecucion_auto, "Ejecutar mientras escribo").changed() && self.ejecucion_auto {
                self.ejecutar(&ctx);
            }
            ui.separator();
            let compilando = self.rustc_receptor.is_some();
            let texto = if compilando { "⏳ Compilando con rustc…" } else { "🦀  Compilar con rustc" };
            if ui
                .add_enabled(hay_programa && !compilando, egui::Button::new(texto))
                .on_hover_text("Compila la traducción con el compilador real de Rust y compara la salida con la del intérprete")
                .clicked()
            {
                self.verificar_con_rustc(&ctx);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let errores = self.compilado.errores.len();
                if errores > 0 {
                    let texto = if errores == 1 { "✖ 1 error".to_string() } else { format!("✖ {errores} errores") };
                    ui.label(RichText::new(texto).color(Color32::from_rgb(0xF1, 0x4C, 0x4C)).strong());
                } else if self.ejecutando.is_some() {
                    ui.spinner();
                    ui.label("Ejecutando…");
                } else {
                    ui.label(RichText::new("✔ Sin errores").color(Color32::from_rgb(0x4E, 0xC9, 0x6B)).strong());
                }
            });
        });
        ui.add_space(4.0);
    }

    fn guardar_rust(&mut self) {
        if self.ultimo_rust.is_empty() {
            return;
        }
        let nombre = self.nombre_archivo().trim_end_matches(".aym").to_string() + ".rs";
        if let Some(ruta) = rfd::FileDialog::new().add_filter("Rust", &["rs"]).set_file_name(nombre).save_file() {
            if let Err(e) = std::fs::write(&ruta, &self.ultimo_rust) {
                self.aviso = Some(format!("No se pudo guardar: {e}"));
            }
        }
    }

    fn panel_salida(&mut self, ui: &mut egui::Ui) {
        let rojo = Color32::from_rgb(0xF1, 0x4C, 0x4C);
        let verde = Color32::from_rgb(0x4E, 0xC9, 0x6B);
        let amarillo = Color32::from_rgb(0xE5, 0xC0, 0x7B);
        let fuente = FontId::monospace(self.tamano_fuente);

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.heading("Salida");
            if !self.compilado.errores.is_empty() {
                ui.label(RichText::new("— corrige los errores para ver la salida").weak());
            } else if self.salida_desactualizada && self.resultado.is_some() {
                ui.label(RichText::new("— salida anterior; presiona ▶ Ejecutar").weak());
            }
        });
        ui.separator();

        egui::ScrollArea::vertical().id_salt("salida").auto_shrink([false, false]).stick_to_bottom(true).show(
            ui,
            |ui| {
                if !self.compilado.errores.is_empty() {
                    for e in &self.compilado.errores {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("Línea {}, col {}", e.pos.linea, e.pos.columna))
                                    .font(fuente.clone())
                                    .color(amarillo),
                            );
                            ui.label(
                                RichText::new(format!("Error {}: {}", e.etapa, e.mensaje)).font(fuente.clone()).color(rojo),
                            );
                        });
                    }
                    return;
                }
                match &self.resultado {
                    None if self.ejecutando.is_some() => {
                        ui.label("Ejecutando…");
                    }
                    None => {
                        ui.label(RichText::new("Presiona ▶ Ejecutar para ver lo que imprime el programa.").weak());
                    }
                    Some(r) => {
                        let color_texto = if self.salida_desactualizada {
                            ui.visuals().weak_text_color()
                        } else {
                            ui.visuals().strong_text_color()
                        };
                        if r.salida.is_empty() && r.error.is_none() {
                            ui.label(RichText::new("(el programa no imprimió nada; usa qillqa(...) para imprimir)").weak());
                        }
                        let texto = r.salida.join("\n");
                        if !texto.is_empty() {
                            ui.add(egui::Label::new(RichText::new(texto).font(fuente.clone()).color(color_texto)).selectable(true));
                        }
                        if let Some(e) = &r.error {
                            ui.label(
                                RichText::new(format!("✖ Error de ejecución (línea {}): {}", e.pos.linea, e.mensaje))
                                    .font(fuente.clone())
                                    .color(rojo),
                            );
                        }
                    }
                }

                // Resultado de la verificación con rustc
                if self.rustc_receptor.is_some() || self.rustc.is_some() {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("Verificación con rustc").strong());
                }
                if self.rustc_receptor.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Compilando el código Rust y ejecutándolo…");
                    });
                }
                if let Some(r) = &self.rustc {
                    match r {
                        ResultadoRustc::Ejecutado { salida, segundos } => {
                            let obtenido: Vec<&str> = salida.lines().collect();
                            let esperado: Option<Vec<&str>> = match &self.resultado {
                                Some(r) if !self.salida_desactualizada && r.error.is_none() => {
                                    Some(r.salida.iter().map(String::as_str).collect())
                                }
                                _ => None,
                            };
                            if esperado.is_none() {
                                ui.label(RichText::new(format!("✔ El programa Rust compiló ({segundos:.1} s). Su salida:")).color(verde));
                                ui.label(RichText::new(salida).font(fuente.clone()));
                            } else if esperado.as_ref() == Some(&obtenido) {
                                ui.label(
                                    RichText::new(format!(
                                        "✔ El programa Rust compiló y su salida es idéntica a la del intérprete ({} líneas, {segundos:.1} s)",
                                        obtenido.len()
                                    ))
                                    .color(verde),
                                );
                            } else {
                                ui.label(RichText::new("⚠ La salida del programa Rust es distinta. Salida de rustc:").color(amarillo));
                                ui.label(RichText::new(salida).font(fuente.clone()));
                            }
                        }
                        ResultadoRustc::ErrorEjecucion { salida, error } => {
                            if !salida.is_empty() {
                                ui.label(RichText::new(salida).font(fuente.clone()));
                            }
                            ui.label(RichText::new(format!("El programa Rust se detuvo con un error:\n{error}")).color(amarillo));
                        }
                        ResultadoRustc::ErrorCompilacion(error) => {
                            ui.label(RichText::new("rustc no pudo compilar la traducción:").color(rojo));
                            ui.label(RichText::new(error).font(FontId::monospace(12.0)));
                        }
                        ResultadoRustc::Problema(p) => {
                            ui.label(RichText::new(p).color(amarillo));
                        }
                    }
                }
            },
        );
    }

    fn panel_codigo(&mut self, ui: &mut egui::Ui) {
        let oscuro = ui.visuals().dark_mode;
        let tam = self.tamano_fuente;
        let linea_error = self.compilado.errores.first().map(|e| e.pos.linea);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Código aimara").heading());
            let nombre = self.nombre_archivo() + if self.modificado { " •" } else { "" };
            ui.label(RichText::new(nombre).weak());
        });
        ui.separator();

        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _ancho: f32| {
            let job = colorear(buf.as_str(), Lenguaje::Aimara, oscuro, tam, linea_error);
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let mut cambio = false;
        egui::ScrollArea::both().id_salt("editor").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                numeros(ui, &self.codigo, tam);
                let respuesta = ui.add(
                    egui::TextEdit::multiline(&mut self.codigo)
                        .id_salt("codigo_aimara")
                        .font(FontId::monospace(tam))
                        .code_editor()
                        .lock_focus(true)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(4, 2))
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .layouter(&mut layouter),
                );
                cambio = respuesta.changed();
            });
        });
        if cambio {
            self.modificado = true;
            self.recompilar(ui.ctx());
        }
    }

    fn panel_rust(&mut self, ui: &mut egui::Ui) {
        let oscuro = ui.visuals().dark_mode;
        let tam = self.tamano_fuente;
        let desactualizado = !self.compilado.errores.is_empty();

        ui.horizontal(|ui| {
            ui.label(RichText::new("Traducción a Rust").heading());
            if desactualizado && !self.ultimo_rust.is_empty() {
                ui.label(RichText::new("(última versión sin errores)").weak());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("📋 Copiar").clicked() {
                    ui.ctx().copy_text(self.ultimo_rust.clone());
                }
            });
        });
        ui.separator();

        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _ancho: f32| {
            let job = colorear(buf.as_str(), Lenguaje::Rust, oscuro, tam, None);
            ui.fonts_mut(|f| f.layout_job(job))
        };
        egui::ScrollArea::both().id_salt("rust").auto_shrink([false, false]).show(ui, |ui| {
            if desactualizado {
                ui.set_opacity(0.45);
            }
            ui.horizontal_top(|ui| {
                numeros(ui, &self.ultimo_rust, tam);
                let mut solo_lectura = self.ultimo_rust.as_str();
                ui.add(
                    egui::TextEdit::multiline(&mut solo_lectura)
                        .id_salt("codigo_rust")
                        .font(FontId::monospace(tam))
                        .code_editor()
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(4, 2))
                        .desired_width(f32::INFINITY)
                        .layouter(&mut layouter),
                );
            });
        });
    }

    fn ventana_ayuda(&mut self, ctx: &egui::Context) {
        let mut abierta = self.mostrar_ayuda;
        egui::Window::new("📖 Palabras clave del lenguaje")
            .open(&mut abierta)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("palabras").striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                    ui.label(RichText::new("Aimara").strong());
                    ui.label(RichText::new("Significado").strong());
                    ui.label(RichText::new("Rust").strong());
                    ui.end_row();
                    for (palabra, significado, rust) in aimara::lexer::PALABRAS_CLAVE {
                        ui.label(RichText::new(*palabra).monospace().color(Color32::from_rgb(0xC5, 0x86, 0xC0)));
                        ui.label(*significado);
                        ui.label(RichText::new(*rust).monospace());
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.label(RichText::new("Ejemplo").strong());
                ui.label(
                    RichText::new(
                        "jakhu edad = 18\nlurawi doble(jakhu x) jakhu {\n    kuttaya x * 2\n}\njisa edad >= 18 {\n    qillqa(\"Mayor:\", doble(edad))\n} janiwa {\n    qillqa(\"Menor\")\n}",
                    )
                    .monospace(),
                );
                ui.add_space(6.0);
                ui.label("Operadores: + - * / %   == != < > <= >=   && || !   += -= *= /=");
                ui.label("Comentarios: # hasta el final de la línea");
                ui.label("Textos: \"entre comillas\" o 'entre comillas simples'");
            });
        self.mostrar_ayuda = abierta;
    }

    fn dialogo_cambios(&mut self, ctx: &egui::Context) {
        let Some(accion) = self.pendiente else {
            return;
        };
        let mut decision: Option<bool> = None; // Some(true)=guardar, Some(false)=descartar
        let mut cancelar = false;
        egui::Window::new("Cambios sin guardar")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("«{}» tiene cambios sin guardar. ¿Quieres guardarlos?", self.nombre_archivo()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Guardar").clicked() {
                        decision = Some(true);
                    }
                    if ui.button("No guardar").clicked() {
                        decision = Some(false);
                    }
                    if ui.button("Cancelar").clicked() {
                        cancelar = true;
                    }
                });
            });
        if cancelar {
            self.pendiente = None;
        } else if let Some(guardar) = decision {
            self.pendiente = None;
            if guardar && !self.guardar(false) {
                return;
            }
            self.modificado = false;
            self.hacer(accion, ctx);
        }
    }

    fn atajos(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_shortcut(&ATAJO_GUARDAR)) {
            self.guardar(false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ATAJO_ABRIR)) {
            self.pedir(Accion::Abrir, ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ATAJO_NUEVO)) {
            self.pedir(Accion::Nuevo, ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&ATAJO_EJECUTAR)) {
            self.ejecutar(ctx);
        }
        // Preguntar antes de cerrar si hay cambios
        if ctx.input(|i| i.viewport().close_requested()) && self.modificado && !self.puede_cerrar {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pendiente = Some(Accion::Cerrar);
        }
    }

    fn actualizar_titulo(&mut self, ctx: &egui::Context) {
        let titulo = format!(
            "{}{} — Compilador Aimara → Rust",
            if self.modificado { "• " } else { "" },
            self.nombre_archivo()
        );
        if titulo != self.titulo_actual {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titulo.clone()));
            self.titulo_actual = titulo;
        }
    }
}

/// Columna con los números de línea, alineada con el editor.
fn numeros(ui: &mut egui::Ui, texto: &str, tam: f32) {
    let mut numeros = numeros_de_linea(texto);
    let ancho = (numeros.lines().last().map_or(1, str::len) as f32) * tam * 0.62 + 12.0;
    let color = resaltado::texto_tenue(ui);
    let mut layouter = move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, _ancho: f32| {
        let job = egui::text::LayoutJob::simple(buf.as_str().to_string(), FontId::monospace(tam), color, f32::INFINITY);
        ui.fonts_mut(|f| f.layout_job(job))
    };
    ui.add(
        egui::TextEdit::multiline(&mut numeros)
            .id_salt(ui.next_auto_id())
            .interactive(false)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(4, 2))
            .desired_width(ancho)
            .desired_rows(1)
            .align(egui::Align2::RIGHT_TOP)
            .layouter(&mut layouter),
    );
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.revisar_hilos();
        self.atajos(&ctx);
        self.actualizar_titulo(&ctx);

        egui::Panel::top("barra").show(ui, |ui| self.barra_superior(ui));
        egui::Panel::bottom("salida")
            .resizable(true)
            .default_size(230.0)
            .min_size(80.0)
            .show(ui, |ui| self.panel_salida(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            ui.columns(2, |columnas| {
                self.panel_codigo(&mut columnas[0]);
                self.panel_rust(&mut columnas[1]);
            });
        });

        self.ventana_ayuda(&ctx);
        self.dialogo_cambios(&ctx);

        if let Some(aviso) = self.aviso.clone() {
            let mut abierto = true;
            egui::Window::new("Aviso").collapsible(false).open(&mut abierto).show(&ctx, |ui| {
                ui.label(aviso);
            });
            if !abierto {
                self.aviso = None;
            }
        }
    }
}
