//! Paletas de neón. Las monocromas tiñen la imagen entera en el último paso.
//!
//! Además, cada directorio vive en una dimensión: la misma paleta girada unos
//! grados y con otro cielo y otro suelo. Depende solo de la ruta, así que cada
//! sitio tiene siempre el mismo aspecto y nunca el de su directorio padre.

use std::path::Path;

pub type Rgb = [f32; 3];

#[derive(Clone, Copy)]
pub struct Tema {
    /// Clave de su nombre en `lang/`.
    pub nombre: &'static str,
    pub neon1: Rgb,
    pub neon1b: Rgb,
    pub neon2: Rgb,
    pub niebla: Rgb,
    pub sol: bool,
    pub mono: Option<Rgb>,
    /// Variantes del dibujo del cielo y del suelo (ver los shaders).
    pub cielo: f32,
    pub suelo: f32,
}

const GIBSON: Tema = Tema {
    nombre: "paleta.gibson",
    neon1: [0.10, 0.85, 1.0],
    neon1b: [0.35, 0.45, 1.0],
    neon2: [0.12, 0.38, 1.0],
    niebla: [0.010, 0.028, 0.095],
    sol: false,
    mono: None,
    cielo: 0.0,
    suelo: 0.0,
};

pub const TEMAS: [Tema; 4] = [
    GIBSON,
    Tema {
        nombre: "paleta.miami",
        neon1: [1.0, 0.22, 0.62],
        neon1b: [0.20, 0.88, 1.0],
        neon2: [0.70, 0.16, 1.0],
        niebla: [0.095, 0.014, 0.125],
        sol: true,
        ..GIBSON
    },
    Tema { nombre: "paleta.fosforo", mono: Some([0.25, 1.0, 0.42]), ..GIBSON },
    Tema { nombre: "paleta.ambar", mono: Some([1.0, 0.66, 0.16]), ..GIBSON },
];

/// (giro de tono en grados, cielo, suelo)
const DIMENSIONES: [(f32, f32, f32); 6] =
    [(0., 0., 0.), (-42., 1., 2.), (48., 2., 1.), (84., 4., 3.), (-78., 5., 0.), (24., 3., 2.)];

/// FNV-1a: queremos el mismo número en todos los sistemas y versiones.
pub fn huella(b: &[u8]) -> u32 {
    b.iter().fold(0x811c_9dc5, |h, &x| (h ^ x as u32).wrapping_mul(0x0100_0193))
}

/// Cada nivel suma entre 1 y N-1, así que un hijo nunca cae en la dimensión de
/// su padre. La carpeta personal es la dimensión 0, la de los colores de fábrica.
pub fn dimension(ruta: &Path) -> usize {
    let n = DIMENSIONES.len();
    let cadena = |r: &Path| {
        r.components().fold(0, |d, c| {
            (d + 1 + huella(c.as_os_str().as_encoded_bytes()) as usize % (n - 1)) % n
        })
    };
    let casa = std::env::home_dir().map_or(0, |c| cadena(&c));
    (cadena(ruta) + n - casa) % n
}

/// Gira el tono sin caer en el rojo, que significa "prohibido", ni en azules
/// tan oscuros que no se lean.
fn girar(c: Rgb, grados: f32) -> Rgb {
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = (max - min).max(1e-5);
    let h = if max == c[0] {
        (c[1] - c[2]) / d
    } else if max == c[1] {
        2.0 + (c[2] - c[0]) / d
    } else {
        4.0 + (c[0] - c[1]) / d
    };
    let mut h = (h * 60.0 + grados).rem_euclid(360.0);
    if h < 28.0 {
        h = 28.0;
    } else if h > 335.0 {
        h = 335.0;
    }
    let canal = |n: f32| {
        let k = (n + h / 60.0).rem_euclid(6.0);
        max - d * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    let mut r = [canal(5.0), canal(3.0), canal(1.0)];
    let luz = (r[0] * 0.3 + r[1] * 0.59 + r[2] * 0.11) / max;
    let blanco = ((0.40 - luz) / (1.0 - luz)).clamp(0.0, 0.5);
    r.iter_mut().for_each(|x| *x += (max - *x) * blanco);
    r
}

impl Tema {
    pub fn en(&self, dim: usize) -> Tema {
        let (g, cielo, suelo) = DIMENSIONES[dim % DIMENSIONES.len()];
        if g == 0.0 {
            return Tema { cielo, suelo, ..*self };
        }
        Tema {
            neon1: girar(self.neon1, g),
            neon1b: girar(self.neon1b, g),
            neon2: girar(self.neon2, g),
            niebla: girar(self.niebla, g),
            cielo,
            suelo,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nadie_vive_en_la_dimension_de_su_padre() {
        for r in ["/usr/share/doc/nada", "/home/x/fotos/2024", "/a/a/a/a/a/a/a"] {
            let mut p = Path::new(r);
            while let Some(q) = p.parent() {
                assert_ne!(dimension(p), dimension(q), "{p:?}");
                p = q;
            }
        }
        if let Some(c) = std::env::home_dir() {
            assert_eq!(dimension(&c), 0);
        }
    }

    #[test]
    fn los_giros_son_colores_y_no_rojos() {
        for t in &TEMAS {
            for d in 0..DIMENSIONES.len() {
                let t = t.en(d);
                for c in [t.neon1, t.neon1b, t.neon2, t.niebla] {
                    assert!(c.iter().all(|x| (0.0..=1.0).contains(x)), "{c:?}");
                }
                assert!(t.neon1[1] > 0.15 || t.neon1[2] > 0.3, "parece prohibido: {:?}", t.neon1);
            }
        }
        // Sin giro (o con la vuelta entera) sale el mismo color.
        let c = [0.1, 0.85, 1.0];
        assert!(girar(c, 360.0).iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-3));
    }
}
