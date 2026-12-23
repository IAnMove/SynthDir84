//! Cámara, búsqueda de camino por las calles y piloto automático.

use crate::plano::{Plano, PASO};
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub pos: Vec3,
    /// 0 mira hacia -z; positivo gira a la derecha.
    pub yaw: f32,
    pub pitch: f32,
}

impl Pose {
    pub fn mirando(pos: Vec3, a: Vec3) -> Pose {
        let (yaw, pitch) = angulos(a - pos).unwrap_or((0.0, 0.0));
        Pose { pos, yaw, pitch }
    }
    pub fn frente(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        vec3(sy * cp, sp, -cy * cp)
    }
    pub fn derecha(&self) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        vec3(c, 0.0, s)
    }
}

fn angulos(d: Vec3) -> Option<(f32, f32)> {
    let plano = vec2(d.x, d.z).length();
    (d.length() > 1e-4).then(|| (d.x.atan2(-d.z), d.y.atan2(plano.max(1e-5))))
}

/// Diferencia angular por el lado corto.
pub fn giro(de: f32, a: f32) -> f32 {
    (a - de + PI).rem_euclid(TAU) - PI
}

pub fn suave(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------- calles --

/// Coordenada de la calle `i`: pasa entre las parcelas i e i+1.
fn calle(i: i32) -> f32 {
    (i as f32 + 0.5) * PASO
}

fn calle_cercana(x: f32, r: i32) -> i32 {
    ((x / PASO - 0.5).round() as i32).clamp(-r - 1, r)
}

/// Punto sobre el eje de la calle más cercana, y los cruces que la rodean.
struct Acceso {
    punto: Vec2,
    cruces: Vec<(i32, i32)>,
    /// true si la calle corre a lo largo de x.
    en_x: bool,
}

fn acceso(p: Vec2, plano: &Plano) -> Acceso {
    let (r, k) = (plano.r, plano.k);
    let lim = (calle(-r - 1), calle(r));
    // Si en ese punto la calle la tapa el edificio central, vale la primera
    // que queda libre por ese lado.
    let abierta = |x: f32, otra: f32| {
        let i = calle_cercana(x, r);
        let tapada = i >= -k && i < k && otra.abs() < calle(k) - 0.01;
        match (tapada, x >= 0.0) {
            (false, _) => i,
            (true, true) => k,
            (true, false) => -k - 1,
        }
    };
    let (i, j) = (abierta(p.x, p.y), abierta(p.y, p.x));
    let en_x = (p.y - calle(j)).abs() < (p.x - calle(i)).abs();
    let vecinos = |x: f32| {
        let a = ((x / PASO - 0.5).floor() as i32).clamp(-r - 1, r);
        [a, (a + 1).min(r)]
    };
    if en_x {
        let punto = vec2(p.x.clamp(lim.0, lim.1), calle(j));
        Acceso { punto, cruces: vecinos(punto.x).map(|a| (a, j)).to_vec(), en_x }
    } else {
        let punto = vec2(calle(i), p.y.clamp(lim.0, lim.1));
        Acceso { punto, cruces: vecinos(punto.y).map(|b| (i, b)).to_vec(), en_x }
    }
}

/// Camino por calles despejadas entre dos puntos, con pocos giros.
/// La altura se reparte suavemente a lo largo del recorrido.
pub fn camino(plano: &Plano, de: Vec3, a: Vec3) -> Vec<Vec3> {
    let (s, g) = (acceso(vec2(de.x, de.z), plano), acceso(vec2(a.x, a.z), plano));
    let cruce = |(i, j): (i32, i32)| vec2(calle(i), calle(j));
    let mismo_tramo = s.en_x == g.en_x
        && s.cruces == g.cruces
        && (s.punto.x == g.punto.x || s.punto.y == g.punto.y);

    let mut suelo = vec![s.punto];
    if !mismo_tramo {
        suelo.extend(dijkstra(plano, &s, &g).into_iter().map(cruce));
    }
    suelo.push(g.punto);

    // Altura: la de salida hasta entrar en la calle, la de llegada al salir de ella.
    let largo: f32 = suelo.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut hecho = 0.0;
    let mut puntos = vec![de];
    for (n, p) in suelo.iter().enumerate() {
        if n > 0 {
            hecho += p.distance(suelo[n - 1]);
        }
        let y = de.y + (a.y - de.y) * suave(0.0, 1.0, hecho / largo.max(0.01));
        puntos.push(vec3(p.x, y, p.y));
    }
    puntos.push(a);
    puntos.dedup_by(|x, y| x.distance(*y) < 0.05);
    puntos
}

fn dijkstra(plano: &Plano, s: &Acceso, g: &Acceso) -> Vec<(i32, i32)> {
    const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    const GIRO: i64 = 3000; // girar "cuesta" 30 m: preferimos avenidas largas
    let coste = |a: Vec2, b: Vec2| (a.distance(b) * 100.0) as i64;
    let cruce = |(i, j): (i32, i32)| vec2(calle(i), calle(j));
    let (k, r) = (plano.k, plano.r);
    let dentro = |i: i32| i >= -k && i < k;

    type Paso = ((i32, i32), usize); // cruce y dirección de llegada
    let mut mejor: HashMap<Paso, i64> = HashMap::new();
    let mut previo: HashMap<Paso, Paso> = HashMap::new();
    let mut cola = BinaryHeap::new();
    for &c in &s.cruces {
        let d = cruce(c) - s.punto;
        let dir = match s.en_x {
            true => (d.x < 0.0) as usize,
            false => 2 + (d.y < 0.0) as usize,
        };
        let coste0 = coste(cruce(c), s.punto);
        if mejor.get(&(c, dir)).is_none_or(|&v| coste0 < v) {
            mejor.insert((c, dir), coste0);
            cola.push(Reverse((coste0, c, dir)));
        }
    }
    let mut final_: Option<(i64, Paso)> = None;
    while let Some(Reverse((v, c, dir))) = cola.pop() {
        if final_.is_some_and(|(f, _)| v >= f) {
            break;
        }
        if mejor[&(c, dir)] < v {
            continue;
        }
        if g.cruces.contains(&c) {
            let gira = (dir < 2) != g.en_x;
            let t = v + coste(cruce(c), g.punto) + if gira { GIRO } else { 0 };
            if final_.is_none_or(|(f, _)| t < f) {
                final_ = Some((t, (c, dir)));
            }
        }
        for (nd, (di, dj)) in DIRS.iter().enumerate() {
            let n = (c.0 + di, c.1 + dj);
            if n.0 < -r - 1 || n.0 > r || n.1 < -r - 1 || n.1 > r {
                continue;
            }
            // ¿El tramo atraviesa el edificio central?
            let tapado = if *di != 0 {
                dentro(c.1) && c.0.max(n.0).abs() <= k
            } else {
                dentro(c.0) && c.1.max(n.1).abs() <= k
            };
            if tapado {
                continue;
            }
            let nv = v + (PASO * 100.0) as i64 + if nd != dir { GIRO } else { 0 };
            if mejor.get(&(n, nd)).is_none_or(|&x| nv < x) {
                mejor.insert((n, nd), nv);
                previo.insert((n, nd), (c, dir));
                cola.push(Reverse((nv, n, nd)));
            }
        }
    }
    let mut ruta = vec![];
    let mut actual = final_.map(|f| f.1);
    while let Some(e) = actual {
        ruta.push(e.0);
        actual = previo.get(&e).copied();
    }
    ruta.reverse();
    ruta
}

/// Redondea las esquinas y devuelve muchos puntos seguidos.
fn redondear(p: &[Vec3], radio: f32) -> Vec<Vec3> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut v = vec![p[0]];
    for w in p.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let r1 = radio.min(a.distance(b) * 0.5);
        let r2 = radio.min(b.distance(c) * 0.5);
        let e = b + (a - b).normalize_or_zero() * r1;
        let s = b + (c - b).normalize_or_zero() * r2;
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            v.push(e.lerp(b, t).lerp(b.lerp(s, t), t));
        }
    }
    v.push(*p.last().unwrap());
    v.dedup_by(|x, y| x.distance(*y) < 1e-3);
    v
}

// ------------------------------------------------------ piloto automático --

#[derive(Clone, Debug)]
pub struct Vuelo {
    puntos: Vec<Vec3>,
    acum: Vec<f32>,
    ini: Pose,
    fin: Pose,
    t: f32,
    dur: f32,
    /// Girar hacia el destino desde el principio, por largo que sea el viaje.
    encarado: bool,
}

impl Vuelo {
    /// Vuelo por las calles de la ciudad.
    pub fn por_calles(plano: &Plano, ini: Pose, fin: Pose) -> Vuelo {
        let p = redondear(&camino(plano, ini.pos, fin.pos), 9.0);
        let mut v = Vuelo::recto(ini, fin, 1.0);
        v.trazar(p);
        v.dur = (1.3 + v.largo() / 48.0).clamp(1.3, 6.5);
        v
    }

    pub fn recto(ini: Pose, fin: Pose, dur: f32) -> Vuelo {
        let mut v = Vuelo { puntos: vec![], acum: vec![], ini, fin, t: 0.0, dur, encarado: false };
        v.trazar(vec![ini.pos, fin.pos]);
        v
    }

    pub fn encarado(self) -> Vuelo {
        Vuelo { encarado: true, ..self }
    }

    fn trazar(&mut self, mut p: Vec<Vec3>) {
        // Si ya estábamos allí, el camino se queda en un solo punto.
        if p.len() < 2 {
            p = vec![self.ini.pos, self.fin.pos];
        }
        let mut s = 0.0;
        self.acum = (0..p.len())
            .map(|i| {
                s += if i > 0 { p[i].distance(p[i - 1]) } else { 0.0 };
                s
            })
            .collect();
        self.puntos = p;
    }

    pub fn largo(&self) -> f32 {
        *self.acum.last().unwrap()
    }

    fn en(&self, s: f32) -> Vec3 {
        let i = self.acum.partition_point(|&a| a < s).clamp(1, self.puntos.len() - 1);
        let (a, b) = (self.acum[i - 1], self.acum[i]);
        let t = if b > a { ((s - a) / (b - a)).clamp(0.0, 1.0) } else { 1.0 };
        self.puntos[i - 1].lerp(self.puntos[i], t)
    }

    /// Avanza y devuelve (pose, terminado).
    pub fn avanzar(&mut self, dt: f32) -> (Pose, bool) {
        self.t += dt;
        let u = (self.t / self.dur).min(1.0);
        if u >= 1.0 {
            return (self.fin, true);
        }
        let l = self.largo();
        let s = suave(0.0, 1.0, u) * l;
        let pos = self.en(s);
        let (mut yaw, mut pitch);
        if l < 14.0 || self.encarado {
            // Salto corto: giramos sin apartar la vista.
            let k = suave(0.0, 1.0, u);
            yaw = self.ini.yaw + giro(self.ini.yaw, self.fin.yaw) * k;
            pitch = self.ini.pitch + (self.fin.pitch - self.ini.pitch) * k;
        } else {
            // Vuelo largo: miramos hacia donde vamos y al final, al objetivo.
            let vista = (self.en((s + 9.0).min(l)) - self.en((s - 1.0).max(0.0))) * vec3(1., 0.6, 1.);
            let (ay, ap) = angulos(vista).unwrap_or((self.fin.yaw, self.fin.pitch));
            let k0 = suave(0.0, 0.22, u);
            yaw = self.ini.yaw + giro(self.ini.yaw, ay) * k0;
            pitch = self.ini.pitch + (ap - self.ini.pitch) * k0;
            let k1 = suave(0.62, 0.97, u);
            yaw += giro(yaw, self.fin.yaw) * k1;
            pitch += (self.fin.pitch - pitch) * k1;
        }
        (Pose { pos, yaw, pitch }, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plano::{trazar, Geo};

    fn choca(g: &Geo, p: Vec3) -> bool {
        let m = g.ancho * 0.5 + 0.3;
        (p.x - g.centro.x).abs() < m && (p.z - g.centro.y).abs() < m && p.y < g.alto
    }

    /// Lo importante: de cualquier ventana a cualquier otra sin atravesar nada.
    #[test]
    fn el_piloto_no_choca_con_nada() {
        for (n, hijas) in [(0, vec![]), (30, vec![2880; 30]), (9000, vec![2880; 40])] {
            let p = trazar(n, &hijas);
            let todas: Vec<Geo> = std::iter::once(p.central).chain(p.torres.clone()).collect();
            let mut poses = vec![];
            for g in &todas {
                for c in 0..4 {
                    let (w, nn) = g.ventana(g.indice(c, g.cols - 1, g.filas - 1));
                    poses.push(Pose::mirando(w + nn * 3.4, w));
                }
            }
            for (i, a) in poses.iter().enumerate() {
                for b in poses.iter().skip(i % 3).step_by(3) {
                    let mut v = Vuelo::por_calles(&p, *a, *b);
                    assert!(v.largo().is_finite());
                    loop {
                        let (q, fin) = v.avanzar(0.04);
                        assert!(q.pos.is_finite() && q.yaw.is_finite() && q.pitch.is_finite());
                        for g in &todas {
                            assert!(!choca(g, q.pos), "choque en {:?} con {g:?}", q.pos);
                        }
                        if fin {
                            assert!(q.pos.distance(b.pos) < 1e-3);
                            break;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn se_llega_desde_las_afueras() {
        let p = trazar(40, &[30; 20]);
        let ini = Pose::mirando(vec3(3.0, 60.0, 300.0), Vec3::ZERO);
        let (w, n) = p.torres[11].ventana(0);
        let v = Vuelo::por_calles(&p, ini, Pose::mirando(w + n * 3.4, w));
        assert!(v.largo() < 900.0);
    }

    #[test]
    fn volar_a_donde_ya_estamos_no_rompe_nada() {
        let p = trazar(40, &[30; 20]);
        let aqui = Pose::mirando(vec3(3.0, 60.0, 90.0), Vec3::ZERO);
        let mut v = Vuelo::por_calles(&p, aqui, aqui);
        while !v.avanzar(0.1).1 {}
    }

    #[test]
    fn giro_corto() {
        assert!((giro(3.0, -3.0) - (TAU - 6.0)).abs() < 1e-5);
        assert!(giro(1.0, 1.0).abs() < 1e-5);
    }
}
