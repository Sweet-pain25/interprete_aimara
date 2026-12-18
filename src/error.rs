//! Errores del compilador con su posición en el código fuente.

use std::fmt;

/// Posición en el código fuente (línea y columna empiezan en 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub linea: usize,
    pub columna: usize,
}

impl Pos {
    pub fn new(linea: usize, columna: usize) -> Self {
        Pos { linea, columna }
    }
}

/// Etapa del compilador en la que ocurrió el error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etapa {
    Lexico,
    Sintactico,
    Semantico,
    Ejecucion,
}

impl fmt::Display for Etapa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texto = match self {
            Etapa::Lexico => "léxico",
            Etapa::Sintactico => "sintáctico",
            Etapa::Semantico => "semántico",
            Etapa::Ejecucion => "de ejecución",
        };
        write!(f, "{texto}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorCompilacion {
    pub etapa: Etapa,
    pub pos: Pos,
    pub mensaje: String,
}

impl ErrorCompilacion {
    pub fn new(etapa: Etapa, pos: Pos, mensaje: impl Into<String>) -> Self {
        ErrorCompilacion { etapa, pos, mensaje: mensaje.into() }
    }
}

impl fmt::Display for ErrorCompilacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Error {} (línea {}, columna {}): {}",
            self.etapa, self.pos.linea, self.pos.columna, self.mensaje
        )
    }
}

impl std::error::Error for ErrorCompilacion {}
