//! Colores de sintaxis para el editor aimara y el panel de Rust.

use eframe::egui::{self, Color32, FontId, TextFormat, text::LayoutJob};

#[derive(Clone, Copy, PartialEq)]
pub enum Lenguaje {
    Aimara,
    Rust,
}

#[derive(Clone, Copy)]
enum Clase {
    Normal,
    Tipo,
    Control,
    Funcion,
    Texto,
    Numero,
    Comentario,
    Macro,
    Simbolo,
}

struct Paleta {
    normal: Color32,
    tipo: Color32,
    control: Color32,
    funcion: Color32,
    texto: Color32,
    numero: Color32,
    comentario: Color32,
    macro_: Color32,
    simbolo: Color32,
}

fn paleta(oscuro: bool) -> Paleta {
    if oscuro {
        Paleta {
            normal: Color32::from_rgb(0xD4, 0xD4, 0xD4),
            tipo: Color32::from_rgb(0x4E, 0xC9, 0xB0),
            control: Color32::from_rgb(0xC5, 0x86, 0xC0),
            funcion: Color32::from_rgb(0xDC, 0xDC, 0xAA),
            texto: Color32::from_rgb(0xCE, 0x91, 0x78),
            numero: Color32::from_rgb(0xB5, 0xCE, 0xA8),
            comentario: Color32::from_rgb(0x6A, 0x99, 0x55),
            macro_: Color32::from_rgb(0x56, 0x9C, 0xD6),
            simbolo: Color32::from_rgb(0xBB, 0xBB, 0xBB),
        }
    } else {
        Paleta {
            normal: Color32::from_rgb(0x1E, 0x1E, 0x1E),
            tipo: Color32::from_rgb(0x26, 0x7F, 0x99),
            control: Color32::from_rgb(0xAF, 0x00, 0xDB),
            funcion: Color32::from_rgb(0x79, 0x5E, 0x26),
            texto: Color32::from_rgb(0xA3, 0x15, 0x15),
            numero: Color32::from_rgb(0x09, 0x86, 0x58),
            comentario: Color32::from_rgb(0x00, 0x80, 0x00),
            macro_: Color32::from_rgb(0x00, 0x00, 0xFF),
            simbolo: Color32::from_rgb(0x50, 0x50, 0x50),
        }
    }
}

fn clase_palabra(lenguaje: Lenguaje, palabra: &str) -> Option<Clase> {
    match lenguaje {
        Lenguaje::Aimara => match palabra {
            "jakhu" | "chikata" | "aru" => Some(Clase::Tipo),
            "jisa" | "janiwa" | "muyu" | "kuttaya" | "lurawi" => Some(Clase::Control),
            "qillqa" => Some(Clase::Macro),
            _ => None,
        },
        Lenguaje::Rust => match palabra {
            "i64" | "f64" | "String" | "bool" => Some(Clase::Tipo),
            "fn" | "let" | "mut" | "if" | "else" | "while" | "return" | "as" => Some(Clase::Control),
            _ => None,
        },
    }
}

/// Divide el texto en trozos con su clase (para colorear).
fn trozos(texto: &str, lenguaje: Lenguaje) -> Vec<(usize, usize, Clase)> {
    let bytes: Vec<(usize, char)> = texto.char_indices().collect();
    let fin_de = |i: usize| bytes.get(i).map(|(b, _)| *b).unwrap_or(texto.len());
    let mut resultado = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let (inicio, c) = bytes[i];
        let mut j = i + 1;
        let clase = if (lenguaje == Lenguaje::Aimara && c == '#')
            || (lenguaje == Lenguaje::Rust && c == '/' && bytes.get(i + 1).map(|x| x.1) == Some('/'))
        {
            while j < bytes.len() && bytes[j].1 != '\n' {
                j += 1;
            }
            Clase::Comentario
        } else if lenguaje == Lenguaje::Rust && c == '#' {
            while j < bytes.len() && bytes[j].1 != '\n' {
                j += 1;
            }
            Clase::Comentario
        } else if c == '"' || (lenguaje == Lenguaje::Aimara && c == '\'') {
            while j < bytes.len() && bytes[j].1 != c && bytes[j].1 != '\n' {
                if bytes[j].1 == '\\' {
                    j += 1;
                }
                j += 1;
            }
            j = (j + 1).min(bytes.len());
            Clase::Texto
        } else if c.is_ascii_digit() {
            while j < bytes.len() && (bytes[j].1.is_ascii_digit() || bytes[j].1 == '.') {
                j += 1;
            }
            Clase::Numero
        } else if c.is_alphabetic() || c == '_' {
            while j < bytes.len()
                && (bytes[j].1.is_alphanumeric() || bytes[j].1 == '_' || (lenguaje == Lenguaje::Aimara && bytes[j].1 == '\''))
            {
                j += 1;
            }
            let palabra = &texto[inicio..fin_de(j)];
            let siguiente = texto[fin_de(j)..].chars().next();
            match clase_palabra(lenguaje, palabra) {
                Some(cl) => cl,
                None if lenguaje == Lenguaje::Rust && siguiente == Some('!') => {
                    j += 1; // incluir el '!' de println!/format!
                    Clase::Macro
                }
                None if siguiente == Some('(') => Clase::Funcion,
                None => Clase::Normal,
            }
        } else if c.is_whitespace() {
            while j < bytes.len() && bytes[j].1.is_whitespace() {
                j += 1;
            }
            Clase::Normal
        } else {
            Clase::Simbolo
        };
        resultado.push((inicio, fin_de(j), clase));
        i = j;
    }
    resultado
}

/// Crea el `LayoutJob` coloreado. `linea_error` (empezando en 1) se marca con fondo rojo.
pub fn colorear(
    texto: &str,
    lenguaje: Lenguaje,
    oscuro: bool,
    tamano: f32,
    linea_error: Option<usize>,
) -> LayoutJob {
    let p = paleta(oscuro);
    let fuente = FontId::monospace(tamano);
    let fondo_error = if oscuro {
        Color32::from_rgba_unmultiplied(0xF4, 0x47, 0x47, 0x40)
    } else {
        Color32::from_rgba_unmultiplied(0xF4, 0x47, 0x47, 0x30)
    };

    // Rango de bytes de la línea con error
    let rango_error = linea_error.and_then(|n| {
        let mut inicio = 0;
        for (i, linea) in texto.split('\n').enumerate() {
            if i + 1 == n {
                return Some(inicio..inicio + linea.len());
            }
            inicio += linea.len() + 1;
        }
        None
    });

    let mut job = LayoutJob::default();
    for (ini, fin, clase) in trozos(texto, lenguaje) {
        let color = match clase {
            Clase::Normal => p.normal,
            Clase::Tipo => p.tipo,
            Clase::Control => p.control,
            Clase::Funcion => p.funcion,
            Clase::Texto => p.texto,
            Clase::Numero => p.numero,
            Clase::Comentario => p.comentario,
            Clase::Macro => p.macro_,
            Clase::Simbolo => p.simbolo,
        };
        // Partir el trozo si cruza el inicio/fin de la línea con error
        let mut cortes = vec![ini, fin];
        if let Some(r) = &rango_error {
            for c in [r.start, r.end] {
                if c > ini && c < fin {
                    cortes.push(c);
                }
            }
        }
        cortes.sort_unstable();
        for par in cortes.windows(2) {
            let (a, b) = (par[0], par[1]);
            let en_error = rango_error.as_ref().is_some_and(|r| a >= r.start && b <= r.end && a < r.end);
            let formato = TextFormat {
                font_id: fuente.clone(),
                color,
                background: if en_error { fondo_error } else { Color32::TRANSPARENT },
                italics: matches!(clase, Clase::Comentario),
                ..Default::default()
            };
            job.append(&texto[a..b], 0.0, formato);
        }
    }
    if texto.is_empty() {
        job.append("", 0.0, TextFormat { font_id: fuente, color: p.normal, ..Default::default() });
    }
    job
}

/// Números de línea alineados a la derecha.
pub fn numeros_de_linea(texto: &str) -> String {
    let lineas = texto.split('\n').count().max(1);
    let ancho = lineas.to_string().len();
    (1..=lineas).map(|n| format!("{n:>ancho$}")).collect::<Vec<_>>().join("\n")
}

pub fn texto_tenue(ui: &egui::Ui) -> Color32 {
    ui.visuals().weak_text_color()
}
