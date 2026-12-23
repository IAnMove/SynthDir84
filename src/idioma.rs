//! Los textos del programa en cada idioma. Están en `lang/*.txt`, con las
//! instrucciones para añadir otro.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

/// (código, contenido del archivo), por orden alfabético.
const IDIOMAS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/idiomas.rs"));
/// El que se usa si no tenemos el del sistema, y para lo que falte en otros.
const RESERVA: &str = "en";
/// Letras que caben en algunos sitios.
const TOPES: [(&str, usize); 4] = [("clase.", 13), ("accion.", 38), ("mundo.pie", 118), ("arranque.", 45)];

type Textos = HashMap<String, String>;

pub struct Idioma {
    pub codigo: String,
    textos: Textos,
}

static ACTUAL: OnceLock<Idioma> = OnceLock::new();

fn actual() -> &'static Idioma {
    ACTUAL.get_or_init(|| {
        let del_sistema = sys_locale::get_locales().find_map(|l| incluido(&l));
        del_sistema.or_else(|| incluido(RESERVA)).expect("falta lang/en.txt")
    })
}

/// Fija el idioma: un código o la ruta de un archivo de traducción.
pub fn poner(cual: &str) -> Result<(), String> {
    if ACTUAL.get().is_some() {
        return Ok(());
    }
    let i = if cual.ends_with(".txt") {
        let s = std::fs::read_to_string(cual).map_err(|e| format!("{cual}: {e}"))?;
        let mut mio = leer(&s);
        for q in revisar(&mio) {
            eprintln!("{}", crate::letras::disfrazar(&format!("{cual}: {q}")));
        }
        mio.retain(|k, v| k != "ficha.fecha" || fecha_valida(v));
        let codigo = std::path::Path::new(cual).file_stem().unwrap_or_default().to_string_lossy().into();
        completar(codigo, mio)
    } else {
        incluido(cual).ok_or_else(|| con("error.idioma", &[("idioma", &cual), ("lista", &lista())]))?
    };
    let _ = ACTUAL.set(i);
    Ok(())
}

/// Los códigos disponibles: "en, es".
pub fn lista() -> String {
    IDIOMAS.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")
}

pub fn codigo() -> &'static str {
    &actual().codigo
}

/// Del propio programa. Vale "es", "es_ES.UTF-8", "pt-BR"...
fn incluido(pedido: &str) -> Option<Idioma> {
    let p = pedido.split(['.', '@']).next()?.replace('_', "-").to_lowercase();
    let busca = |c: &str| IDIOMAS.iter().find(|x| x.0.to_lowercase() == c);
    let (codigo, s) = busca(&p).or_else(|| busca(p.split('-').next()?))?;
    Some(completar(codigo.to_string(), leer(s)))
}

fn completar(codigo: String, mio: Textos) -> Idioma {
    let base = IDIOMAS.iter().find(|x| x.0 == RESERVA).map(|x| leer(x.1)).unwrap_or_default();
    Idioma { codigo, textos: base.into_iter().chain(mio).collect() }
}

fn leer(s: &str) -> Textos {
    let lineas = s.lines().map(str::trim).filter(|l| !l.starts_with(['#', '\u{feff}']));
    let pares = lineas.filter_map(|l| l.split_once('='));
    pares.map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).filter(|x| !x.1.is_empty()).collect()
}

fn fecha_valida(f: &str) -> bool {
    use chrono::format::{Item, StrftimeItems};
    !StrftimeItems::new(f).any(|i| matches!(i, Item::Error))
}

/// Los huecos de un texto, ordenados y sin repetir.
fn huecos(s: &str) -> Vec<&str> {
    let mut v: Vec<&str> = s.split('{').skip(1).filter_map(|x| Some(x.split_once('}')?.0)).collect();
    v.sort();
    v.dedup();
    v
}

/// Qué le pasa a una traducción, comparada con la de reserva.
fn revisar(mio: &Textos) -> Vec<String> {
    let base = leer(IDIOMAS.iter().find(|x| x.0 == RESERVA).unwrap().1);
    let mut r = vec![];
    for (k, b) in &base {
        let Some(v) = mio.get(k) else {
            r.push(format!("{k}: ?  ({b})"));
            continue;
        };
        if huecos(v) != huecos(b) {
            r.push(format!("{k}: {{}} {:?} != {:?}", huecos(v), huecos(b)));
        }
        if let Some(c) = v.chars().find(|c| !crate::letras::en_fuente(*c)) {
            r.push(format!("{k}: font / fuente: {c:?}"));
        }
        let largo = v.chars().count();
        if let Some(t) = TOPES.iter().find(|t| k.starts_with(t.0) && largo > t.1) {
            r.push(format!("{k}: {largo} > {}", t.1));
        }
        if k == "ficha.fecha" && !fecha_valida(v) || k.starts_with("ayuda.") && b.contains('|') != v.contains('|') {
            r.push(format!("{k}: {v:?}  ({b})"));
        }
    }
    r.extend(mio.keys().filter(|k| !base.contains_key(*k)).map(|k| format!("{k}: ???")));
    r.sort();
    r
}

/// El texto de una clave.
pub fn tr(clave: &'static str) -> &'static str {
    actual().textos.get(clave).map_or(clave, |s| s)
}

/// El texto de una clave, con sus huecos rellenos.
pub fn con(clave: &'static str, datos: &[(&str, &dyn Display)]) -> String {
    rellenar(tr(clave), datos)
}

/// Singular o plural de una clave "uno | varios", según `n`, que rellena {n}.
pub fn contar(clave: &'static str, n: usize, datos: &[(&str, &dyn Display)]) -> String {
    let todos: Vec<_> = [("n", &n as &dyn Display)].into_iter().chain(datos.iter().copied()).collect();
    let (uno, varios) = par(clave);
    rellenar(if n == 1 { uno } else { varios }, &todos)
}

/// Las dos mitades de "a | b". Si solo hay una, vale por las dos.
pub fn par(clave: &'static str) -> (&'static str, &'static str) {
    let s = tr(clave);
    s.split_once('|').map_or((s, s), |(a, b)| (a.trim(), b.trim()))
}

/// De una sola pasada: un archivo llamado "{n}" no debe liarla.
fn rellenar(s: &str, datos: &[(&str, &dyn Display)]) -> String {
    let (mut r, mut resto) = (String::with_capacity(s.len() + 16), s);
    while let Some((a, b)) = resto.split_once('{') {
        r.push_str(a);
        let hueco = b.split_once('}').and_then(|(k, sigue)| Some((datos.iter().find(|d| d.0 == k)?, sigue)));
        if let Some((d, sigue)) = hueco {
            r.push_str(&d.1.to_string());
            resto = sigue;
        } else {
            r.push('{');
            resto = b;
        }
    }
    r + resto
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_idiomas_estan_completos() {
        assert!(IDIOMAS.len() >= 2);
        for (c, s) in IDIOMAS {
            assert_eq!(revisar(&leer(s)), Vec::<String>::new(), "lang/{c}.txt");
        }
    }

    /// Toda clave que usa el código existe, y no sobra ninguna.
    #[test]
    fn las_claves_del_codigo_existen() {
        let textos = leer(IDIOMAS.iter().find(|x| x.0 == RESERVA).unwrap().1);
        let grupos: Vec<&str> = textos.keys().map(|k| k.split('.').next().unwrap()).collect();
        let mut usadas = std::collections::HashSet::new();
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let f = f.unwrap().path();
            if f.is_dir() || f.ends_with("idioma.rs") {
                continue;
            }
            let s = std::fs::read_to_string(&f).unwrap();
            for t in s.split('"') {
                let Some((g, n)) = t.split_once('.') else { continue };
                if grupos.contains(&g) && !n.is_empty() && n.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit()) {
                    assert!(textos.contains_key(t), "{}: no existe {t}", f.display());
                    usadas.insert(t.to_string());
                }
            }
        }
        usadas.extend(["error.idioma".into()]);
        let sobran: Vec<_> = textos.keys().filter(|k| !usadas.contains(*k)).collect();
        assert!(sobran.is_empty(), "sin usar: {sobran:?}");
    }

    #[test]
    fn reconoce_el_del_sistema() {
        let c = |s| incluido(s).map(|i| i.codigo);
        assert_eq!(c("es_ES.UTF-8").as_deref(), Some("es"));
        assert_eq!(c("es-419").as_deref(), Some("es"));
        assert_eq!(c("EN").as_deref(), Some("en"));
        assert_eq!(c("C.UTF-8"), None);
        assert_eq!(c("tlh"), None);
    }

    #[test]
    fn rellena_los_huecos_de_una_pasada() {
        assert_eq!(rellenar("{a} y {b}", &[("a", &"{b}"), ("b", &7)]), "{b} y 7");
        assert_eq!(rellenar("{c} {", &[("a", &1)]), "{c} {");
    }

    #[test]
    fn una_traduccion_a_medias_se_completa_y_se_queja() {
        let mio = leer("# fr\nboton.volver = RETOUR\nmundo.nivel = NIVEAU\nficha.fecha = %Q\nnada.de_nada = x\n");
        let quejas = revisar(&mio).join("\n");
        for q in ["boton.pausa: ?", "mundo.nivel: {}", "ficha.fecha: ", "nada.de_nada: ???"] {
            assert!(quejas.contains(q), "{q}");
        }
        assert!(!quejas.contains("boton.volver:"));
        let i = completar("fr".into(), mio);
        assert_eq!((&*i.textos["boton.volver"], &*i.textos["boton.pausa"]), ("RETOUR", "SPACE PAUSE"));
    }
}
