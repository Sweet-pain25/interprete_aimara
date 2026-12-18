//! Analizador sintáctico descendente recursivo.
//!
//! Gramática (`?` = opcional, `*` = repetir):
//!
//! ```text
//! programa     := sentencia*
//! sentencia    := declaracion | asignacion | funcion | si | mientras
//!               | retornar | imprimir | llamada            (';' opcional al final)
//! declaracion  := tipo NOMBRE '=' expr
//! asignacion   := NOMBRE ('=' | '+=' | '-=' | '*=' | '/=') expr
//! funcion      := 'lurawi' NOMBRE '(' (tipo NOMBRE (',' tipo NOMBRE)*)? ')' tipo? bloque
//! si           := 'jisa' expr bloque ('janiwa' (si | bloque))?
//! mientras     := 'muyu' expr bloque
//! retornar     := 'kuttaya' expr?
//! imprimir     := 'qillqa' '(' (expr (',' expr)*)? ')'
//! llamada      := NOMBRE '(' (expr (',' expr)*)? ')'
//! bloque       := '{' sentencia* '}'
//! tipo         := 'jakhu' | 'chikata' | 'aru'
//!
//! expr         := o
//! o            := y ('||' y)*
//! y            := comparacion ('&&' comparacion)*
//! comparacion  := suma (('=='|'!='|'<'|'>'|'<='|'>=') suma)*
//! suma         := producto (('+'|'-') producto)*
//! producto     := unario (('*'|'/'|'%') unario)*
//! unario       := ('-' | '!') unario | primario
//! primario     := ENTERO | DECIMAL | TEXTO | NOMBRE | llamada | '(' expr ')'
//! ```

use crate::ast::*;
use crate::error::{ErrorCompilacion, Etapa, Pos};
use crate::lexer::{Tok, Token};
use std::mem::discriminant;

pub struct Parser {
    tokens: Vec<Token>,
    i: usize,
}

type Res<T> = Result<T, ErrorCompilacion>;

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, i: 0 }
    }

    fn actual(&self) -> &Token {
        &self.tokens[self.i.min(self.tokens.len() - 1)]
    }

    fn mirar(&self, desplazamiento: usize) -> &Tok {
        &self.tokens[(self.i + desplazamiento).min(self.tokens.len() - 1)].tipo
    }

    fn avanzar(&mut self) -> Token {
        let t = self.actual().clone();
        if self.i < self.tokens.len() - 1 {
            self.i += 1;
        }
        t
    }

    fn es(&self, tok: &Tok) -> bool {
        discriminant(&self.actual().tipo) == discriminant(tok)
    }

    fn coincidir(&mut self, tok: &Tok) -> bool {
        if self.es(tok) {
            self.avanzar();
            true
        } else {
            false
        }
    }

    fn error(&self, mensaje: impl Into<String>) -> ErrorCompilacion {
        ErrorCompilacion::new(Etapa::Sintactico, self.actual().pos, mensaje)
    }

    fn esperar(&mut self, tok: Tok, simbolo: &str, contexto: &str) -> Res<Token> {
        if self.es(&tok) {
            Ok(self.avanzar())
        } else {
            Err(self.error(format!(
                "se esperaba '{simbolo}' {contexto}, pero se encontró {}",
                self.actual().tipo.describir()
            )))
        }
    }

    fn esperar_nombre(&mut self, que: &str) -> Res<(String, Pos)> {
        let token = self.actual().clone();
        match token.tipo {
            Tok::Ident(nombre) => {
                self.avanzar();
                Ok((nombre, token.pos))
            }
            otro => {
                let extra = if matches!(
                    otro,
                    Tok::Jakhu | Tok::Chikata | Tok::Aru | Tok::Lurawi | Tok::Kuttaya | Tok::Qillqa | Tok::Jisa | Tok::Janiwa | Tok::Muyu
                ) {
                    " (es una palabra reservada, no se puede usar como nombre)"
                } else {
                    ""
                };
                Err(self.error(format!("se esperaba {que}, pero se encontró {}{extra}", otro.describir())))
            }
        }
    }

    fn tipo_actual(&self) -> Option<Tipo> {
        match self.actual().tipo {
            Tok::Jakhu => Some(Tipo::Jakhu),
            Tok::Chikata => Some(Tipo::Chikata),
            Tok::Aru => Some(Tipo::Aru),
            _ => None,
        }
    }

    // ---------------------------------------------------------------
    // Sentencias
    // ---------------------------------------------------------------

    pub fn parsear_programa(&mut self) -> Res<Programa> {
        let mut sentencias = Vec::new();
        while !self.es(&Tok::Fin) {
            sentencias.push(self.parsear_sentencia(true)?);
        }
        Ok(Programa { sentencias })
    }

    fn parsear_bloque(&mut self, contexto: &str) -> Res<Vec<Sentencia>> {
        let apertura = self.esperar(Tok::LLlave, "{", contexto)?;
        let mut sentencias = Vec::new();
        while !self.es(&Tok::RLlave) {
            if self.es(&Tok::Fin) {
                return Err(ErrorCompilacion::new(
                    Etapa::Sintactico,
                    apertura.pos,
                    "esta llave '{' nunca se cierra: falta '}'",
                ));
            }
            sentencias.push(self.parsear_sentencia(false)?);
        }
        self.avanzar(); // '}'
        Ok(sentencias)
    }

    fn parsear_sentencia(&mut self, nivel_superior: bool) -> Res<Sentencia> {
        let pos = self.actual().pos;
        let kind = match self.actual().tipo.clone() {
            Tok::Jakhu | Tok::Chikata | Tok::Aru => self.parsear_declaracion()?,
            Tok::Lurawi => {
                if !nivel_superior {
                    return Err(self.error(
                        "las funciones (lurawi) solo se pueden declarar fuera de otros bloques, no dentro de { }",
                    ));
                }
                SentKind::Funcion(self.parsear_funcion()?)
            }
            Tok::Jisa => self.parsear_si()?,
            Tok::Muyu => {
                self.avanzar();
                let condicion = self.parsear_expr()?;
                let cuerpo = self.parsear_bloque("para abrir el bloque de 'muyu'")?;
                SentKind::Mientras { condicion, cuerpo }
            }
            Tok::Kuttaya => {
                self.avanzar();
                let termina = matches!(self.actual().tipo, Tok::RLlave | Tok::PuntoComa | Tok::Fin);
                let valor = if termina { None } else { Some(self.parsear_expr()?) };
                SentKind::Retornar(valor)
            }
            Tok::Qillqa => {
                self.avanzar();
                self.esperar(Tok::LParen, "(", "después de 'qillqa'")?;
                let args = self.parsear_argumentos("qillqa")?;
                SentKind::Imprimir(args)
            }
            Tok::Ident(nombre) => match self.mirar(1) {
                Tok::LParen => SentKind::Llamada(self.parsear_expr()?),
                Tok::Igual | Tok::MasIgual | Tok::MenosIgual | Tok::PorIgual | Tok::EntreIgual => {
                    self.avanzar();
                    let op = match self.avanzar().tipo {
                        Tok::MasIgual => Some(OpBin::Suma),
                        Tok::MenosIgual => Some(OpBin::Resta),
                        Tok::PorIgual => Some(OpBin::Mult),
                        Tok::EntreIgual => Some(OpBin::Div),
                        _ => None,
                    };
                    let valor = self.parsear_expr()?;
                    SentKind::Asignacion { nombre, op, valor }
                }
                _ => {
                    self.avanzar();
                    return Err(self.error(format!(
                        "después de '{nombre}' se esperaba '=' (asignación) o '(' (llamada a función), pero se encontró {}",
                        self.actual().tipo.describir()
                    )));
                }
            },
            Tok::Janiwa => return Err(self.error("'janiwa' (sino) debe ir justo después del bloque de un 'jisa'")),
            Tok::RLlave => return Err(self.error("hay una llave '}' de más: no cierra ningún bloque")),
            otro => {
                return Err(self.error(format!(
                    "no se puede empezar una instrucción con {}",
                    otro.describir()
                )));
            }
        };
        self.coincidir(&Tok::PuntoComa);
        Ok(Sentencia { kind, pos })
    }

    fn parsear_declaracion(&mut self) -> Res<SentKind> {
        let tipo = self.tipo_actual().unwrap();
        self.avanzar();
        let (nombre, _) = self.esperar_nombre("el nombre de la variable")?;
        if !self.es(&Tok::Igual) {
            return Err(self.error(format!(
                "en la declaración de '{nombre}' se esperaba '=' seguido del valor inicial, pero se encontró {}",
                self.actual().tipo.describir()
            )));
        }
        self.avanzar();
        let valor = self.parsear_expr()?;
        Ok(SentKind::Declaracion { tipo, nombre, valor })
    }

    fn parsear_funcion(&mut self) -> Res<Funcion> {
        let pos = self.avanzar().pos; // 'lurawi'
        let (nombre, _) = self.esperar_nombre("el nombre de la función")?;
        self.esperar(Tok::LParen, "(", &format!("después del nombre de la función '{nombre}'"))?;
        let mut parametros = Vec::new();
        if !self.es(&Tok::RParen) {
            loop {
                let Some(tipo) = self.tipo_actual() else {
                    return Err(self.error(format!(
                        "cada parámetro necesita su tipo (jakhu, chikata o aru) antes del nombre, pero se encontró {}",
                        self.actual().tipo.describir()
                    )));
                };
                self.avanzar();
                let (nombre_param, pos_param) = self.esperar_nombre("el nombre del parámetro")?;
                parametros.push(Parametro { tipo, nombre: nombre_param, pos: pos_param });
                if !self.coincidir(&Tok::Coma) {
                    break;
                }
            }
        }
        self.esperar(Tok::RParen, ")", &format!("para cerrar los parámetros de '{nombre}'"))?;
        let retorno = match self.tipo_actual() {
            Some(t) => {
                self.avanzar();
                t
            }
            None => Tipo::Nada,
        };
        let cuerpo = self.parsear_bloque(&format!("para abrir el cuerpo de la función '{nombre}'"))?;
        Ok(Funcion { nombre, parametros, retorno, cuerpo, pos })
    }

    fn parsear_si(&mut self) -> Res<SentKind> {
        self.avanzar(); // 'jisa'
        let condicion = self.parsear_expr()?;
        let entonces = self.parsear_bloque("para abrir el bloque de 'jisa'")?;
        let sino = if self.coincidir(&Tok::Janiwa) {
            if self.es(&Tok::Jisa) {
                let pos = self.actual().pos;
                let kind = self.parsear_si()?;
                Some(vec![Sentencia { kind, pos }])
            } else {
                Some(self.parsear_bloque("después de 'janiwa'")?)
            }
        } else {
            None
        };
        Ok(SentKind::Si { condicion, entonces, sino })
    }

    /// Lee `expr, expr, ... )` (el '(' ya fue consumido).
    fn parsear_argumentos(&mut self, de: &str) -> Res<Vec<Expr>> {
        let mut args = Vec::new();
        if !self.es(&Tok::RParen) {
            loop {
                args.push(self.parsear_expr()?);
                if !self.coincidir(&Tok::Coma) {
                    break;
                }
            }
        }
        self.esperar(Tok::RParen, ")", &format!("para cerrar los argumentos de '{de}'"))?;
        Ok(args)
    }

    // ---------------------------------------------------------------
    // Expresiones (de menor a mayor precedencia)
    // ---------------------------------------------------------------

    pub fn parsear_expr(&mut self) -> Res<Expr> {
        self.parsear_binaria(1)
    }

    fn op_actual(&self) -> Option<OpBin> {
        Some(match self.actual().tipo {
            Tok::O => OpBin::O,
            Tok::Y => OpBin::Y,
            Tok::IgualIgual => OpBin::Igual,
            Tok::Distinto => OpBin::Distinto,
            Tok::Menor => OpBin::Menor,
            Tok::Mayor => OpBin::Mayor,
            Tok::MenorIgual => OpBin::MenorIgual,
            Tok::MayorIgual => OpBin::MayorIgual,
            Tok::Mas => OpBin::Suma,
            Tok::Menos => OpBin::Resta,
            Tok::Por => OpBin::Mult,
            Tok::Entre => OpBin::Div,
            Tok::Modulo => OpBin::Modulo,
            _ => return None,
        })
    }

    /// Precedencia por niveles: cada nivel es asociativo a la izquierda.
    fn parsear_binaria(&mut self, nivel: u8) -> Res<Expr> {
        if nivel > 5 {
            return self.parsear_unaria();
        }
        let mut izq = self.parsear_binaria(nivel + 1)?;
        while let Some(op) = self.op_actual().filter(|op| op.precedencia() == nivel) {
            let pos = self.avanzar().pos;
            let der = self.parsear_binaria(nivel + 1)?;
            izq = Expr::new(ExprKind::Binaria(Box::new(izq), op, Box::new(der)), pos);
        }
        Ok(izq)
    }

    fn parsear_unaria(&mut self) -> Res<Expr> {
        let pos = self.actual().pos;
        let op = match self.actual().tipo {
            Tok::Menos => OpUn::Negativo,
            Tok::No => OpUn::No,
            _ => return self.parsear_primaria(),
        };
        self.avanzar();
        let operando = self.parsear_unaria()?;
        // `-5` se guarda directamente como número negativo
        if op == OpUn::Negativo {
            match operando.kind {
                ExprKind::Entero(v) => return Ok(Expr::new(ExprKind::Entero(-v), pos)),
                ExprKind::Decimal(v) => return Ok(Expr::new(ExprKind::Decimal(-v), pos)),
                _ => {}
            }
        }
        Ok(Expr::new(ExprKind::Unaria(op, Box::new(operando)), pos))
    }

    fn parsear_primaria(&mut self) -> Res<Expr> {
        let token = self.actual().clone();
        let pos = token.pos;
        let kind = match token.tipo {
            Tok::Entero(v) => ExprKind::Entero(v),
            Tok::Decimal(v) => ExprKind::Decimal(v),
            Tok::Texto(t) => ExprKind::Texto(t),
            Tok::Ident(nombre) => {
                self.avanzar();
                if self.coincidir(&Tok::LParen) {
                    let args = self.parsear_argumentos(&nombre)?;
                    return Ok(Expr::new(ExprKind::Llamada(nombre, args), pos));
                }
                return Ok(Expr::new(ExprKind::Variable(nombre), pos));
            }
            Tok::LParen => {
                self.avanzar();
                let interior = self.parsear_expr()?;
                self.esperar(Tok::RParen, ")", "para cerrar el paréntesis")?;
                return Ok(interior);
            }
            otro => {
                return Err(self.error(format!(
                    "se esperaba un valor (número, texto, variable o llamada), pero se encontró {}",
                    otro.describir()
                )));
            }
        };
        self.avanzar();
        Ok(Expr::new(kind, pos))
    }
}

/// Atajo: tokeniza y parsea un texto completo.
pub fn parsear(codigo: &str) -> Res<Programa> {
    let tokens = crate::lexer::tokenizar(codigo)?;
    Parser::new(tokens).parsear_programa()
}
