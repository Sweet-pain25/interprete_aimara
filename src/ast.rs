//! Árbol de sintaxis abstracta (AST).

use crate::error::Pos;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    /// `jakhu`: número entero (i64 en Rust)
    Jakhu,
    /// `chikata`: número decimal (f64 en Rust)
    Chikata,
    /// `aru`: texto (String en Rust)
    Aru,
    /// Resultado de una comparación (bool en Rust). No se puede declarar.
    Chiqa,
    /// Sin valor (funciones que no retornan nada).
    Nada,
}

impl Tipo {
    pub fn es_numero(self) -> bool {
        matches!(self, Tipo::Jakhu | Tipo::Chikata)
    }

    pub fn en_rust(self) -> &'static str {
        match self {
            Tipo::Jakhu => "i64",
            Tipo::Chikata => "f64",
            Tipo::Aru => "String",
            Tipo::Chiqa => "bool",
            Tipo::Nada => "()",
        }
    }
}

impl fmt::Display for Tipo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texto = match self {
            Tipo::Jakhu => "jakhu (entero)",
            Tipo::Chikata => "chikata (decimal)",
            Tipo::Aru => "aru (texto)",
            Tipo::Chiqa => "condición (verdadero/falso)",
            Tipo::Nada => "nada",
        };
        write!(f, "{texto}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpBin {
    Suma,
    Resta,
    Mult,
    Div,
    Modulo,
    Igual,
    Distinto,
    Menor,
    Mayor,
    MenorIgual,
    MayorIgual,
    Y,
    O,
}

impl OpBin {
    pub fn simbolo(self) -> &'static str {
        match self {
            OpBin::Suma => "+",
            OpBin::Resta => "-",
            OpBin::Mult => "*",
            OpBin::Div => "/",
            OpBin::Modulo => "%",
            OpBin::Igual => "==",
            OpBin::Distinto => "!=",
            OpBin::Menor => "<",
            OpBin::Mayor => ">",
            OpBin::MenorIgual => "<=",
            OpBin::MayorIgual => ">=",
            OpBin::Y => "&&",
            OpBin::O => "||",
        }
    }

    /// Precedencia (mayor número = se evalúa primero). Igual a la de Rust.
    pub fn precedencia(self) -> u8 {
        match self {
            OpBin::O => 1,
            OpBin::Y => 2,
            OpBin::Igual
            | OpBin::Distinto
            | OpBin::Menor
            | OpBin::Mayor
            | OpBin::MenorIgual
            | OpBin::MayorIgual => 3,
            OpBin::Suma | OpBin::Resta => 4,
            OpBin::Mult | OpBin::Div | OpBin::Modulo => 5,
        }
    }

    pub fn es_comparacion(self) -> bool {
        self.precedencia() == 3
    }

    pub fn es_aritmetica(self) -> bool {
        self.precedencia() >= 4
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpUn {
    Negativo,
    No,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Entero(i64),
    Decimal(f64),
    Texto(String),
    Variable(String),
    Binaria(Box<Expr>, OpBin, Box<Expr>),
    Unaria(OpUn, Box<Expr>),
    Llamada(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub pos: Pos,
    /// Tipo calculado por el análisis semántico.
    pub tipo: Tipo,
}

impl Expr {
    pub fn new(kind: ExprKind, pos: Pos) -> Self {
        Expr { kind, pos, tipo: Tipo::Nada }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parametro {
    pub tipo: Tipo,
    pub nombre: String,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Funcion {
    pub nombre: String,
    pub parametros: Vec<Parametro>,
    pub retorno: Tipo,
    pub cuerpo: Vec<Sentencia>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SentKind {
    /// `jakhu x = 5`
    Declaracion { tipo: Tipo, nombre: String, valor: Expr },
    /// `x = 5`, `x += 1`
    Asignacion { nombre: String, op: Option<OpBin>, valor: Expr },
    /// `lurawi nombre(params) tipo { ... }`
    Funcion(Funcion),
    /// `jisa cond { ... } janiwa { ... }`
    Si { condicion: Expr, entonces: Vec<Sentencia>, sino: Option<Vec<Sentencia>> },
    /// `muyu cond { ... }`
    Mientras { condicion: Expr, cuerpo: Vec<Sentencia> },
    /// `kuttaya valor`
    Retornar(Option<Expr>),
    /// `qillqa(a, b, ...)`
    Imprimir(Vec<Expr>),
    /// `nombre(args)` usado como sentencia
    Llamada(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sentencia {
    pub kind: SentKind,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Programa {
    pub sentencias: Vec<Sentencia>,
}
