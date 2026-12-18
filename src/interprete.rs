//! Intérprete: ejecuta el AST directamente para mostrar la salida al instante,
//! imitando exactamente lo que imprimiría el programa Rust traducido.

use crate::ast::*;
use crate::error::{ErrorCompilacion, Etapa, Pos};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Entero(i64),
    Decimal(f64),
    Texto(String),
    Logico(bool),
    Nada,
}

impl fmt::Display for Valor {
    /// Mismo formato que `println!("{}", ...)` en Rust.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Valor::Entero(v) => write!(f, "{v}"),
            Valor::Decimal(v) => write!(f, "{v}"),
            Valor::Texto(t) => write!(f, "{t}"),
            Valor::Logico(b) => write!(f, "{b}"),
            Valor::Nada => Ok(()),
        }
    }
}

impl Valor {
    fn como_decimal(&self) -> f64 {
        match self {
            Valor::Entero(v) => *v as f64,
            Valor::Decimal(v) => *v,
            _ => 0.0,
        }
    }

    /// Convierte al tipo declarado (jakhu → chikata cuando corresponde).
    fn ajustar(self, destino: Tipo) -> Valor {
        match (destino, self) {
            (Tipo::Chikata, Valor::Entero(v)) => Valor::Decimal(v as f64),
            (_, v) => v,
        }
    }
}

/// Límites para que un programa con un bucle infinito no congele la ventana.
#[derive(Debug, Clone, Copy)]
pub struct Limites {
    pub max_pasos: u64,
    pub max_profundidad: usize,
    pub max_lineas: usize,
}

impl Default for Limites {
    fn default() -> Self {
        Limites { max_pasos: 5_000_000, max_profundidad: 2_000, max_lineas: 10_000 }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ResultadoEjecucion {
    /// Líneas impresas con `qillqa`.
    pub salida: Vec<String>,
    /// Error de ejecución (división entre cero, desbordamiento, límite de pasos...).
    pub error: Option<ErrorCompilacion>,
    pub cancelado: bool,
}

enum Flujo {
    Normal,
    Retorno(Valor),
}

enum Detener {
    Error(ErrorCompilacion),
    Cancelado,
}

type Res<T> = Result<T, Detener>;

struct Interprete<'p> {
    funciones: HashMap<&'p str, &'p Funcion>,
    /// Pila de marcos (uno por llamada); cada marco es una pila de ámbitos.
    marcos: Vec<Vec<HashMap<&'p str, Valor>>>,
    salida: Vec<String>,
    pasos: u64,
    limites: Limites,
    cancelar: Option<Arc<AtomicBool>>,
}

/// Ejecuta un programa ya validado por el análisis semántico.
pub fn ejecutar(programa: &Programa, limites: Limites, cancelar: Option<Arc<AtomicBool>>) -> ResultadoEjecucion {
    let mut int = Interprete {
        funciones: HashMap::new(),
        marcos: vec![vec![HashMap::new()]],
        salida: Vec::new(),
        pasos: 0,
        limites,
        cancelar,
    };
    for s in &programa.sentencias {
        if let SentKind::Funcion(f) = &s.kind {
            int.funciones.insert(&f.nombre, f);
        }
    }
    let principales: Vec<&Sentencia> =
        programa.sentencias.iter().filter(|s| !matches!(s.kind, SentKind::Funcion(_))).collect();

    let mut resultado = ResultadoEjecucion::default();
    for s in principales {
        match int.sentencia(s) {
            Ok(_) => {}
            Err(Detener::Error(e)) => {
                resultado.error = Some(e);
                break;
            }
            Err(Detener::Cancelado) => {
                resultado.cancelado = true;
                break;
            }
        }
    }
    resultado.salida = int.salida;
    resultado
}

/// Ejecuta en un hilo con pila grande (para permitir recursión profunda).
pub fn ejecutar_en_hilo(programa: Programa, limites: Limites, cancelar: Option<Arc<AtomicBool>>) -> ResultadoEjecucion {
    std::thread::Builder::new()
        .name("interprete-aimara".into())
        .stack_size(256 * 1024 * 1024)
        .spawn(move || ejecutar(&programa, limites, cancelar))
        .expect("no se pudo crear el hilo del intérprete")
        .join()
        .unwrap_or_else(|_| ResultadoEjecucion {
            error: Some(ErrorCompilacion::new(Etapa::Ejecucion, Pos::default(), "el intérprete falló inesperadamente")),
            ..Default::default()
        })
}

impl<'p> Interprete<'p> {
    fn error<T>(&self, pos: Pos, mensaje: impl Into<String>) -> Res<T> {
        Err(Detener::Error(ErrorCompilacion::new(Etapa::Ejecucion, pos, mensaje)))
    }

    fn paso(&mut self, pos: Pos) -> Res<()> {
        self.pasos += 1;
        if self.pasos > self.limites.max_pasos {
            return self.error(
                pos,
                format!(
                    "el programa superó {} pasos. ¿Hay un bucle 'muyu' que nunca termina?",
                    self.limites.max_pasos
                ),
            );
        }
        if self.pasos % 4096 == 0 {
            if let Some(c) = &self.cancelar {
                if c.load(Ordering::Relaxed) {
                    return Err(Detener::Cancelado);
                }
            }
        }
        Ok(())
    }

    fn ambitos(&mut self) -> &mut Vec<HashMap<&'p str, Valor>> {
        self.marcos.last_mut().unwrap()
    }

    fn leer(&self, nombre: &str) -> Valor {
        self.marcos
            .last()
            .unwrap()
            .iter()
            .rev()
            .find_map(|a| a.get(nombre).cloned())
            .unwrap_or(Valor::Nada)
    }

    fn escribir(&mut self, nombre: &str, valor: Valor) {
        for ambito in self.ambitos().iter_mut().rev() {
            if let Some(v) = ambito.get_mut(nombre) {
                *v = valor;
                return;
            }
        }
    }

    fn tipo_de(valor: &Valor) -> Tipo {
        match valor {
            Valor::Decimal(_) => Tipo::Chikata,
            _ => Tipo::Nada,
        }
    }

    fn bloque(&mut self, sentencias: &'p [Sentencia]) -> Res<Flujo> {
        self.ambitos().push(HashMap::new());
        let mut flujo = Ok(Flujo::Normal);
        for s in sentencias {
            flujo = self.sentencia(s);
            if !matches!(flujo, Ok(Flujo::Normal)) {
                break;
            }
        }
        self.ambitos().pop();
        flujo
    }

    fn sentencia(&mut self, s: &'p Sentencia) -> Res<Flujo> {
        self.paso(s.pos)?;
        match &s.kind {
            SentKind::Declaracion { tipo, nombre, valor } => {
                let v = self.expr(valor)?.ajustar(*tipo);
                self.ambitos().last_mut().unwrap().insert(nombre, v);
            }
            SentKind::Asignacion { nombre, op, valor } => {
                let nuevo = self.expr(valor)?;
                let actual = self.leer(nombre);
                let resultado = match op {
                    None => nuevo,
                    Some(op) => self.operar(*op, actual.clone(), nuevo, s.pos)?,
                };
                let resultado = if matches!(actual, Valor::Decimal(_)) {
                    resultado.ajustar(Tipo::Chikata)
                } else {
                    resultado.ajustar(Self::tipo_de(&actual))
                };
                self.escribir(nombre, resultado);
            }
            SentKind::Funcion(_) => {}
            SentKind::Si { condicion, entonces, sino } => {
                if self.condicion(condicion)? {
                    return self.bloque(entonces);
                } else if let Some(sino) = sino {
                    return self.bloque(sino);
                }
            }
            SentKind::Mientras { condicion, cuerpo } => {
                while self.condicion(condicion)? {
                    self.paso(s.pos)?;
                    if let Flujo::Retorno(v) = self.bloque(cuerpo)? {
                        return Ok(Flujo::Retorno(v));
                    }
                }
            }
            SentKind::Retornar(valor) => {
                let v = match valor {
                    Some(e) => self.expr(e)?,
                    None => Valor::Nada,
                };
                return Ok(Flujo::Retorno(v));
            }
            SentKind::Imprimir(args) => {
                let mut partes = Vec::with_capacity(args.len());
                for a in args {
                    partes.push(self.expr(a)?.to_string());
                }
                if self.salida.len() >= self.limites.max_lineas {
                    return self.error(
                        s.pos,
                        format!("el programa imprimió más de {} líneas; se detuvo", self.limites.max_lineas),
                    );
                }
                // Un "\n" dentro del texto produce líneas separadas, igual que en la consola.
                for linea in partes.join(" ").split('\n') {
                    self.salida.push(linea.to_string());
                }
            }
            SentKind::Llamada(e) => {
                self.expr(e)?;
            }
        }
        Ok(Flujo::Normal)
    }

    fn condicion(&mut self, e: &'p Expr) -> Res<bool> {
        match self.expr(e)? {
            Valor::Logico(b) => Ok(b),
            _ => self.error(e.pos, "la condición no es verdadera ni falsa"),
        }
    }

    fn expr(&mut self, e: &'p Expr) -> Res<Valor> {
        Ok(match &e.kind {
            ExprKind::Entero(v) => Valor::Entero(*v),
            ExprKind::Decimal(v) => Valor::Decimal(*v),
            ExprKind::Texto(t) => Valor::Texto(t.clone()),
            ExprKind::Variable(n) => self.leer(n),
            ExprKind::Unaria(op, interior) => match (op, self.expr(interior)?) {
                (OpUn::Negativo, Valor::Entero(v)) => match v.checked_neg() {
                    Some(r) => Valor::Entero(r),
                    None => return self.error(e.pos, "desbordamiento: el número es demasiado grande"),
                },
                (OpUn::Negativo, Valor::Decimal(v)) => Valor::Decimal(-v),
                (OpUn::No, Valor::Logico(b)) => Valor::Logico(!b),
                _ => return self.error(e.pos, "operación no válida"),
            },
            ExprKind::Binaria(izq, op, der) => {
                // && y || no evalúan el lado derecho si no hace falta (igual que Rust)
                if matches!(op, OpBin::Y | OpBin::O) {
                    let a = self.condicion(izq)?;
                    if (*op == OpBin::Y && !a) || (*op == OpBin::O && a) {
                        return Ok(Valor::Logico(a));
                    }
                    return Ok(Valor::Logico(self.condicion(der)?));
                }
                let a = self.expr(izq)?;
                let b = self.expr(der)?;
                self.operar(*op, a, b, e.pos)?
            }
            ExprKind::Llamada(nombre, args) => {
                let Some(f) = self.funciones.get(nombre.as_str()).copied() else {
                    return self.error(e.pos, format!("la función '{nombre}' no existe"));
                };
                let mut ambito = HashMap::new();
                for (p, a) in f.parametros.iter().zip(args) {
                    let v = self.expr(a)?.ajustar(p.tipo);
                    ambito.insert(p.nombre.as_str(), v);
                }
                if self.marcos.len() >= self.limites.max_profundidad {
                    return self.error(
                        e.pos,
                        format!(
                            "demasiadas llamadas anidadas (más de {}). ¿La función '{nombre}' se llama a sí misma sin parar?",
                            self.limites.max_profundidad
                        ),
                    );
                }
                self.marcos.push(vec![ambito]);
                let flujo = self.bloque(&f.cuerpo);
                self.marcos.pop();
                match flujo? {
                    Flujo::Retorno(v) => v.ajustar(f.retorno),
                    Flujo::Normal => Valor::Nada,
                }
            }
        })
    }

    fn operar(&self, op: OpBin, a: Valor, b: Valor, pos: Pos) -> Res<Valor> {
        use Valor::*;
        Ok(match (a, b) {
            (Entero(x), Entero(y)) => match op {
                OpBin::Suma => self.entero(x.checked_add(y), pos)?,
                OpBin::Resta => self.entero(x.checked_sub(y), pos)?,
                OpBin::Mult => self.entero(x.checked_mul(y), pos)?,
                OpBin::Div | OpBin::Modulo if y == 0 => {
                    return self.error(pos, "división entre cero");
                }
                OpBin::Div => self.entero(x.checked_div(y), pos)?,
                OpBin::Modulo => self.entero(x.checked_rem(y), pos)?,
                _ => Logico(comparar(op, x.cmp(&y))),
            },
            (Texto(x), y) if op == OpBin::Suma => Texto(format!("{x}{y}")),
            (x, Texto(y)) if op == OpBin::Suma => Texto(format!("{x}{y}")),
            (Texto(x), Texto(y)) => Logico(comparar(op, x.cmp(&y))),
            (Logico(x), Logico(y)) => Logico(match op {
                OpBin::Igual => x == y,
                _ => x != y,
            }),
            (x, y) => {
                let (x, y) = (x.como_decimal(), y.como_decimal());
                match op {
                    OpBin::Suma => Decimal(x + y),
                    OpBin::Resta => Decimal(x - y),
                    OpBin::Mult => Decimal(x * y),
                    OpBin::Div => Decimal(x / y),
                    OpBin::Modulo => Decimal(x % y),
                    OpBin::Igual => Logico(x == y),
                    OpBin::Distinto => Logico(x != y),
                    OpBin::Menor => Logico(x < y),
                    OpBin::Mayor => Logico(x > y),
                    OpBin::MenorIgual => Logico(x <= y),
                    OpBin::MayorIgual => Logico(x >= y),
                    OpBin::Y | OpBin::O => return self.error(pos, "operación no válida"),
                }
            }
        })
    }

    fn entero(&self, r: Option<i64>, pos: Pos) -> Res<Valor> {
        match r {
            Some(v) => Ok(Valor::Entero(v)),
            None => self.error(pos, "desbordamiento: el resultado no cabe en un jakhu (entero de 64 bits)"),
        }
    }
}

fn comparar(op: OpBin, orden: std::cmp::Ordering) -> bool {
    use std::cmp::Ordering::*;
    match op {
        OpBin::Igual => orden == Equal,
        OpBin::Distinto => orden != Equal,
        OpBin::Menor => orden == Less,
        OpBin::Mayor => orden == Greater,
        OpBin::MenorIgual => orden != Greater,
        OpBin::MayorIgual => orden != Less,
        _ => false,
    }
}
