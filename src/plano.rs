//! Urbanismo: función pura que decide dónde va cada torre y cuánto mide.
//!
//! La ciudad es una cuadrícula de parcelas de lado `PASO`. Por las líneas
//! intermedias pasan las calles, siempre despejadas: el piloto automático
//! vuela por ellas sin chocar nunca con nada.

use macroquad::math::{vec2, vec3, Vec2, Vec3};

pub const PASO: f32 = 21.0;
/// Medidas de una ventana (un archivo) en unidades del mundo.
pub const VENTANA: Vec2 = Vec2::new(2.0, 1.2);
pub const MARGEN: f32 = 0.4;
pub const ZOCALO: f32 = 1.0;
/// Franja superior con el nombre del directorio.
pub const CABECERA: f32 = 2.4;
/// Lo mínimo que mide una calle de fachada a fachada.
pub const CALLE: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo {
    pub centro: Vec2,
    pub ancho: f32,
    pub alto: f32,
    pub cols: usize,
    pub filas: usize,
}

#[derive(Clone, Debug)]
pub struct Plano {
    pub central: Geo,
    pub torres: Vec<Geo>,
    /// La torre central ocupa las parcelas |i| <= k, |j| <= k.
    pub k: i32,
    /// Última corona de parcelas ocupada.
    pub r: i32,
    pub alto_max: f32,
}

/// Cara de un edificio: 0 = +z, 1 = +x, 2 = -z, 3 = -x.
/// Devuelve (normal hacia fuera, derecha de quien la mira desde fuera).
pub fn cara(c: usize) -> (Vec3, Vec3) {
    match c % 4 {
        0 => (Vec3::Z, Vec3::X),
        1 => (Vec3::X, -Vec3::Z),
        2 => (-Vec3::Z, -Vec3::X),
        _ => (-Vec3::X, Vec3::Z),
    }
}

impl Geo {
    fn nuevo(centro: Vec2, cols: usize, filas: usize) -> Geo {
        Geo {
            centro,
            ancho: cols as f32 * VENTANA.x + 2.0 * MARGEN,
            alto: ZOCALO + filas as f32 * VENTANA.y + CABECERA,
            cols,
            filas,
        }
    }

    pub fn huecos(&self) -> usize {
        self.cols * self.filas * 4
    }

    pub fn centro3(&self, y: f32) -> Vec3 {
        vec3(self.centro.x, y, self.centro.y)
    }

    /// Esquina inferior izquierda de una cara, vista desde fuera.
    pub fn esquina(&self, c: usize) -> Vec3 {
        let (n, d) = cara(c);
        self.centro3(0.0) + (n - d) * (self.ancho * 0.5)
    }

    /// (cara, columna, fila) de una ventana. La planta 0 es la de arriba y
    /// dentro de cada planta se da la vuelta al edificio.
    pub fn situar(&self, idx: usize) -> (usize, usize, usize) {
        let planta = self.cols * 4;
        let en = idx % planta;
        (en / self.cols, en % self.cols, idx / planta)
    }

    pub fn indice(&self, cara: usize, col: usize, fila: usize) -> usize {
        fila * self.cols * 4 + cara * self.cols + col
    }

    /// Centro de la ventana y normal de su fachada.
    pub fn ventana(&self, idx: usize) -> (Vec3, Vec3) {
        let (c, col, fila) = self.situar(idx);
        let (n, d) = cara(c);
        let u = MARGEN + (col as f32 + 0.5) * VENTANA.x;
        let v = self.alto - CABECERA - (fila as f32 + 0.5) * VENTANA.y;
        (self.esquina(c) + d * u + Vec3::Y * v, n)
    }

    /// Rayo contra el edificio: distancia y, si da en una ventana, su índice.
    pub fn rayo(&self, o: Vec3, dir: Vec3) -> Option<(f32, Option<usize>)> {
        let m = self.ancho * 0.5;
        let min = vec3(self.centro.x - m, 0.0, self.centro.y - m);
        let max = vec3(self.centro.x + m, self.alto, self.centro.y + m);
        let inv = dir.recip();
        let (a, b) = ((min - o) * inv, (max - o) * inv);
        let (cerca, lejos) = (a.min(b), a.max(b));
        let t = cerca.max_element();
        if t < 0.0 || t > lejos.min_element() || !t.is_finite() {
            return None;
        }
        if t == cerca.y {
            return Some((t, None)); // azotea
        }
        let c = match (t == cerca.x, dir.x > 0.0, dir.z > 0.0) {
            (true, true, _) => 3,
            (true, false, _) => 1,
            (false, _, true) => 2,
            (false, _, false) => 0,
        };
        let p = o + dir * t - self.esquina(c);
        let u = (p.dot(cara(c).1) - MARGEN) / VENTANA.x;
        let v = (self.alto - CABECERA - p.y) / VENTANA.y;
        let dentro = u >= 0.0 && v >= 0.0 && u < self.cols as f32 && v < self.filas as f32;
        Some((t, dentro.then(|| self.indice(c, u as usize, v as usize))))
    }
}

/// Columnas y plantas para n ventanas.
fn medir(n: usize, col_min: usize, col_max: usize, esbeltez: f32) -> (usize, usize) {
    let c = ((n as f32 / (4.0 * esbeltez)).sqrt().ceil() as usize).clamp(col_min, col_max);
    (c, n.div_ceil(4 * c).max(1))
}

/// `n_central`: archivos del directorio actual. `hijas`: ventanas de cada subdirectorio.
pub fn trazar(n_central: usize, hijas: &[usize]) -> Plano {
    let (mut c, mut f) = medir(n_central, 4, 400, 2.5);
    if f > 60 {
        c = n_central.div_ceil(4 * 60);
        f = n_central.div_ceil(4 * c);
    }
    let central = Geo::nuevo(Vec2::ZERO, c, f);
    // Parcelas que se come la torre central.
    let mut k = 0;
    while central.ancho > (2 * k + 1) as f32 * PASO - CALLE {
        k += 1;
    }

    let mut torres = Vec::with_capacity(hijas.len());
    let mut r = k;
    'fuera: while torres.len() < hijas.len() {
        r += 1;
        for (i, j) in corona(r) {
            let Some(&n) = hijas.get(torres.len()) else { break 'fuera };
            let (c, f) = medir(n, 3, 6, 4.0);
            torres.push(Geo::nuevo(vec2(i as f32, j as f32) * PASO, c, f));
        }
    }
    let alto_max = torres.iter().map(|t| t.alto).fold(central.alto, f32::max);
    Plano { central, torres, k, r, alto_max }
}


/// Parcelas a distancia r del centro, empezando por la de enfrente (+z).
fn corona(r: i32) -> Vec<(i32, i32)> {
    let mut v = Vec::with_capacity(8 * r as usize);
    v.extend((0..=r).map(|i| (i, r)));
    v.extend((-r..r).rev().map(|j| (r, j)));
    v.extend((-r..r).rev().map(|i| (i, -r)));
    v.extend((-r + 1..=r).map(|j| (-r, j)));
    v.extend((-r + 1..0).map(|i| (i, r)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_coronas_no_repiten() {
        for r in 1..6 {
            let mut v = corona(r);
            assert_eq!(v.len(), 8 * r as usize);
            v.sort();
            v.dedup();
            assert_eq!(v.len(), 8 * r as usize);
        }
    }

    #[test]
    fn nada_se_solapa_y_todo_cabe() {
        for (n, hijas) in [
            (0, vec![]),
            (1, vec![0; 1]),
            (37, vec![0, 5, 40, 500, 2880, 3, 9, 100, 7, 2, 0, 80]),
            (2318, vec![20; 130]),
            (90_000, vec![2880; 60]),
        ] {
            let p = trazar(n, &hijas);
            assert!(p.central.huecos() >= n);
            assert_eq!(p.torres.len(), hijas.len());
            let todas: Vec<_> = std::iter::once(p.central).chain(p.torres.clone()).collect();
            for (g, n) in p.torres.iter().zip(&hijas) {
                assert!(g.huecos() >= *n);
            }
            for (i, a) in todas.iter().enumerate() {
                for b in &todas[i + 1..] {
                    let d = (a.centro - b.centro).abs();
                    let hueco = d.max_element() - (a.ancho + b.ancho) * 0.5;
                    assert!(hueco >= CALLE - 0.01, "se pisan: {a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn el_rayo_encuentra_cada_ventana() {
        let p = trazar(300, &[75, 12]);
        for g in [p.central, p.torres[0], p.torres[1]] {
            for i in 0..g.huecos() {
                let (c, n) = g.ventana(i);
                let (t, v) = g.rayo(c + n * 3.0 + vec3(0.1, 0.1, 0.1), -n).unwrap();
                assert!((t - 3.0).abs() < 0.2);
                assert_eq!(v, Some(i));
            }
            assert!(g.rayo(g.centro3(500.0), Vec3::Y).is_none());
            assert_eq!(g.rayo(g.centro3(500.0) + vec3(0.1, 0., 0.1), -Vec3::Y).unwrap().1, None);
        }
    }
}
