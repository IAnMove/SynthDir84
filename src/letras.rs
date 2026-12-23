//! Texto dentro del mundo 3D.
//!
//! macroquad abre una llamada de dibujo por cada matriz distinta, así que
//! escribir cientos de nombres en las fachadas con `draw_text` saldría
//! carísimo. Aquí horneamos la fuente (monoespaciada) en una textura y cada
//! letra es un rectángulo más de una única malla.

use macroquad::models::Vertex;
use macroquad::prelude::*;
use std::borrow::Cow;
use std::sync::OnceLock;
use std::collections::HashMap;

pub const FUENTE: &[u8] = include_bytes!("../assets/VT323-Regular.ttf");
/// Avance horizontal de VT323, en fracciones del tamaño de letra.
pub const AVANCE: f32 = 0.4;

const PX: f32 = 48.0;
const CELDA: (usize, usize) = (28, 60);
const COLS: usize = 32;
const BASE: f32 = 46.0;
const IZQ: f32 = 4.0;

/// ¿Sabe la fuente dibujar este carácter?
pub fn en_fuente(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{a0}'..='\u{17e}' | '\u{218}'..='\u{21b}' | '–' | '—' | '‘' | '’' | '“' | '”' | '•' | '…' | '€')
}

/// Modo anónimo: (nombres reales en minúsculas, alias).
static DISFRAZ: OnceLock<(Vec<Vec<char>>, String)> = OnceLock::new();

/// Desde ahora el nombre de usuario sale en pantalla como un alias al azar.
/// Devuelve el alias.
pub fn ponerse_disfraz() -> &'static str {
    if let Some((_, alias)) = DISFRAZ.get() {
        return alias;
    }
    let casa = std::env::home_dir().and_then(|c| Some(c.file_name()?.to_string_lossy().into_owned()));
    let entorno = ["USER", "LOGNAME", "USERNAME"].map(|v| std::env::var(v).ok());
    let reales = casa.into_iter().chain(entorno.into_iter().flatten()).map(|n| n.to_lowercase().chars().collect());
    let reales: Vec<Vec<char>> = reales.filter(|n: &Vec<char>| !n.is_empty()).collect();
    const ALIAS: [&str; 16] = [
        "zerocool", "acidburn", "crashoverride", "cerealkiller", "lordnikon", "phantomphreak", "neo", "trinity",
        "morpheus", "flynn", "tron", "deckard", "joshua", "falken", "nedry", "cypher",
    ];
    let azar = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let libres: Vec<_> = ALIAS.iter().filter(|a| !reales.iter().any(|r| a.contains(&r.iter().collect::<String>()))).collect();
    let alias = libres.get(azar as usize / 1000 % libres.len().max(1)).map_or("???", |a| **a);
    &DISFRAZ.get_or_init(|| (reales, alias.into())).1
}

/// Cambia el nombre de usuario por el alias allá donde aparezca, incluso
/// pegado a otras letras: aquí es mejor pasarse que quedarse corto.
pub fn disfrazar(s: &str) -> Cow<'_, str> {
    match DISFRAZ.get() {
        Some((reales, alias)) => sustituir(s, reales, alias),
        None => s.into(),
    }
}

fn sustituir<'a>(s: &'a str, reales: &[Vec<char>], alias: &str) -> Cow<'a, str> {
    let c: Vec<char> = s.chars().collect();
    let igual = |i: usize, r: &[char]| {
        c.len() - i >= r.len() && c[i..].iter().zip(r).all(|(a, b)| a.to_lowercase().eq(std::iter::once(*b)))
    };
    let (mut r, mut i, mut hubo) = (String::with_capacity(s.len()), 0, false);
    while i < c.len() {
        if let Some(n) = reales.iter().filter(|n| igual(i, n)).map(|n| n.len()).max() {
            r.push_str(alias);
            (i, hubo) = (i + n, true);
        } else {
            r.push(c[i]);
            i += 1;
        }
    }
    if hubo { r.into() } else { s.into() }
}

/// Convierte un nombre cualquiera en algo que se pueda pintar: recompone los
/// acentos sueltos de macOS y cambia lo impresentable por '¤'.
pub fn mostrable(s: &str) -> String {
    let s = &disfrazar(s);
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        if ('\u{300}'..='\u{36f}').contains(&c) {
            const SUELTOS: &str = "a\u{301}áe\u{301}éi\u{301}ío\u{301}óu\u{301}úA\u{301}ÁE\u{301}ÉI\u{301}ÍO\u{301}ÓU\u{301}Ún\u{303}ñN\u{303}Ñu\u{308}üU\u{308}Üa\u{300}àe\u{300}èo\u{300}òc\u{327}çC\u{327}Ç";
            if let Some(b) = r.pop() {
                let t: Vec<char> = SUELTOS.chars().collect();
                let junto = t.chunks(3).find(|t| t[0] == b && t[1] == c).map(|t| t[2]);
                r.push(junto.unwrap_or(b));
            }
        } else {
            r.push(if en_fuente(c) { c } else { '¤' });
        }
    }
    r
}

/// Recorta por el medio, que en los archivos el final (la extensión) importa.
pub fn recortar(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let max = max.max(3);
    let cola = (max - 1) / 3;
    let cabeza = max - 1 - cola;
    let mut r: String = s.chars().take(cabeza).collect();
    r.push('…');
    r.extend(s.chars().skip(n - cola));
    r
}

pub struct Letras {
    pub textura: Texture2D,
    mapa: HashMap<char, usize>,
    dim: Vec2,
    pub verts: Vec<Vertex>,
}

impl Letras {
    pub fn nuevas() -> Letras {
        let f = fontdue::Font::from_bytes(FUENTE, Default::default()).expect("fuente empotrada");
        let chars: Vec<char> = (' '..='\u{20ac}').filter(|&c| en_fuente(c)).collect();
        let (an, al) = (COLS * CELDA.0, chars.len().div_ceil(COLS) * CELDA.1);
        let mut px = vec![255u8; an * al * 4];
        px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 0);
        let mut mapa = HashMap::new();
        for (n, &c) in chars.iter().enumerate() {
            mapa.insert(c, n);
            let (m, bits) = f.rasterize(c, PX);
            let x0 = (n % COLS * CELDA.0) as i32 + IZQ as i32 + m.xmin;
            let y0 = (n / COLS * CELDA.1) as i32 + BASE as i32 - m.ymin - m.height as i32;
            for y in 0..m.height {
                for x in 0..m.width {
                    let (tx, ty) = (x0 + x as i32, y0 + y as i32);
                    if tx >= 0 && ty >= 0 && (tx as usize) < an && (ty as usize) < al {
                        px[(ty as usize * an + tx as usize) * 4 + 3] = bits[y * m.width + x];
                    }
                }
            }
        }
        let textura = Texture2D::from_rgba8(an as u16, al as u16, &px);
        let id = textura.raw_miniquad_id();
        // Mipmaps: sin ellos las letras lejanas hierven.
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.texture_generate_mipmaps(id);
        ctx.texture_set_filter(id, FilterMode::Linear, miniquad::MipmapFilterMode::Linear);
        Letras { textura, mapa, dim: vec2(an as f32, al as f32), verts: vec![] }
    }

    /// Escribe `s` desde `p` (izquierda, línea base) con letra de `em` unidades.
    pub fn escribir(&mut self, s: &str, p: Vec3, der: Vec3, arr: Vec3, em: f32, color: Color) {
        let col: [u8; 4] = color.into();
        let (an, al) = (CELDA.0 as f32, CELDA.1 as f32);
        for (i, c) in s.chars().enumerate() {
            if c == ' ' {
                continue;
            }
            let n = *self.mapa.get(&c).unwrap_or(&self.mapa[&'¤']);
            let (tx, ty) = ((n % COLS) as f32 * an, (n / COLS) as f32 * al);
            let o = p + der * (em * (i as f32 * AVANCE - IZQ / PX));
            for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                let q = o + der * (u * an / PX * em) + arr * ((BASE - v * al) / PX * em);
                let mut w = Vertex::new2(q, (vec2(tx, ty) + vec2(u * an, v * al)) / self.dim, WHITE);
                w.color = col;
                self.verts.push(w);
            }
        }
    }

    pub fn centrado(&mut self, s: &str, p: Vec3, der: Vec3, arr: Vec3, em: f32, color: Color) {
        let medio = s.chars().count() as f32 * AVANCE * em * 0.5;
        self.escribir(s, p - der * medio, der, arr, em, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_presentables() {
        assert_eq!(mostrable("cancio\u{301}n n\u{303}"), "canción ñ");
        assert_eq!(mostrable("a\nb🎬"), "a¤b¤");
        assert_eq!(mostrable("\u{301}x"), "x");
    }

    #[test]
    fn el_disfraz_tapa_todas_las_formas() {
        let r = [vec!['a', 'n', 'a', 'x'], vec!['a', 'n', 'a']];
        let d = |s| sustituir(s, &r, "neo").into_owned();
        assert_eq!(d("/home/anax/fotos"), "/home/neo/fotos");
        assert_eq!(d("ANAX_2024 deAna"), "neo_2024 deneo");
        assert_eq!(d("niño, sin más"), "niño, sin más");
        assert_eq!(d("an"), "an");
    }

    #[test]
    fn recorte_conserva_la_extension() {
        let r = recortar("un_nombre_larguisimo_de_verdad.txt", 16);
        assert_eq!(r.chars().count(), 16);
        assert!(r.ends_with(".txt"));
        assert_eq!(recortar("corto", 16), "corto");
    }
}
