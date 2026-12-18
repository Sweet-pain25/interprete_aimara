//! Compilador educativo de un lenguaje con palabras clave en aimara.
//!
//! Etapas:  texto → [lexer] → tokens → [parser] → AST → [semántico] → AST con tipos
//!          → [traductor] → código Rust      y      → [intérprete] → salida

pub mod ast;
pub mod error;
pub mod interprete;
pub mod lexer;
pub mod parser;
pub mod semantico;
pub mod traductor;

pub use error::{ErrorCompilacion, Etapa, Pos};

/// Resultado de compilar un texto (sin ejecutarlo).
#[derive(Debug, Clone, Default)]
pub struct Compilado {
    /// AST con tipos, solo si no hubo errores.
    pub programa: Option<ast::Programa>,
    /// Código Rust, solo si no hubo errores.
    pub rust: Option<String>,
    pub errores: Vec<ErrorCompilacion>,
}

/// Ejecuta lexer, parser, análisis semántico y traductor.
pub fn compilar(codigo: &str) -> Compilado {
    let mut programa = match parser::parsear(codigo) {
        Ok(p) => p,
        Err(e) => return Compilado { errores: vec![e], ..Default::default() },
    };
    let errores = semantico::analizar(&mut programa);
    if !errores.is_empty() {
        return Compilado { errores, ..Default::default() };
    }
    let rust = traductor::traducir(&programa);
    Compilado { programa: Some(programa), rust: Some(rust), errores: Vec::new() }
}
