//! Versión de consola del compilador.
//!
//! Uso:
//!   aimara archivo.aym            traduce a Rust y ejecuta
//!   aimara archivo.aym --rust     solo muestra el código Rust
//!   aimara archivo.aym --tokens   muestra los tokens
//!   aimara archivo.aym --ast      muestra el árbol sintáctico

use aimara::interprete::{Limites, ejecutar_en_hilo};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(ruta) = args.iter().find(|a| !a.starts_with("--")) else {
        eprintln!("Uso: aimara <archivo.aym> [--rust | --tokens | --ast]");
        return ExitCode::from(2);
    };
    let codigo = match std::fs::read_to_string(ruta) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("No se pudo leer '{ruta}': {e}");
            return ExitCode::from(2);
        }
    };
    let opcion = |o: &str| args.iter().any(|a| a == o);

    if opcion("--tokens") {
        match aimara::lexer::tokenizar(&codigo) {
            Ok(tokens) => {
                for t in tokens {
                    println!("{:>4}:{:<3} {:?}", t.pos.linea, t.pos.columna, t.tipo);
                }
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::FAILURE;
            }
        }
    }

    let compilado = aimara::compilar(&codigo);
    if !compilado.errores.is_empty() {
        for e in &compilado.errores {
            eprintln!("{e}");
        }
        return ExitCode::FAILURE;
    }
    let programa = compilado.programa.unwrap();

    if opcion("--ast") {
        println!("{programa:#?}");
        return ExitCode::SUCCESS;
    }
    if opcion("--rust") {
        print!("{}", compilado.rust.unwrap());
        return ExitCode::SUCCESS;
    }

    println!("===== Código Rust =====");
    print!("{}", compilado.rust.unwrap());
    println!("===== Salida =====");
    let resultado = ejecutar_en_hilo(programa, Limites::default(), None);
    for linea in &resultado.salida {
        println!("{linea}");
    }
    if let Some(e) = resultado.error {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
