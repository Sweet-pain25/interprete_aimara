//! Compila el código Rust traducido con el `rustc` real y ejecuta el programa,
//! para comprobar que la traducción funciona y da la misma salida que el intérprete.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub enum ResultadoRustc {
    /// Compiló y se ejecutó.
    Ejecutado { salida: String, segundos: f32 },
    /// rustc encontró errores (no debería pasar si la traducción es correcta).
    ErrorCompilacion(String),
    /// El programa compilado falló al ejecutarse (división entre cero, desbordamiento...).
    ErrorEjecucion { salida: String, error: String },
    /// No se encontró rustc u otro problema del sistema.
    Problema(String),
}

fn comando(programa: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(programa);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn carpeta_temporal() -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static CONTADOR: AtomicU32 = AtomicU32::new(0);
    let n = CONTADOR.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("compilador_aimara_{}_{n}", std::process::id()))
}

pub fn compilar_y_ejecutar(codigo_rust: &str) -> ResultadoRustc {
    let inicio = Instant::now();
    let carpeta = carpeta_temporal();
    if let Err(e) = std::fs::create_dir_all(&carpeta) {
        return ResultadoRustc::Problema(format!("no se pudo crear la carpeta temporal: {e}"));
    }
    let fuente = carpeta.join("programa.rs");
    let ejecutable = carpeta.join(if cfg!(windows) { "programa.exe" } else { "programa" });
    if let Err(e) = std::fs::write(&fuente, codigo_rust) {
        return ResultadoRustc::Problema(format!("no se pudo escribir el archivo: {e}"));
    }

    let compilacion = comando("rustc")
        .arg("--edition=2021")
        .arg("-o")
        .arg(&ejecutable)
        .arg(&fuente)
        .stdin(Stdio::null())
        .output();
    let compilacion = match compilacion {
        Ok(o) => o,
        Err(e) => {
            return ResultadoRustc::Problema(format!(
                "no se encontró 'rustc' ({e}). Instala Rust desde https://rustup.rs y vuelve a abrir el programa."
            ));
        }
    };
    if !compilacion.status.success() {
        return ResultadoRustc::ErrorCompilacion(String::from_utf8_lossy(&compilacion.stderr).into_owned());
    }

    // Ejecutar con un límite de tiempo
    let hijo = comando(&ejecutable.to_string_lossy())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut hijo = match hijo {
        Ok(h) => h,
        Err(e) => return ResultadoRustc::Problema(format!("no se pudo ejecutar el programa compilado: {e}")),
    };
    // Leer la salida en otros hilos para que el programa no se bloquee si imprime mucho.
    let leer = |flujo: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut texto = Vec::new();
            if let Some(mut f) = flujo {
                let _ = f.read_to_end(&mut texto);
            }
            String::from_utf8_lossy(&texto).replace("\r\n", "\n")
        })
    };
    let hilo_salida = leer(hijo.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>));
    let hilo_error = leer(hijo.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>));

    let limite = Instant::now() + Duration::from_secs(10);
    let estado = loop {
        match hijo.try_wait() {
            Ok(Some(estado)) => break estado,
            Ok(None) if Instant::now() > limite => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                return ResultadoRustc::Problema(
                    "el programa compilado tardó más de 10 segundos y se detuvo (¿bucle infinito?)".into(),
                );
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return ResultadoRustc::Problema(format!("error esperando al programa: {e}")),
        }
    };
    let salida = hilo_salida.join().unwrap_or_default();
    let error = hilo_error.join().unwrap_or_default();
    let _ = std::fs::remove_dir_all(&carpeta);

    if estado.success() {
        ResultadoRustc::Ejecutado { salida, segundos: inicio.elapsed().as_secs_f32() }
    } else {
        ResultadoRustc::ErrorEjecucion { salida, error }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compila_y_ejecuta() {
        let rust = aimara::compilar("jakhu x = 6 qillqa(\"x * 7 =\", x * 7)").rust.unwrap();
        match compilar_y_ejecutar(&rust) {
            ResultadoRustc::Ejecutado { salida, .. } => assert_eq!(salida, "x * 7 = 42\n"),
            otro => panic!("{otro:?}"),
        }
    }

    #[test]
    fn error_en_ejecucion() {
        let rust = aimara::compilar("jakhu c = 0 qillqa(10 / c)").rust.unwrap();
        assert!(matches!(compilar_y_ejecutar(&rust), ResultadoRustc::ErrorEjecucion { .. }));
    }
}
