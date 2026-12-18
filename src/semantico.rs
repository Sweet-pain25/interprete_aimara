//! Análisis semántico: tipos, variables declaradas, funciones y ámbitos.
//!
//! Además de buscar errores, anota en cada expresión su tipo (`Expr::tipo`),
//! que luego usan el traductor y el intérprete.

use crate::ast::*;
use crate::error::{ErrorCompilacion, Etapa, Pos};
use std::collections::HashMap;

/// Firma de una función: tipos de los parámetros y del retorno.
#[derive(Debug, Clone)]
struct Firma {
    parametros: Vec<Tipo>,
    retorno: Tipo,
}

/// Palabras reservadas de Rust que se pueden escribir como `r#nombre`.
pub const RESERVADAS_RUST: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern", "false", "fn",
    "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become",
    "box", "do", "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// Nombres que Rust no permite ni con `r#`.
const PROHIBIDAS_RUST: &[&str] = &["self", "Self", "super", "crate", "_"];

/// Nombres que el código Rust generado necesita para sí mismo.
const RESERVADAS_TRADUCCION: &[&str] = &["main", "println", "format", "String", "i64", "f64", "bool"];

/// Convierte un nombre aimara en un identificador válido de Rust.
/// `k'ari` → `k_ari`, `type` → `r#type`.
pub fn nombre_rust(nombre: &str) -> String {
    let limpio = nombre.replace('\'', "_");
    if RESERVADAS_RUST.contains(&limpio.as_str()) { format!("r#{limpio}") } else { limpio }
}

struct Analizador {
    funciones: HashMap<String, Firma>,
    /// Pila de ámbitos: cada uno guarda nombre → tipo.
    ambitos: Vec<HashMap<String, Tipo>>,
    /// Función que se está analizando (para validar `kuttaya`).
    funcion_actual: Option<(String, Tipo)>,
    /// Nombre en Rust → nombre original (para detectar choques como `k'ari` y `k_ari`).
    nombres_rust: HashMap<String, String>,
    errores: Vec<ErrorCompilacion>,
}

/// Analiza el programa. Devuelve todos los errores encontrados (vacío = correcto).
pub fn analizar(programa: &mut Programa) -> Vec<ErrorCompilacion> {
    let mut a = Analizador {
        funciones: HashMap::new(),
        ambitos: vec![HashMap::new()],
        funcion_actual: None,
        nombres_rust: HashMap::new(),
        errores: Vec::new(),
    };

    // Primera pasada: registrar todas las funciones (se pueden llamar antes de declararlas).
    for s in &programa.sentencias {
        if let SentKind::Funcion(f) = &s.kind {
            a.validar_nombre(&f.nombre, f.pos);
            if a.funciones.contains_key(&f.nombre) {
                a.error(f.pos, format!("la función '{}' ya fue declarada antes", f.nombre));
            } else {
                a.funciones.insert(
                    f.nombre.clone(),
                    Firma { parametros: f.parametros.iter().map(|p| p.tipo).collect(), retorno: f.retorno },
                );
            }
        }
    }

    // Segunda pasada: revisar cada sentencia.
    a.bloque_sin_ambito(&mut programa.sentencias);
    a.errores.sort_by_key(|e| (e.pos.linea, e.pos.columna));
    a.errores
}

impl Analizador {
    fn error(&mut self, pos: Pos, mensaje: impl Into<String>) {
        self.errores.push(ErrorCompilacion::new(Etapa::Semantico, pos, mensaje));
    }

    fn validar_nombre(&mut self, nombre: &str, pos: Pos) {
        let limpio = nombre.replace('\'', "_");
        if PROHIBIDAS_RUST.contains(&limpio.as_str()) || RESERVADAS_TRADUCCION.contains(&limpio.as_str()) {
            self.error(pos, format!("'{nombre}' es un nombre reservado en Rust; elige otro nombre"));
            return;
        }
        if limpio.starts_with("__") {
            self.error(pos, format!("'{nombre}': los nombres no pueden empezar con dos guiones bajos"));
            return;
        }
        match self.nombres_rust.get(&limpio) {
            Some(original) if original != nombre => {
                let mensaje = format!(
                    "'{nombre}' y '{original}' se traducirían igual a Rust ('{limpio}'); usa nombres distintos"
                );
                self.error(pos, mensaje);
            }
            _ => {
                self.nombres_rust.insert(limpio, nombre.to_string());
            }
        }
    }

    fn buscar_variable(&self, nombre: &str) -> Option<Tipo> {
        self.ambitos.iter().rev().find_map(|amb| amb.get(nombre).copied())
    }

    fn declarar(&mut self, nombre: &str, tipo: Tipo, pos: Pos) {
        self.validar_nombre(nombre, pos);
        if self.funciones.contains_key(nombre) {
            self.error(pos, format!("'{nombre}' ya es el nombre de una función; usa otro nombre para la variable"));
        }
        let ambito = self.ambitos.last_mut().unwrap();
        if ambito.contains_key(nombre) {
            self.error(pos, format!("la variable '{nombre}' ya fue declarada en este bloque"));
        } else {
            ambito.insert(nombre.to_string(), tipo);
        }
    }

    fn bloque(&mut self, sentencias: &mut [Sentencia]) {
        self.ambitos.push(HashMap::new());
        self.bloque_sin_ambito(sentencias);
        self.ambitos.pop();
    }

    fn bloque_sin_ambito(&mut self, sentencias: &mut [Sentencia]) {
        for s in sentencias {
            self.sentencia(s);
        }
    }

    /// ¿Se puede guardar un valor de tipo `origen` donde se espera `destino`?
    /// Un jakhu (entero) se convierte automáticamente en chikata (decimal).
    fn compatible(destino: Tipo, origen: Tipo) -> bool {
        destino == origen || (destino == Tipo::Chikata && origen == Tipo::Jakhu)
    }

    fn sentencia(&mut self, s: &mut Sentencia) {
        let pos = s.pos;
        match &mut s.kind {
            SentKind::Declaracion { tipo, nombre, valor } => {
                let t = self.expr(valor);
                if t != Tipo::Nada && !Self::compatible(*tipo, t) {
                    self.error(
                        valor.pos,
                        format!("la variable '{nombre}' es de tipo {tipo}, pero se le quiere dar un valor de tipo {t}"),
                    );
                }
                let (tipo, nombre) = (*tipo, nombre.clone());
                self.declarar(&nombre, tipo, pos);
            }
            SentKind::Asignacion { nombre, op, valor } => {
                let t_valor = self.expr(valor);
                let Some(t_var) = self.buscar_variable(nombre) else {
                    let mensaje = self.mensaje_no_declarada(nombre);
                    self.error(pos, mensaje);
                    return;
                };
                if t_valor == Tipo::Nada {
                    return;
                }
                let t_final = match op {
                    Some(op) => match Self::tipo_binario(*op, t_var, t_valor) {
                        Ok(t) => t,
                        Err(m) => {
                            self.error(pos, m);
                            return;
                        }
                    },
                    None => t_valor,
                };
                if !Self::compatible(t_var, t_final) {
                    self.error(
                        valor.pos,
                        format!("la variable '{nombre}' es de tipo {t_var}, no se le puede asignar un valor de tipo {t_final}"),
                    );
                }
            }
            SentKind::Funcion(f) => {
                let anterior = std::mem::replace(&mut self.ambitos, vec![HashMap::new()]);
                self.funcion_actual = Some((f.nombre.clone(), f.retorno));
                for p in &f.parametros {
                    self.declarar(&p.nombre, p.tipo, p.pos);
                }
                self.bloque(&mut f.cuerpo);
                if f.retorno != Tipo::Nada && !siempre_retorna(&f.cuerpo) {
                    self.error(
                        f.pos,
                        format!(
                            "la función '{}' debe devolver un valor {} con 'kuttaya' en todos los caminos posibles",
                            f.nombre, f.retorno
                        ),
                    );
                }
                self.funcion_actual = None;
                self.ambitos = anterior;
            }
            SentKind::Si { condicion, entonces, sino } => {
                self.condicion(condicion, "jisa");
                self.bloque(entonces);
                if let Some(sino) = sino {
                    self.bloque(sino);
                }
            }
            SentKind::Mientras { condicion, cuerpo } => {
                self.condicion(condicion, "muyu");
                self.bloque(cuerpo);
            }
            SentKind::Retornar(valor) => {
                let Some((nombre, esperado)) = self.funcion_actual.clone() else {
                    if let Some(v) = valor {
                        self.expr(v);
                    }
                    self.error(pos, "'kuttaya' solo se puede usar dentro de una función (lurawi)");
                    return;
                };
                match valor {
                    None if esperado != Tipo::Nada => {
                        self.error(pos, format!("la función '{nombre}' debe devolver un valor de tipo {esperado}"));
                    }
                    None => {}
                    Some(v) => {
                        let t = self.expr(v);
                        if esperado == Tipo::Nada {
                            self.error(
                                v.pos,
                                format!("la función '{nombre}' no declara tipo de retorno, así que 'kuttaya' no puede devolver un valor (agrega el tipo después de los paréntesis)"),
                            );
                        } else if t != Tipo::Nada && !Self::compatible(esperado, t) {
                            self.error(v.pos, format!("la función '{nombre}' debe devolver {esperado}, pero aquí devuelve {t}"));
                        }
                    }
                }
            }
            SentKind::Imprimir(args) => {
                for a in args {
                    let t = self.expr(a);
                    if t == Tipo::Nada && matches!(a.kind, ExprKind::Llamada(..)) {
                        self.error(a.pos, "esta función no devuelve ningún valor, no hay nada que imprimir");
                    }
                }
            }
            SentKind::Llamada(e) => {
                self.expr(e);
            }
        }
    }

    fn condicion(&mut self, c: &mut Expr, palabra: &str) {
        let t = self.expr(c);
        if t != Tipo::Chiqa && t != Tipo::Nada {
            self.error(
                c.pos,
                format!("la condición de '{palabra}' debe ser una comparación (por ejemplo x > 5), pero es de tipo {t}"),
            );
        }
    }

    fn mensaje_no_declarada(&self, nombre: &str) -> String {
        if self.funcion_actual.is_some() {
            format!(
                "la variable '{nombre}' no está declarada en esta función. Las funciones solo ven sus parámetros y sus propias variables; pásala como parámetro"
            )
        } else {
            format!("la variable '{nombre}' no está declarada (declárala con jakhu, chikata o aru)")
        }
    }

    /// Calcula el tipo de una expresión y lo guarda en `e.tipo`.
    /// Devuelve `Tipo::Nada` si hubo error (para no repetir errores en cascada).
    fn expr(&mut self, e: &mut Expr) -> Tipo {
        let pos = e.pos;
        let t = match &mut e.kind {
            ExprKind::Entero(_) => Tipo::Jakhu,
            ExprKind::Decimal(_) => Tipo::Chikata,
            ExprKind::Texto(_) => Tipo::Aru,
            ExprKind::Variable(nombre) => match self.buscar_variable(nombre) {
                Some(t) => t,
                None => {
                    let mensaje = if self.funciones.contains_key(nombre.as_str()) {
                        format!("'{nombre}' es una función; para usarla escribe {nombre}(...)")
                    } else {
                        self.mensaje_no_declarada(nombre)
                    };
                    self.error(pos, mensaje);
                    Tipo::Nada
                }
            },
            ExprKind::Unaria(op, interior) => {
                let t = self.expr(interior);
                match (op, t) {
                    (_, Tipo::Nada) => Tipo::Nada,
                    (OpUn::Negativo, t) if t.es_numero() => t,
                    (OpUn::No, Tipo::Chiqa) => Tipo::Chiqa,
                    (OpUn::Negativo, t) => {
                        self.error(pos, format!("no se puede usar '-' con un valor de tipo {t}"));
                        Tipo::Nada
                    }
                    (OpUn::No, t) => {
                        self.error(pos, format!("'!' (negación) solo funciona con comparaciones, no con {t}"));
                        Tipo::Nada
                    }
                }
            }
            ExprKind::Binaria(izq, op, der) => {
                let ti = self.expr(izq);
                let td = self.expr(der);
                if ti == Tipo::Nada || td == Tipo::Nada {
                    Tipo::Nada
                } else {
                    match Self::tipo_binario(*op, ti, td) {
                        Ok(t) => t,
                        Err(m) => {
                            self.error(pos, m);
                            Tipo::Nada
                        }
                    }
                }
            }
            ExprKind::Llamada(nombre, args) => {
                let tipos: Vec<Tipo> = args.iter_mut().map(|a| self.expr(a)).collect();
                match self.funciones.get(nombre.as_str()).cloned() {
                    None => {
                        let mensaje = if self.buscar_variable(nombre).is_some() {
                            format!("'{nombre}' es una variable, no una función")
                        } else {
                            format!("la función '{nombre}' no existe (declárala con lurawi {nombre}(...) {{ }})")
                        };
                        self.error(pos, mensaje);
                        Tipo::Nada
                    }
                    Some(firma) => {
                        if firma.parametros.len() != tipos.len() {
                            self.error(
                                pos,
                                format!(
                                    "la función '{nombre}' recibe {} parámetro(s), pero se le pasaron {}",
                                    firma.parametros.len(),
                                    tipos.len()
                                ),
                            );
                        } else {
                            for (i, (esperado, dado)) in firma.parametros.iter().zip(&tipos).enumerate() {
                                if *dado != Tipo::Nada && !Self::compatible(*esperado, *dado) {
                                    let p = args[i].pos;
                                    self.error(
                                        p,
                                        format!("el parámetro {} de '{nombre}' debe ser {esperado}, pero se pasó {dado}", i + 1),
                                    );
                                }
                            }
                        }
                        firma.retorno
                    }
                }
            }
        };
        e.tipo = t;
        t
    }

    fn tipo_binario(op: OpBin, a: Tipo, b: Tipo) -> Result<Tipo, String> {
        use Tipo::*;
        let error = || {
            Err(format!("no se puede usar '{}' entre {a} y {b}", op.simbolo()))
        };
        if op == OpBin::Suma && (a == Aru || b == Aru) {
            // Unir textos: "hola " + nombre, "edad: " + 5
            return if a == Chiqa || b == Chiqa { error() } else { Ok(Aru) };
        }
        if op.es_aritmetica() {
            return match (a, b) {
                (Jakhu, Jakhu) => Ok(Jakhu),
                (x, y) if x.es_numero() && y.es_numero() => Ok(Chikata),
                _ => error(),
            };
        }
        if op.es_comparacion() {
            return match (a, b) {
                (x, y) if x.es_numero() && y.es_numero() => Ok(Chiqa),
                (Aru, Aru) => Ok(Chiqa),
                (Chiqa, Chiqa) if matches!(op, OpBin::Igual | OpBin::Distinto) => Ok(Chiqa),
                _ => error(),
            };
        }
        // && y ||
        match (a, b) {
            (Chiqa, Chiqa) => Ok(Chiqa),
            _ => Err(format!("'{}' solo une comparaciones (por ejemplo x > 1 && x < 5), no {a} y {b}", op.simbolo())),
        }
    }
}

/// ¿El bloque termina siempre con `kuttaya`? (igual que exige Rust)
pub fn siempre_retorna(sentencias: &[Sentencia]) -> bool {
    sentencias.iter().any(|s| match &s.kind {
        SentKind::Retornar(_) => true,
        SentKind::Si { entonces, sino: Some(sino), .. } => siempre_retorna(entonces) && siempre_retorna(sino),
        _ => false,
    })
}
