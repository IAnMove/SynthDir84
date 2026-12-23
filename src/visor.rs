//! Lo que sale en la pantalla gigante cuando el archivo solo suena: un
//! visualizador dibujado a mano en 320x180, como los de los programas de
//! música de la época. También mide los golpes para que lata la ciudad.

use crate::cinta::Cuadro;
use crate::tema::Rgb;
use std::f32::consts::{PI, TAU};

/// Claves de sus nombres en `lang/`.
pub const VISUALES: [&str; 3] = ["visual.barras", "visual.onda", "visual.estrellas"];

const W: usize = 320;
const H: usize = 180;
pub const TAMANO: (u32, u32) = (W as u32, H as u32);
/// Muestras que se analizan de cada vez.
pub const TRAMO: usize = 2048;
const BANDAS: usize = 32;
/// Lado de la carátula en píxeles gordos.
pub const CARA: u32 = 72;

pub struct Visor {
    /// Color acumulado, para que lo anterior se apague poco a poco.
    lienzo: Vec<Rgb>,
    barras: [f32; BANDAS],
    picos: [f32; BANDAS],
    /// El máximo reciente: una canción floja también llena la pantalla.
    techo: f32,
    /// Golpe de graves y brillo de agudos (0..1).
    pub graves: f32,
    pub agudos: f32,
    media: f32,
    estrellas: Vec<[f32; 3]>,
    azar: u32,
    giro: f32,
    pub caratula: Option<Cuadro>,
}

/// Transformada rápida de Fourier de toda la vida, sobre el propio vector.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut l = 2;
    while l <= n {
        let (s, c) = (-TAU / l as f32).sin_cos();
        for i in (0..n).step_by(l) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in i..i + l / 2 {
                let m = k + l / 2;
                let (x, y) = (re[m] * wr - im[m] * wi, re[m] * wi + im[m] * wr);
                (re[m], im[m]) = (re[k] - x, im[k] - y);
                (re[k], im[k]) = (re[k] + x, im[k] + y);
                (wr, wi) = (wr * c - wi * s, wr * s + wi * c);
            }
        }
        l *= 2;
    }
}

fn mezcla(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

fn por(a: Rgb, k: f32) -> Rgb {
    a.map(|x| x * k)
}

impl Visor {
    pub fn nuevo() -> Visor {
        let mut v = Visor {
            lienzo: vec![[0.0; 3]; W * H],
            barras: [0.0; BANDAS],
            picos: [0.0; BANDAS],
            techo: 0.05,
            graves: 0.0,
            agudos: 0.0,
            media: 0.0,
            estrellas: vec![],
            azar: 0x02F6_E2B1,
            giro: 0.0,
            caratula: None,
        };
        v.estrellas = (0..110).map(|_| [v.uno() * 2.0 - 1.0, v.uno() * 2.0 - 1.0, v.uno()]).collect();
        v
    }

    fn uno(&mut self) -> f32 {
        self.azar = self.azar.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.azar >> 8) as f32 / (1 << 24) as f32
    }

    fn punto(&mut self, x: i32, y: i32, c: Rgb) {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            let p = &mut self.lienzo[y as usize * W + x as usize];
            *p = std::array::from_fn(|i| p[i].max(c[i]));
        }
    }

    fn caja(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for j in y.max(0)..(y + h).min(H as i32) {
            for i in x.max(0)..(x + w).min(W as i32) {
                self.lienzo[j as usize * W + i as usize] = c;
            }
        }
    }

    fn linea(&mut self, a: (f32, f32), b: (f32, f32), c: Rgb) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0) as i32;
        for i in 0..=n.min(600) {
            let k = i as f32 / n as f32;
            self.punto((a.0 + (b.0 - a.0) * k) as i32, (a.1 + (b.1 - a.1) * k) as i32, c);
        }
    }

    /// Mide lo que suena. Con `m` corto o vacío, todo decae.
    fn analizar(&mut self, m: &[f32], ritmo: f32, dt: f32) {
        let mut nuevas = [0.0f32; BANDAS];
        if m.len() == TRAMO {
            let ventana = |i: usize| 0.5 - 0.5 * (i as f32 / TRAMO as f32 * TAU).cos();
            let mut re: Vec<f32> = m.iter().enumerate().map(|(i, x)| x * ventana(i)).collect();
            let mut im = vec![0.0; TRAMO];
            fft(&mut re, &mut im);
            // Bandas repartidas como oye el oído: cada una, un poco más ancha.
            let borde = |b: usize| 45.0 * (13_000.0f32 / 45.0).powf(b as f32 / BANDAS as f32) * TRAMO as f32 / ritmo;
            for (b, n) in nuevas.iter_mut().enumerate() {
                let (i0, i1) = (borde(b), borde(b + 1));
                let i0 = (i0 as usize).clamp(1, TRAMO / 2 - 1);
                let i1 = (i1.ceil() as usize).clamp(i0 + 1, TRAMO / 2);
                let e = (i0..i1).map(|i| re[i].hypot(im[i])).fold(0.0, f32::max) / (TRAMO as f32 * 0.25);
                // Los agudos llevan mucha menos energía: se compensan.
                *n = e * (0.5 + 3.5 * b as f32 / BANDAS as f32);
            }
        }
        let max = nuevas.iter().copied().fold(0.0, f32::max);
        self.techo = max.max(self.techo * (-dt * 0.12).exp()).max(0.02);
        for (b, n) in nuevas.iter().enumerate() {
            // En decibelios: 42 de margen de abajo arriba.
            let v = (1.0 + 20.0 * (n / self.techo).max(1e-5).log10() / 42.0).clamp(0.0, 1.0);
            let k = if v > self.barras[b] { 30.0 } else { 9.0 };
            self.barras[b] += (v - self.barras[b]) * (1.0 - (-dt * k).exp());
            self.picos[b] = (self.picos[b] - dt * 0.35).max(self.barras[b]);
        }
        // El golpe es lo que los graves sobresalen de su propia media.
        let g = self.barras[..7].iter().sum::<f32>() / 7.0;
        self.media += (g - self.media) * (1.0 - (-dt * 1.5).exp());
        let golpe = (g * 0.45 + (g - self.media).max(0.0) * 3.0).min(1.0);
        self.graves = golpe.max(self.graves * (-dt * 7.0).exp());
        let a = self.barras[18..].iter().sum::<f32>() / (BANDAS - 18) as f32;
        self.agudos += (a - self.agudos) * (1.0 - (-dt * 14.0).exp());
    }

    /// Un fotograma. `m`: las últimas TRAMO muestras oídas.
    pub fn dibujar(&mut self, m: &[f32], ritmo: f32, dt: f32, visual: usize, [n1, n2]: [Rgb; 2]) -> Cuadro {
        self.analizar(m, ritmo, dt);
        self.giro += dt * (1.2 + 2.0 * self.graves);
        let deja = match visual {
            0 => 0.0,
            1 => (-dt * 7.0).exp(),
            _ => (-dt * 11.0).exp(),
        };
        self.lienzo.iter_mut().for_each(|p| *p = por(*p, deja));
        match visual {
            0 => self.pinta_barras(n1, n2),
            1 => self.pinta_onda(m, n1, n2),
            _ => self.pinta_estrellas(dt, n1, n2),
        }
        // Las estrellas van alrededor de la carátula; en las otras, a un lado.
        let (cx, cy) = if visual == 2 { (W as i32 / 2, H as i32 / 2) } else { (52, if visual == 0 { 62 } else { 90 }) };
        self.pinta_caratula(cx, cy, n1, n2);
        let rgba = self.lienzo.iter().flat_map(|p| {
            let [r, g, b] = p.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8);
            [r, g, b, 255]
        });
        Cuadro { t: 0.0, ancho: W as u32, alto: H as u32, rgba: rgba.collect() }
    }

    fn pinta_barras(&mut self, n1: Rgb, n2: Rgb) {
        let suelo = 132;
        // Horizonte con su cuadrícula, que se acerca al ritmo del casete.
        for i in 0..8 {
            let k = ((i as f32 + (self.giro * 0.9).fract()) / 8.0).powi(2);
            self.caja(0, suelo + 2 + (k * 46.0) as i32, W as i32, 1, por(n2, 0.10 + 0.35 * k));
        }
        for i in -9..=9 {
            let x = W as f32 * 0.5;
            self.linea((x + i as f32 * 14.0, suelo as f32 + 2.0), (x + i as f32 * 44.0, H as f32), por(n2, 0.28));
        }
        self.caja(0, suelo, W as i32, 1, n1);
        for b in 0..BANDAS {
            let x = 100 + b as i32 * 6 + b as i32 / 4 * 2;
            let alto = (self.barras[b] * 27.0) as i32;
            for s in 0..alto {
                let k = s as f32 / 27.0;
                let c = if k > 0.82 { [1.0, 1.0, 1.0] } else { mezcla(n2, n1, (k * 1.5).min(1.0)) };
                self.caja(x, suelo - 4 - s * 4, 5, 3, c);
                // Reflejo en el suelo.
                if s < 9 {
                    self.caja(x, suelo + 3 + s * 4, 5, 3, por(c, 0.30 * (1.0 - s as f32 / 9.0)));
                }
            }
            let y = suelo - 3 - (self.picos[b] * 27.0) as i32 * 4;
            self.caja(x, y.min(suelo - 3), 5, 1, [1.0, 1.0, 1.0]);
        }
    }

    fn pinta_onda(&mut self, m: &[f32], n1: Rgb, n2: Rgb) {
        for x in (8..W as i32).step_by(38) {
            self.linea((x as f32, 0.0), (x as f32, H as f32), por(n2, 0.16));
        }
        for y in (14..H as i32).step_by(38) {
            self.linea((0.0, y as f32), (W as f32, y as f32), por(n2, 0.16));
        }
        if m.len() < TRAMO {
            return;
        }
        // Empezar siempre en una subida por cero deja la onda quieta.
        let ini = (1..TRAMO / 2).find(|&i| m[i - 1] <= 0.0 && m[i] > 0.0).unwrap_or(0);
        let pico = m.iter().fold(0.05f32, |a, x| a.max(x.abs()));
        let n = TRAMO / 2;
        let y = |i: usize| 90.0 - m[ini + i * (n - 1) / (W - 1)] / pico * (28.0 + 46.0 * self.graves.max(0.35));
        let puntos: Vec<f32> = (0..W).map(y).collect();
        for x in 1..W {
            let (a, b) = ((x as f32 - 1.0, puntos[x - 1]), (x as f32, puntos[x]));
            for (d, c) in [(-1.0, por(n1, 0.45)), (1.0, por(n1, 0.45)), (0.0, mezcla(n1, [1.0; 3], 0.55))] {
                self.linea((a.0, a.1 + d), (b.0, b.1 + d), c);
            }
        }
    }

    fn pinta_estrellas(&mut self, dt: f32, n1: Rgb, n2: Rgb) {
        let (cx, cy) = (W as f32 * 0.5, H as f32 * 0.5);
        let v = dt * (0.12 + 0.9 * self.graves);
        for i in 0..self.estrellas.len() {
            let [x, y, z] = self.estrellas[i];
            let z2 = z - v;
            if z2 <= 0.03 {
                self.estrellas[i] = [self.uno() * 2.0 - 1.0, self.uno() * 2.0 - 1.0, 1.0];
                continue;
            }
            self.estrellas[i][2] = z2;
            let p = |z: f32| (cx + x / z * 60.0, cy + y / z * 60.0);
            self.linea(p(z), p(z2), mezcla(n2, [1.0; 3], 1.0 - z2));
        }
        // Corona de barras alrededor de la carátula, simétrica.
        for i in 0..BANDAS * 2 {
            let b = if i < BANDAS { i } else { BANDAS * 2 - 1 - i };
            let (s, c) = (PI * 0.5 + (i as f32 + 0.5) / (BANDAS * 2) as f32 * TAU).sin_cos();
            let (r0, r1) = (55.0, 56.0 + self.barras[b] * 32.0);
            for d in [-0.7, 0.7] {
                let o = (cx - s * d, cy + c * d);
                self.linea((o.0 + c * r0, o.1 + s * r0), (o.0 + c * r1, o.1 + s * r1), mezcla(n2, n1, self.barras[b]));
            }
        }
    }

    fn pinta_caratula(&mut self, cx: i32, cy: i32, n1: Rgb, n2: Rgb) {
        let late = (self.graves * 3.0) as i32;
        if let Some(q) = self.caratula.take() {
            let (w, h) = (q.ancho as i32, q.alto as i32);
            let (x0, y0) = (cx - w / 2, cy - h / 2);
            self.caja(x0 - 3 - late, y0 - 3 - late, w + 6 + late * 2, h + 6 + late * 2, n1);
            self.caja(x0 - 1, y0 - 1, w + 2, h + 2, [0.0; 3]);
            for (i, p) in q.rgba.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i as i32 % w, i as i32 / w);
                self.caja(x0 + x, y0 + y, 1, 1, [p[0], p[1], p[2]].map(|v| v as f32 / 255.0));
            }
            self.caratula = Some(q);
            return;
        }
        // Sin carátula, un casete con las bobinas girando.
        let (x, y) = (cx - 38, cy - 25);
        self.caja(x - late, y - late, 76 + late * 2, 50 + late * 2, n1);
        self.caja(x + 2, y + 2, 72, 46, [0.05, 0.05, 0.09]);
        self.caja(x + 7, y + 6, 62, 26, mezcla(n2, [1.0; 3], 0.75));
        self.caja(x + 7, y + 9, 62, 3, n1);
        self.caja(x + 14, y + 15, 48, 14, [0.03, 0.03, 0.06]);
        self.caja(x + 18, y + 40, 40, 8, por(n1, 0.6));
        for c in [x + 23, x + 53] {
            let (px, py) = (c as f32, y as f32 + 22.0);
            for i in 0..6 {
                let (s, k) = (self.giro + i as f32 * TAU / 6.0).sin_cos();
                self.linea((px + k * 2.0, py + s * 2.0), (px + k * 5.0, py + s * 5.0), [1.0; 3]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tono(hz: f32, vol: f32) -> Vec<f32> {
        (0..TRAMO).map(|i| (i as f32 / 44_100.0 * hz * TAU).sin() * vol).collect()
    }

    #[test]
    fn cada_nota_en_su_barra() {
        for (hz, vol) in [(60.0, 0.8), (440.0, 0.5), (440.0, 0.02), (9000.0, 0.3)] {
            let mut v = Visor::nuevo();
            for _ in 0..40 {
                v.analizar(&tono(hz, vol), 44_100.0, 1.0 / 60.0);
            }
            let alta = (0..BANDAS).max_by(|&a, &b| v.barras[a].total_cmp(&v.barras[b])).unwrap();
            let toca = (hz / 45.0f32).ln() / (13_000.0f32 / 45.0).ln() * BANDAS as f32;
            assert!((alta as f32 - toca).abs() < 2.5, "{hz} Hz en la barra {alta}, tocaba {toca:.1}");
            assert!(v.barras[alta] > 0.8, "aun floja, llena: {}", v.barras[alta]);
        }
    }

    #[test]
    fn late_con_los_golpes_y_se_calla_con_el_silencio() {
        let mut v = Visor::nuevo();
        let mut fuerza = vec![];
        for i in 0..240 {
            let m = if i % 30 < 5 { tono(70.0, 0.8) } else { tono(3000.0, 0.05) };
            for visual in 0..VISUALES.len() {
                let q = v.dibujar(&m, 44_100.0, 1.0 / 180.0, visual, [[0.1, 0.8, 1.0], [0.1, 0.3, 1.0]]);
                assert_eq!(q.rgba.len(), W * H * 4);
            }
            fuerza.push(v.graves);
        }
        let (golpe, hueco) = (fuerza[214], fuerza[239]);
        assert!(golpe > hueco * 1.8, "golpe {golpe} hueco {hueco}");
        for _ in 0..400 {
            v.dibujar(&[], 44_100.0, 1.0 / 60.0, 0, [[1.0; 3]; 2]);
        }
        assert!(v.graves < 0.01 && v.agudos < 0.01);
    }
}
