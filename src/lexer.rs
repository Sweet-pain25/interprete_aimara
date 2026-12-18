//! Analizador léxico: convierte el texto en una lista de tokens.

use crate::error::{ErrorCompilacion, Etapa, Pos};

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    // Palabras reservadas (aimara)
    Jakhu,   // entero
    Chikata, // decimal
    Aru,     // texto
    Lurawi,  // función
    Kuttaya, // retornar
    Qillqa,  // imprimir
    Jisa,    // si (if)
    Janiwa,  // sino (else)
    Muyu,    // mientras (while)

    // Valores
    Ident(String),
    Entero(i64),
    Decimal(f64),
    Texto(String),

    // Asignación
    Igual,
    MasIgual,
    MenosIgual,
    PorIgual,
    EntreIgual,

    // Aritmética
    Mas,
    Menos,
    Por,
    Entre,
    Modulo,

    // Comparación
    IgualIgual,
    Distinto,
    Menor,
    Mayor,
    MenorIgual,
    MayorIgual,

    // Lógicos
    Y,
    O,
    No,

    // Puntuación
    PuntoComa,
    Coma,
    LLlave,
    RLlave,
    LParen,
    RParen,

    Fin,
}

impl Tok {
    /// Nombre legible del token para los mensajes de error.
    pub fn describir(&self) -> String {
        match self {
            Tok::Ident(n) => format!("el nombre '{n}'"),
            Tok::Entero(v) => format!("el número {v}"),
            Tok::Decimal(v) => format!("el número {v}"),
            Tok::Texto(t) => format!("el texto \"{t}\""),
            Tok::Fin => "el fin del archivo".to_string(),
            otro => match palabra_de(otro) {
                Some(p) => format!("la palabra '{p}'"),
                None => format!("'{}'", simbolo_de(otro)),
            },
        }
    }
}

/// Palabras reservadas: (palabra aimara, significado en español, equivalente en Rust).
pub const PALABRAS_CLAVE: &[(&str, &str, &str)] = &[
    ("jakhu", "número entero", "i64"),
    ("chikata", "número decimal", "f64"),
    ("aru", "texto", "String"),
    ("lurawi", "función", "fn"),
    ("kuttaya", "retornar / devolver", "return"),
    ("qillqa", "imprimir / escribir", "println!"),
    ("jisa", "si (condición)", "if"),
    ("janiwa", "sino", "else"),
    ("muyu", "mientras (bucle)", "while"),
];

fn token_de_palabra(palabra: &str) -> Option<Tok> {
    Some(match palabra {
        "jakhu" => Tok::Jakhu,
        "chikata" => Tok::Chikata,
        "aru" => Tok::Aru,
        "lurawi" => Tok::Lurawi,
        "kuttaya" => Tok::Kuttaya,
        "qillqa" => Tok::Qillqa,
        "jisa" => Tok::Jisa,
        "janiwa" => Tok::Janiwa,
        "muyu" => Tok::Muyu,
        _ => return None,
    })
}

fn palabra_de(tok: &Tok) -> Option<&'static str> {
    Some(match tok {
        Tok::Jakhu => "jakhu",
        Tok::Chikata => "chikata",
        Tok::Aru => "aru",
        Tok::Lurawi => "lurawi",
        Tok::Kuttaya => "kuttaya",
        Tok::Qillqa => "qillqa",
        Tok::Jisa => "jisa",
        Tok::Janiwa => "janiwa",
        Tok::Muyu => "muyu",
        _ => return None,
    })
}

fn simbolo_de(tok: &Tok) -> &'static str {
    match tok {
        Tok::Igual => "=",
        Tok::MasIgual => "+=",
        Tok::MenosIgual => "-=",
        Tok::PorIgual => "*=",
        Tok::EntreIgual => "/=",
        Tok::Mas => "+",
        Tok::Menos => "-",
        Tok::Por => "*",
        Tok::Entre => "/",
        Tok::Modulo => "%",
        Tok::IgualIgual => "==",
        Tok::Distinto => "!=",
        Tok::Menor => "<",
        Tok::Mayor => ">",
        Tok::MenorIgual => "<=",
        Tok::MayorIgual => ">=",
        Tok::Y => "&&",
        Tok::O => "||",
        Tok::No => "!",
        Tok::PuntoComa => ";",
        Tok::Coma => ",",
        Tok::LLlave => "{",
        Tok::RLlave => "}",
        Tok::LParen => "(",
        Tok::RParen => ")",
        _ => "?",
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tipo: Tok,
    pub pos: Pos,
}

pub struct Lexer {
    texto: Vec<char>,
    i: usize,
    linea: usize,
    columna: usize,
}

impl Lexer {
    pub fn new(entrada: &str) -> Self {
        Lexer { texto: entrada.chars().collect(), i: 0, linea: 1, columna: 1 }
    }

    /// Convierte todo el texto en tokens. El último token siempre es `Tok::Fin`.
    pub fn tokenizar(mut self) -> Result<Vec<Token>, ErrorCompilacion> {
        let mut tokens = Vec::new();
        loop {
            let token = self.siguiente()?;
            let fin = token.tipo == Tok::Fin;
            tokens.push(token);
            if fin {
                return Ok(tokens);
            }
        }
    }

    fn actual(&self) -> Option<char> {
        self.texto.get(self.i).copied()
    }

    fn mirar(&self, desplazamiento: usize) -> Option<char> {
        self.texto.get(self.i + desplazamiento).copied()
    }

    fn avanzar(&mut self) -> Option<char> {
        let c = self.actual()?;
        self.i += 1;
        if c == '\n' {
            self.linea += 1;
            self.columna = 1;
        } else {
            self.columna += 1;
        }
        Some(c)
    }

    fn pos(&self) -> Pos {
        Pos::new(self.linea, self.columna)
    }

    fn error(&self, pos: Pos, mensaje: impl Into<String>) -> ErrorCompilacion {
        ErrorCompilacion::new(Etapa::Lexico, pos, mensaje)
    }

    /// Salta espacios en blanco y comentarios (`# ...` hasta el final de la línea).
    fn saltar_espacios_y_comentarios(&mut self) {
        while let Some(c) = self.actual() {
            if c.is_whitespace() {
                self.avanzar();
            } else if c == '#' {
                while let Some(c) = self.actual() {
                    if c == '\n' {
                        break;
                    }
                    self.avanzar();
                }
            } else {
                break;
            }
        }
    }

    fn siguiente(&mut self) -> Result<Token, ErrorCompilacion> {
        self.saltar_espacios_y_comentarios();
        let pos = self.pos();
        let Some(c) = self.actual() else {
            return Ok(Token { tipo: Tok::Fin, pos });
        };

        let tipo = if c.is_alphabetic() || c == '_' {
            self.leer_palabra()
        } else if c.is_ascii_digit() {
            self.leer_numero(pos)?
        } else if c == '"' || c == '\'' {
            self.leer_texto(pos)?
        } else {
            self.leer_simbolo(pos)?
        };
        Ok(Token { tipo, pos })
    }

    /// Palabras: letras, dígitos, `_` y apóstrofo (para palabras aimaras como `k'ari`).
    fn leer_palabra(&mut self) -> Tok {
        let mut palabra = String::new();
        while let Some(c) = self.actual() {
            if c.is_alphanumeric() || c == '_' || c == '\'' {
                palabra.push(c);
                self.avanzar();
            } else {
                break;
            }
        }
        token_de_palabra(&palabra).unwrap_or(Tok::Ident(palabra))
    }

    fn leer_numero(&mut self, pos: Pos) -> Result<Tok, ErrorCompilacion> {
        let mut numero = String::new();
        while let Some(c) = self.actual().filter(|c| c.is_ascii_digit()) {
            numero.push(c);
            self.avanzar();
        }
        let es_decimal = self.actual() == Some('.') && self.mirar(1).is_some_and(|c| c.is_ascii_digit());
        if es_decimal {
            numero.push('.');
            self.avanzar();
            while let Some(c) = self.actual().filter(|c| c.is_ascii_digit()) {
                numero.push(c);
                self.avanzar();
            }
        }
        if let Some(c) = self.actual().filter(|c| c.is_alphabetic() || *c == '_' || *c == '.') {
            return Err(self.error(
                pos,
                format!("número mal escrito: '{numero}{c}'. Los nombres no pueden empezar con un dígito"),
            ));
        }
        if es_decimal {
            numero
                .parse::<f64>()
                .map(Tok::Decimal)
                .map_err(|_| self.error(pos, format!("número decimal inválido: {numero}")))
        } else {
            numero.parse::<i64>().map(Tok::Entero).map_err(|_| {
                self.error(pos, format!("el número {numero} es demasiado grande para un jakhu (máximo {})", i64::MAX))
            })
        }
    }

    /// Textos entre comillas dobles o simples, con escapes \n \t \\ \" \'.
    fn leer_texto(&mut self, pos: Pos) -> Result<Tok, ErrorCompilacion> {
        let comilla = self.avanzar().unwrap();
        let mut texto = String::new();
        loop {
            match self.actual() {
                None | Some('\n') => {
                    return Err(self.error(pos, format!("texto sin cerrar: falta la comilla de cierre {comilla}")));
                }
                Some(c) if c == comilla => {
                    self.avanzar();
                    return Ok(Tok::Texto(texto));
                }
                Some('\\') => {
                    let pos_escape = self.pos();
                    self.avanzar();
                    let escapado = match self.avanzar() {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('\\') => '\\',
                        Some('"') => '"',
                        Some('\'') => '\'',
                        Some(otro) => {
                            return Err(self.error(
                                pos_escape,
                                format!("secuencia de escape desconocida: \\{otro} (usa \\n, \\t, \\\\, \\\" o \\')"),
                            ));
                        }
                        None => return Err(self.error(pos, "texto sin cerrar")),
                    };
                    texto.push(escapado);
                }
                Some(c) => {
                    texto.push(c);
                    self.avanzar();
                }
            }
        }
    }

    fn leer_simbolo(&mut self, pos: Pos) -> Result<Tok, ErrorCompilacion> {
        let c = self.avanzar().unwrap();
        let siguiente_es = |lexer: &mut Lexer, esperado: char| {
            if lexer.actual() == Some(esperado) {
                lexer.avanzar();
                true
            } else {
                false
            }
        };
        let tok = match c {
            '+' if siguiente_es(self, '=') => Tok::MasIgual,
            '+' => Tok::Mas,
            '-' if siguiente_es(self, '=') => Tok::MenosIgual,
            '-' => Tok::Menos,
            '*' if siguiente_es(self, '=') => Tok::PorIgual,
            '*' => Tok::Por,
            '/' if siguiente_es(self, '=') => Tok::EntreIgual,
            '/' => Tok::Entre,
            '%' => Tok::Modulo,
            '=' if siguiente_es(self, '=') => Tok::IgualIgual,
            '=' => Tok::Igual,
            '!' if siguiente_es(self, '=') => Tok::Distinto,
            '!' => Tok::No,
            '<' if siguiente_es(self, '=') => Tok::MenorIgual,
            '<' => Tok::Menor,
            '>' if siguiente_es(self, '=') => Tok::MayorIgual,
            '>' => Tok::Mayor,
            '&' if siguiente_es(self, '&') => Tok::Y,
            '|' if siguiente_es(self, '|') => Tok::O,
            '&' => return Err(self.error(pos, "se esperaba '&&' (dos símbolos &)")),
            '|' => return Err(self.error(pos, "se esperaba '||' (dos símbolos |)")),
            ';' => Tok::PuntoComa,
            ',' => Tok::Coma,
            '{' => Tok::LLlave,
            '}' => Tok::RLlave,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            otro => return Err(self.error(pos, format!("carácter no reconocido: '{otro}'"))),
        };
        Ok(tok)
    }
}

/// Atajo: tokeniza un texto completo.
pub fn tokenizar(codigo: &str) -> Result<Vec<Token>, ErrorCompilacion> {
    Lexer::new(codigo).tokenizar()
}
