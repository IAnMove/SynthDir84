//! Un directorio convertido en ciudad.

use crate::escaner::{padre, Entrada, Foto};
use crate::letras::mostrable;
use crate::plano::{trazar, Geo, Plano, PASO};
use crate::tema::dimension;
use crate::vuelo::Pose;
use macroquad::math::{vec2, vec3, Vec3};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estado {
    Normal,
    Bloqueada,
    Enlace,
    Central,
}

/// Lo que está elegido (o bajo el ratón): índices dentro de `Ciudad::torres`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sel {
    Nada,
    Torre(usize),
    Ventana(usize, usize),
}

impl Sel {
    pub fn torre(self) -> Option<usize> {
        match self {
            Sel::Nada => None,
            Sel::Torre(t) | Sel::Ventana(t, _) => Some(t),
        }
    }
}

pub struct Torre {
    pub ruta: PathBuf,
    pub nombre: String,
    pub entradas: Vec<Entrada>,
    pub total: usize,
    pub estado: Estado,
    pub geo: Geo,
    /// Posición de su primera ventana en la textura de paneles.
    pub inicio: usize,
}

pub struct Ciudad {
    pub ruta: PathBuf,
    /// La 0 es el propio directorio; el resto, sus subdirectorios.
    pub torres: Vec<Torre>,
    pub plano: Plano,
    pub recortada: bool,
    /// En qué dimensión está (ver tema.rs).
    pub dim: usize,
    /// El directorio `..`. La raíz no tiene.
    pub hoyo: Option<Hoyo>,
    ahora: SystemTime,
}

/// Agujero negro que flota sobre el horizonte y lleva al directorio padre.
#[derive(Clone, Debug)]
pub struct Hoyo {
    pub pos: Vec3,
    pub radio: f32,
    pub nombre: String,
}

pub fn nombre_de(ruta: &Path) -> String {
    let n = ruta.file_name().unwrap_or(ruta.as_os_str());
    let s = mostrable(&n.to_string_lossy());
    if s.is_empty() { crate::idioma::tr("mundo.mi_pc").into() } else { s }
}

impl Ciudad {
    pub fn nueva(f: Foto) -> Ciudad {
        let ventanas: Vec<usize> = f.dirs.iter().map(|d| d.entradas.len()).collect();
        let plano = trazar(f.archivos.len(), &ventanas);
        let mut torres = vec![Torre {
            nombre: nombre_de(&f.ruta),
            ruta: f.ruta.clone(),
            total: f.archivos.len(),
            entradas: f.archivos,
            estado: Estado::Central,
            geo: plano.central,
            inicio: 0,
        }];
        let mut inicio = plano.central.huecos();
        for (d, geo) in f.dirs.into_iter().zip(&plano.torres) {
            torres.push(Torre {
                nombre: mostrable(&d.nombre.to_string_lossy()),
                ruta: d.ruta,
                total: d.total,
                entradas: d.entradas,
                estado: match (d.bloqueado, d.enlace) {
                    (true, _) => Estado::Bloqueada,
                    (_, true) => Estado::Enlace,
                    _ => Estado::Normal,
                },
                geo: *geo,
                inicio,
            });
            inicio += geo.huecos();
        }
        let mut c = Ciudad {
            dim: dimension(&f.ruta),
            ruta: f.ruta,
            torres,
            plano,
            recortada: f.recortado,
            hoyo: None,
            ahora: SystemTime::now(),
        };
        c.hoyo = padre(&c.ruta).map(|p| {
            // Colocado para la foto: arriba a la izquierda de la panorámica,
            // siempre por detrás del último edificio.
            let vista = c.panoramica();
            let lejos = vista.pos.length() + (c.plano.r as f32 + 1.0) * PASO * 1.5 + 90.0;
            let d = Pose { yaw: vista.yaw - 0.20, pitch: (vista.pitch + 0.23).max(0.10), ..vista };
            Hoyo { pos: vista.pos + d.frente() * lejos, radio: lejos * 0.075, nombre: nombre_de(&p) }
        });
        c
    }

    /// ¿Apunta este rayo al agujero? Los edificios de delante lo tapan.
    pub fn apunta_al_hoyo(&self, o: Vec3, d: Vec3) -> bool {
        self.hoyo.as_ref().is_some_and(|h| {
            let v = h.pos - o;
            let a = v.dot(d);
            // El disco brillante también cuenta, no solo lo negro.
            a > 0.0 && (v - d * a).length() < h.radio * 1.9
        }) && self.apuntar(o, d) == Sel::Nada
    }

    /// Lo tocado hace poco brilla más. 0..=15.
    pub fn brillo(&self, n: usize, e: &Entrada) -> u8 {
        match e.mtime.map(|m| self.ahora.duration_since(m).unwrap_or_default()) {
            Some(d) => {
                let dias = d.as_secs_f32() / 86_400.0;
                (15.0 - (dias + 1.0).log2() * 1.1).clamp(3.0, 15.0) as u8
            }
            None => 3 + ((n as u32).wrapping_mul(2654435761) >> 28) as u8 * 3 / 4,
        }
    }

    pub fn ruta_de(&self, s: Sel) -> Option<PathBuf> {
        match s {
            Sel::Nada => None,
            Sel::Torre(t) => Some(self.torres[t].ruta.clone()),
            Sel::Ventana(t, i) => {
                Some(self.torres[t].ruta.join(&self.torres[t].entradas[i].nombre))
            }
        }
    }

    pub fn entrada(&self, s: Sel) -> Option<&Entrada> {
        match s {
            Sel::Ventana(t, i) => self.torres[t].entradas.get(i),
            _ => None,
        }
    }

    /// Busca una ruta entre lo que se ve desde esta ciudad.
    pub fn localizar(&self, ruta: &Path) -> Sel {
        if let Some(t) = self.torres.iter().position(|t| t.ruta == ruta) {
            return Sel::Torre(t);
        }
        let (Some(p), Some(n)) = (ruta.parent(), ruta.file_name()) else { return Sel::Nada };
        for (t, torre) in self.torres.iter().enumerate() {
            if torre.ruta == p {
                if let Some(i) = torre.entradas.iter().position(|e| e.nombre == n) {
                    return Sel::Ventana(t, i);
                }
            }
        }
        Sel::Nada
    }

    /// Torre por la que hay que entrar para acercarse a `ruta`.
    pub fn puerta_hacia(&self, ruta: &Path) -> Option<usize> {
        (1..self.torres.len()).find(|&t| ruta.starts_with(&self.torres[t].ruta))
    }

    /// Qué hay en la dirección de un rayo.
    pub fn apuntar(&self, o: Vec3, d: Vec3) -> Sel {
        let mut mejor = (f32::MAX, Sel::Nada);
        for (n, t) in self.torres.iter().enumerate() {
            if let Some((dist, v)) = t.geo.rayo(o, d) {
                if dist < mejor.0 {
                    let s = match v {
                        Some(i) if i < t.entradas.len() => Sel::Ventana(n, i),
                        _ => Sel::Torre(n),
                    };
                    mejor = (dist, s);
                }
            }
        }
        mejor.1
    }

    /// Dónde aparcar la cámara para mirar algo.
    pub fn mirador(&self, s: Sel, desde: Vec3) -> Pose {
        match s {
            Sel::Nada => self.panoramica(),
            Sel::Ventana(t, i) => {
                let (c, n) = self.torres[t].geo.ventana(i);
                let d = vec3(n.z, 0.0, -n.x);
                // Descentrado: el panel de datos ocupa la derecha de la pantalla.
                Pose::mirando(c + n * 3.3 + d * 0.1 + Vec3::Y * 0.1, c + d * 0.75 - Vec3::Y * 0.05)
            }
            Sel::Torre(t) => {
                // Desde el cruce más cercano, a la altura del cartel.
                let g = &self.torres[t].geo;
                let m = if t == 0 { self.plano.k as f32 + 0.5 } else { 0.5 } * PASO;
                let c = g.centro;
                let hacia = vec2(desde.x, desde.z) - c;
                let e = c + vec2(m.copysign(hacia.x), m.copysign(hacia.y));
                let y = g.alto + 1.5 + 0.12 * m;
                let ojo = vec3(e.x, y, e.y);
                let mira = g.centro3(g.alto - 1.5 - 0.1 * m);
                // Un poco a la izquierda, por el panel de datos.
                let lado = (mira - ojo).cross(Vec3::Y).normalize_or_zero();
                Pose::mirando(ojo, mira + lado * m * 0.28)
            }
        }
    }

    pub fn panoramica(&self) -> Pose {
        let radio = ((self.plano.r as f32 + 0.5) * PASO).min(110.0);
        let y = (11.0 + radio * 0.34).max((self.plano.alto_max * 0.7).min(52.0));
        // Ante un rascacielos, unos pasos atrás para que quepa con su cielo.
        let radio = radio.max(self.plano.alto_max.min(75.0) * 1.1);
        Pose::mirando(
            vec3(radio * 0.35, y, radio + 16.0),
            vec3(0.0, self.plano.alto_max.min(62.0) * 0.5, 0.0),
        )
    }

    pub fn llegada(&self) -> Pose {
        let p = self.panoramica();
        let pos = p.pos * vec3(2.2, 1.9, 1.9) + vec3(0.0, 25.0, 60.0);
        Pose::mirando(pos, vec3(0.0, 0.0, 0.0))
    }

    /// Que nadie se cuele dentro de un edificio volando a mano.
    pub fn expulsar(&self, mut p: Vec3) -> Vec3 {
        const AIRE: f32 = 0.7;
        p.y = p.y.max(0.7);
        for t in &self.torres {
            let m = t.geo.ancho * 0.5 + AIRE;
            let d = vec2(p.x, p.z) - t.geo.centro;
            let techo = t.geo.alto + AIRE;
            if d.x.abs() < m && d.y.abs() < m && p.y < techo {
                let (sx, sz, sy) = (m - d.x.abs(), m - d.y.abs(), techo - p.y);
                if sy < sx && sy < sz {
                    p.y = techo;
                } else if sx < sz {
                    p.x = t.geo.centro.x + m.copysign(d.x);
                } else {
                    p.z = t.geo.centro.y + m.copysign(d.y);
                }
            }
        }
        p
    }
}
