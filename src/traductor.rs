//! Traductor: convierte el AST (ya revisado por el análisis semántico) en código Rust.

use crate::ast::*;
use crate::semantico::nombre_rust;
use std::collections::HashMap;

const SANGRIA: &str = "    ";

/// Cómo se va a usar una expresión en Rust (importa para los textos `String`).
#[derive(Clone, Copy, PartialEq)]
enum Uso {
    /// Se necesita un valor propio: las variables de texto se copian con `.clone()`.
    Valor,
    /// Solo se lee (dentro de `println!`/`format!` o en comparaciones): no hace falta copiar.
    Lectura,
}

/// Precedencia mayor que la de cualquier operador binario (para forzar paréntesis).
const PREC_UNARIA: u8 = 6;

pub fn traducir(programa: &Programa) -> String {
    let mut t = Traductor {
        salida: String::new(),
        nivel: 0,
        funciones: HashMap::new(),
        ambitos: vec![HashMap::new()],
        retorno_actual: Tipo::Nada,
    };
    for s in &programa.sentencias {
        if let SentKind::Funcion(f) = &s.kind {
            t.funciones
                .insert(f.nombre.clone(), f.parametros.iter().map(|p| p.tipo).collect());
        }
    }

    t.linea("// Código Rust generado automáticamente desde aimara");
    t.linea("#![allow(unused, non_snake_case, unconditional_panic, arithmetic_overflow)]");
    t.linea("");

    for s in &programa.sentencias {
        if let SentKind::Funcion(f) = &s.kind {
            t.funcion(f);
            t.linea("");
        }
    }

    t.linea("fn main() {");
    t.nivel += 1;
    for s in &programa.sentencias {
        if !matches!(s.kind, SentKind::Funcion(_)) {
            t.sentencia(s);
        }
    }
    t.nivel -= 1;
    t.linea("}");
    t.salida
}

struct Traductor {
    salida: String,
    nivel: usize,
    /// Tipos de los parámetros de cada función.
    funciones: HashMap<String, Vec<Tipo>>,
    /// Tipos de las variables visibles.
    ambitos: Vec<HashMap<String, Tipo>>,
    retorno_actual: Tipo,
}

impl Traductor {
    fn linea(&mut self, texto: &str) {
        if !texto.is_empty() {
            for _ in 0..self.nivel {
                self.salida.push_str(SANGRIA);
            }
        }
        self.salida.push_str(texto);
        self.salida.push('\n');
    }

    fn tipo_variable(&self, nombre: &str) -> Tipo {
        self.ambitos.iter().rev().find_map(|a| a.get(nombre).copied()).unwrap_or(Tipo::Nada)
    }

    fn funcion(&mut self, f: &Funcion) {
        let params: Vec<String> = f
            .parametros
            .iter()
            .map(|p| format!("mut {}: {}", nombre_rust(&p.nombre), p.tipo.en_rust()))
            .collect();
        let retorno = if f.retorno == Tipo::Nada { String::new() } else { format!(" -> {}", f.retorno.en_rust()) };
        self.linea(&format!("fn {}({}){} {{", nombre_rust(&f.nombre), params.join(", "), retorno));

        let anteriores = std::mem::replace(
            &mut self.ambitos,
            vec![f.parametros.iter().map(|p| (p.nombre.clone(), p.tipo)).collect()],
        );
        self.retorno_actual = f.retorno;
        self.bloque(&f.cuerpo);
        self.retorno_actual = Tipo::Nada;
        self.ambitos = anteriores;

        self.linea("}");
    }

    fn bloque(&mut self, sentencias: &[Sentencia]) {
        self.nivel += 1;
        self.ambitos.push(HashMap::new());
        for s in sentencias {
            self.sentencia(s);
        }
        self.ambitos.pop();
        self.nivel -= 1;
    }

    fn sentencia(&mut self, s: &Sentencia) {
        match &s.kind {
            SentKind::Declaracion { tipo, nombre, valor } => {
                let v = self.convertir(valor, *tipo);
                self.linea(&format!("let mut {}: {} = {};", nombre_rust(nombre), tipo.en_rust(), v));
                self.ambitos.last_mut().unwrap().insert(nombre.clone(), *tipo);
            }
            SentKind::Asignacion { nombre, op, valor } => {
                let n = nombre_rust(nombre);
                let t_var = self.tipo_variable(nombre);
                let texto = match op {
                    None => format!("{n} = {};", self.convertir(valor, t_var)),
                    Some(OpBin::Suma) if t_var == Tipo::Aru => {
                        format!("{n} = format!(\"{{}}{{}}\", {n}, {});", self.expr(valor, Uso::Lectura, 0))
                    }
                    Some(op) => format!("{n} {}= {};", op.simbolo(), self.convertir(valor, t_var)),
                };
                self.linea(&texto);
            }
            SentKind::Funcion(_) => {} // se traducen fuera de main
            SentKind::Si { condicion, entonces, sino } => {
                let c = self.expr(condicion, Uso::Valor, 0);
                self.linea(&format!("if {c} {{"));
                self.bloque(entonces);
                self.sino(sino.as_deref());
            }
            SentKind::Mientras { condicion, cuerpo } => {
                let c = self.expr(condicion, Uso::Valor, 0);
                self.linea(&format!("while {c} {{"));
                self.bloque(cuerpo);
                self.linea("}");
            }
            SentKind::Retornar(None) => self.linea("return;"),
            SentKind::Retornar(Some(v)) => {
                let texto = self.convertir(v, self.retorno_actual);
                self.linea(&format!("return {texto};"));
            }
            SentKind::Imprimir(args) => {
                let grupos: Vec<Vec<&Expr>> = args
                    .iter()
                    .map(|a| {
                        let mut partes = Vec::new();
                        juntar_textos(a, &mut partes);
                        partes
                    })
                    .collect();
                let texto = self.plantilla("println!", &grupos, " ");
                self.linea(&format!("{texto};"));
            }
            SentKind::Llamada(e) => {
                let texto = self.expr(e, Uso::Valor, 0);
                self.linea(&format!("{texto};"));
            }
        }
    }

    fn sino(&mut self, sino: Option<&[Sentencia]>) {
        match sino {
            None => self.linea("}"),
            // `janiwa jisa ...` → `} else if ... {`
            Some([unica]) if matches!(unica.kind, SentKind::Si { .. }) => {
                let SentKind::Si { condicion, entonces, sino } = &unica.kind else { unreachable!() };
                let c = self.expr(condicion, Uso::Valor, 0);
                self.linea(&format!("}} else if {c} {{"));
                self.bloque(entonces);
                self.sino(sino.as_deref());
            }
            Some(bloque) => {
                self.linea("} else {");
                self.bloque(bloque);
                self.linea("}");
            }
        }
    }

    /// Traduce `e` para guardarlo donde se espera `destino`.
    /// Un jakhu que va a un chikata se convierte con `as f64` (o `5.0` si es un número escrito).
    fn convertir(&self, e: &Expr, destino: Tipo) -> String {
        if destino == Tipo::Chikata && e.tipo == Tipo::Jakhu {
            if let ExprKind::Entero(v) = e.kind {
                return format!("{v}.0");
            }
            return format!("{} as f64", self.expr(e, Uso::Valor, PREC_UNARIA));
        }
        self.expr(e, Uso::Valor, 0)
    }

    /// Arma `println!("...", args)` o `format!("...", args)`.
    /// Los textos escritos se ponen dentro del formato; el resto va como `{}`.
    /// `grupos` se separan con `separador`; las partes de un grupo van pegadas.
    fn plantilla(&self, macro_: &str, grupos: &[Vec<&Expr>], separador: &str) -> String {
        let mut formato = String::new();
        let mut valores = Vec::new();
        for (i, grupo) in grupos.iter().enumerate() {
            if i > 0 {
                formato.push_str(separador);
            }
            for parte in grupo {
                match &parte.kind {
                    ExprKind::Texto(t) => {
                        let escapado = format!("{t:?}");
                        let interior = &escapado[1..escapado.len() - 1];
                        formato.push_str(&interior.replace('{', "{{").replace('}', "}}"));
                    }
                    _ => {
                        formato.push_str("{}");
                        valores.push(self.expr(parte, Uso::Lectura, 0));
                    }
                }
            }
        }
        if macro_ == "println!" && formato.is_empty() {
            return "println!()".to_string();
        }
        if valores.is_empty() {
            if macro_ == "format!" {
                return format!("String::from(\"{}\")", formato.replace("{{", "{").replace("}}", "}"));
            }
            return format!("{macro_}(\"{formato}\")");
        }
        format!("{macro_}(\"{formato}\", {})", valores.join(", "))
    }

    /// Operando de una operación entre jakhu y chikata: el jakhu se convierte a f64.
    fn operando_decimal(&self, e: &Expr, prec: u8) -> String {
        if e.tipo == Tipo::Jakhu {
            if let ExprKind::Entero(v) = e.kind {
                return envolver_negativo(format!("{v}.0"), v < 0, prec);
            }
            // Siempre entre paréntesis: `x as f64 < y` confundiría a Rust.
            return format!("({} as f64)", self.expr(e, Uso::Valor, PREC_UNARIA));
        }
        self.expr(e, Uso::Valor, prec)
    }

    /// Operando de texto dentro de una comparación.
    fn operando_texto(&self, e: &Expr, op: OpBin, prec: u8) -> String {
        match &e.kind {
            ExprKind::Texto(t) if matches!(op, OpBin::Igual | OpBin::Distinto) => format!("{t:?}"),
            ExprKind::Texto(t) => format!("String::from({t:?})"),
            _ => self.expr(e, Uso::Lectura, prec),
        }
    }

    /// Traduce una expresión. `prec_padre` es la precedencia que exige quien la contiene:
    /// si la de esta expresión es menor, se agregan paréntesis.
    fn expr(&self, e: &Expr, uso: Uso, prec_padre: u8) -> String {
        match &e.kind {
            ExprKind::Entero(v) => envolver_negativo(v.to_string(), *v < 0, prec_padre),
            ExprKind::Decimal(v) => envolver_negativo(format!("{v:?}"), *v < 0.0, prec_padre),
            ExprKind::Texto(t) => match uso {
                Uso::Lectura => format!("{t:?}"),
                Uso::Valor => format!("String::from({t:?})"),
            },
            ExprKind::Variable(n) => {
                let n = nombre_rust(n);
                if e.tipo == Tipo::Aru && uso == Uso::Valor { format!("{n}.clone()") } else { n }
            }
            ExprKind::Llamada(nombre, args) => {
                let parametros = self.funciones.get(nombre);
                let valores: Vec<String> = args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| match parametros.and_then(|p| p.get(i)) {
                        Some(&destino) => self.convertir(a, destino),
                        None => self.expr(a, Uso::Valor, 0),
                    })
                    .collect();
                format!("{}({})", nombre_rust(nombre), valores.join(", "))
            }
            ExprKind::Unaria(op, interior) => {
                let simbolo = match op {
                    OpUn::Negativo => "-",
                    OpUn::No => "!",
                };
                let texto = format!("{simbolo}{}", self.expr(interior, Uso::Valor, PREC_UNARIA));
                if prec_padre > PREC_UNARIA { format!("({texto})") } else { texto }
            }
            ExprKind::Binaria(..) if e.tipo == Tipo::Aru => {
                // Unir textos: a + " " + b  →  format!("{}{}{}", a, " ", b)
                let mut partes = Vec::new();
                juntar_textos(e, &mut partes);
                self.plantilla("format!", &[partes], "")
            }
            ExprKind::Binaria(izq, op, der) => {
                let prec = op.precedencia();
                // Asociativo a la izquierda; Rust no permite encadenar comparaciones (a < b < c).
                let prec_izq = if op.es_comparacion() { prec + 1 } else { prec };
                let prec_der = prec + 1;
                let mezcla = izq.tipo.es_numero() && der.tipo.es_numero() && izq.tipo != der.tipo;
                let (a, b) = if mezcla {
                    (self.operando_decimal(izq, prec_izq), self.operando_decimal(der, prec_der))
                } else if izq.tipo == Tipo::Aru && op.es_comparacion() {
                    (self.operando_texto(izq, *op, prec_izq), self.operando_texto(der, *op, prec_der))
                } else {
                    (self.expr(izq, Uso::Valor, prec_izq), self.expr(der, Uso::Valor, prec_der))
                };
                let texto = format!("{a} {} {b}", op.simbolo());
                if prec < prec_padre { format!("({texto})") } else { texto }
            }
        }
    }
}

fn envolver_negativo(texto: String, negativo: bool, prec_padre: u8) -> String {
    if negativo && prec_padre > PREC_UNARIA { format!("({texto})") } else { texto }
}

/// Aplana una cadena de sumas de texto: ((a + b) + c) → [a, b, c].
fn juntar_textos<'a>(e: &'a Expr, partes: &mut Vec<&'a Expr>) {
    match &e.kind {
        ExprKind::Binaria(izq, OpBin::Suma, der) if e.tipo == Tipo::Aru => {
            juntar_textos(izq, partes);
            juntar_textos(der, partes);
        }
        _ => partes.push(e),
    }
}
