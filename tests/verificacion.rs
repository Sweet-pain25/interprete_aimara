//! Pruebas: el intérprete y el programa Rust traducido (compilado con rustc) deben imprimir lo mismo.
//! Ejecutar con:  cargo test

use aimara::interprete::{Limites, ejecutar_en_hilo};
use std::process::Command;

fn salida_interprete(codigo: &str) -> Vec<String> {
    let c = aimara::compilar(codigo);
    assert!(c.errores.is_empty(), "errores inesperados: {:?}", c.errores);
    let r = ejecutar_en_hilo(c.programa.unwrap(), Limites::default(), None);
    assert!(r.error.is_none(), "error de ejecución: {:?}", r.error);
    r.salida
}

fn salida_rustc(codigo: &str, nombre: &str) -> Vec<String> {
    let rust = aimara::compilar(codigo).rust.unwrap();
    let dir = std::env::temp_dir().join(format!("prueba_aimara_{}_{nombre}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fuente = dir.join("p.rs");
    let exe = dir.join(if cfg!(windows) { "p.exe" } else { "p" });
    std::fs::write(&fuente, &rust).unwrap();
    let comp = Command::new("rustc").arg("--edition=2021").arg("-o").arg(&exe).arg(&fuente).output().unwrap();
    assert!(
        comp.status.success(),
        "rustc no compiló la traducción de {nombre}:\n{}\n--- código ---\n{rust}",
        String::from_utf8_lossy(&comp.stderr)
    );
    let warnings = String::from_utf8_lossy(&comp.stderr);
    assert!(warnings.trim().is_empty(), "rustc dio advertencias en {nombre}:\n{warnings}\n--- código ---\n{rust}");
    let out = Command::new(&exe).output().unwrap();
    assert!(out.status.success(), "el programa {nombre} falló");
    let _ = std::fs::remove_dir_all(&dir);
    String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect()
}

fn comparar(nombre: &str, codigo: &str) {
    let a = salida_interprete(codigo);
    let b = salida_rustc(codigo, nombre);
    assert_eq!(a, b, "salidas distintas en {nombre}");
}

#[test]
fn ejemplos_incluidos() {
    for entrada in std::fs::read_dir("ejemplos").unwrap() {
        let ruta = entrada.unwrap().path();
        let codigo = std::fs::read_to_string(&ruta).unwrap();
        let nombre = ruta.file_stem().unwrap().to_string_lossy().to_string();
        comparar(&nombre, &codigo);
    }
}

#[test]
fn casos_dificiles() {
    let casos = [
        ("mezcla_numeros", r##"
            jakhu a = 7
            chikata b = 2
            chikata c = a / b
            chikata d = a
            d += 1
            d = d * a - 3
            qillqa(a / 2, a % 3, c, d, a + b, -a, -b, 1.5 * 2)
            qillqa(a < b, a > b && b != 2.0, !(a == 7))
            qillqa(10 / 4, 10.0 / 4, 0.1 + 0.2)
        "##),
        ("textos", r##"
            aru s = "hola"
            aru t = s
            t += " mundo"
            s = s + "!"
            qillqa(s, t, "llaves {} y \"comillas\"", 'simple')
            qillqa("n=" + 5 + ", d=" + 2.5)
            qillqa(s == "hola!", t < "zzz", "a" < "b", "x" == "x", s != t)
            aru vacio = ""
            qillqa(vacio + vacio)
            qillqa("solo texto")
            qillqa()
            qillqa("tab\tsalto\nlinea")
        "##),
        ("nombres_raros", r##"
            jakhu k'ari = 1
            jakhu type = 2
            jakhu año = 3
            lurawi match(jakhu fn) jakhu { kuttaya fn + 1 }
            qillqa(k'ari, type, año, match(type))
        "##),
        ("funciones", r##"
            lurawi saludo(aru n, jakhu veces) {
                jakhu i = 0
                muyu i < veces {
                    qillqa(i, n)
                    i += 1
                }
                kuttaya
            }
            lurawi mitad(chikata x) chikata { kuttaya x / 2 }
            lurawi cuadrado(jakhu x) jakhu { kuttaya x * x }
            lurawi texto(jakhu x) aru { kuttaya "#" + x }
            lurawi es_par(jakhu x) jakhu {
                jisa x % 2 == 0 { kuttaya 1 } janiwa { kuttaya 0 }
            }
            saludo("aru", 2)
            qillqa(mitad(5), mitad(cuadrado(3)), texto(cuadrado(4)), es_par(10) + es_par(7))
            qillqa(despues(1))
            lurawi despues(jakhu x) jakhu { kuttaya x + 100 }
        "##),
        ("bloques", r##"
            jakhu x = 1
            jisa x == 1 {
                jakhu x = 50
                qillqa("dentro", x)
            }
            qillqa("fuera", x)
            jakhu n = 0
            muyu n < 3 { jakhu y = n * 10  qillqa(y)  n += 1 }
            jisa (1 < 2) == (3 < 4) { qillqa("ok") }
            jisa 1 > 2 || 2 > 1 && !(3 < 1) { qillqa("logica") }
            qillqa(2 - -3, 2 - (-3), -(2 + 3), 2 * (3 + 4), (2 * 3) + 4, 20 - (5 - 2), 20 / (2 * 5))
        "##),
    ];
    for (nombre, codigo) in casos {
        comparar(nombre, codigo);
    }
}

fn primer_error(codigo: &str) -> String {
    let c = aimara::compilar(codigo);
    assert!(!c.errores.is_empty(), "se esperaba un error en:\n{codigo}");
    c.errores[0].mensaje.clone()
}

#[test]
fn errores() {
    let casos = [
        ("jakhu x = \"hola\"", "es de tipo jakhu"),
        ("qillqa(y)", "no está declarada"),
        ("jakhu x = 1 jakhu x = 2", "ya fue declarada"),
        ("jakhu x = 1 lurawi f() { qillqa(x) }", "pásala como parámetro"),
        ("lurawi f(jakhu a) jakhu { jisa a > 1 { kuttaya 1 } }", "todos los caminos"),
        ("lurawi f(jakhu a) { } f()", "recibe 1 parámetro"),
        ("jisa 5 { }", "debe ser una comparación"),
        ("aru s = \"a\" - \"b\"", "no se puede usar '-'"),
        ("kuttaya 5", "solo se puede usar dentro"),
        ("noexiste(1)", "no existe"),
        ("jakhu main = 1", "nombre reservado"),
        ("jakhu x = 1 jakhu x' = 2 jakhu x_ = 3", "se traducirían igual"),
        ("jakhu x = 3.5", "es de tipo jakhu"),
        ("jakhu aru = 5", "palabra reservada"),
        ("toy x = 5", "después de 'toy'"),
        ("qillqa(\"hola)", "texto sin cerrar"),
        ("jakhu x = 5 @", "carácter no reconocido"),
        ("jisa 1 < 2 { qillqa(1)", "nunca se cierra"),
        ("jisa 1 < 2 { lurawi f() { } }", "solo se pueden declarar fuera"),
        ("jakhu 2x = 1", "no pueden empezar con un dígito"),
    ];
    for (codigo, esperado) in casos {
        let m = primer_error(codigo);
        assert!(m.contains(esperado), "para `{codigo}` se esperaba un mensaje con «{esperado}», pero fue: {m}");
    }
}

#[test]
fn errores_de_ejecucion() {
    let ejecutar = |codigo: &str| {
        let c = aimara::compilar(codigo);
        assert!(c.errores.is_empty(), "{:?}", c.errores);
        ejecutar_en_hilo(c.programa.unwrap(), Limites { max_pasos: 100_000, ..Default::default() }, None)
    };
    let r = ejecutar("jakhu x = 0 qillqa(\"antes\") qillqa(5 / x)");
    assert_eq!(r.salida, vec!["antes"]);
    assert!(r.error.unwrap().mensaje.contains("división entre cero"));

    let r = ejecutar("jakhu x = 0 muyu x < 1 { x = 0 }");
    assert!(r.error.unwrap().mensaje.contains("bucle"));

    let r = ejecutar("lurawi f(jakhu n) jakhu { kuttaya f(n + 1) } qillqa(f(0))");
    assert!(r.error.unwrap().mensaje.contains("demasiadas llamadas"));

    let r = ejecutar("jakhu x = 9223372036854775807 x += 1");
    assert!(r.error.unwrap().mensaje.contains("desbordamiento"));
}
