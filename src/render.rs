//! Todo lo que toca la GPU: mallas, materiales y la cadena de efectos
//! escena 3D -> halo -> rótulos -> tubo de rayos catódicos.

use crate::cinta::Cuadro;
use crate::cine::Proyeccion;
use crate::ciudad::{Ciudad, Estado, Sel};
use crate::letras::{recortar, Letras, AVANCE};
use crate::plano::{cara, CABECERA, MARGEN, PASO, VENTANA};
use crate::tema::{Rgb, Tema};
use crate::vuelo::Pose;
use macroquad::miniquad::{
    BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, UniformDesc,
    UniformType,
};
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

/// Capacidad de cada llamada de dibujo (ver `Conf` en main.rs).
pub const VERTICES: usize = 12_000;
pub const INDICES: usize = 18_000;
const CUADROS: usize = VERTICES / 4 - 8;
const PANEL_ANCHO: usize = 1024;
pub const CURVATURA: f32 = 0.022;

/// Cámara tal y como se pinta este fotograma.
#[derive(Clone, Copy)]
pub struct Ojo {
    pub pose: Pose,
    pub alabeo: f32,
    /// Campo de visión vertical en radianes.
    pub fov: f32,
}

impl Ojo {
    /// (frente, derecha, arriba) con el alabeo aplicado.
    pub fn ejes(&self) -> (Vec3, Vec3, Vec3) {
        let f = self.pose.frente();
        let d = self.pose.derecha();
        let a = d.cross(f);
        let (s, c) = self.alabeo.sin_cos();
        (f, d * c + a * s, a * c - d * s)
    }

    /// Rayo que sale por un punto de la pantalla (0..1, y hacia abajo).
    pub fn rayo(&self, p: Vec2, aspecto: f32) -> Vec3 {
        let (f, d, a) = self.ejes();
        let t = (self.fov * 0.5).tan();
        let q = p * 2.0 - 1.0;
        (f + d * (q.x * t * aspecto) - a * (q.y * t)).normalize()
    }

    /// Lo contrario: en qué punto de la pantalla (0..1, y hacia arriba) cae
    /// algo y a qué distancia. None si queda a la espalda.
    pub fn proyectar(&self, p: Vec3, aspecto: f32) -> Option<(Vec2, f32)> {
        let (f, d, a) = self.ejes();
        let v = p - self.pose.pos;
        let z = v.dot(f);
        let t = (self.fov * 0.5).tan() * z;
        (z > 0.1).then(|| (vec2(v.dot(d) / (t * aspecto), v.dot(a) / t) * 0.5 + 0.5, z))
    }
}

/// Misma deformación que aplica crt.frag, para que el ratón apunte bien.
pub fn curvar(p: Vec2, crt: bool) -> Vec2 {
    if !crt {
        return p;
    }
    let c = p * 2.0 - 1.0;
    let c = c * (Vec2::ONE + CURVATURA * vec2(c.y * c.y, c.x * c.x));
    c * 0.5 + 0.5
}

pub struct Efectos {
    pub tiempo: f32,
    pub interferencia: f32,
    pub fogonazo: f32,
    pub crt: bool,
}

/// Todo lo que hace falta para pintar una ciudad.
pub struct Plato<'a> {
    pub ciudad: Option<&'a Ciudad>,
    pub ojo: Ojo,
    pub sel: Sel,
    pub encima: Sel,
    pub en_hoyo: bool,
    pub tema: Tema,
    pub tunel: bool,
    /// Cuánto se ha tragado ya el agujero negro (0..1).
    pub tragado: f32,
    /// Cuánto se han levantado ya los edificios (0..1).
    pub nace: f32,
    /// La pantalla gigante y su acabado.
    pub cine: Option<(&'a Proyeccion, usize)>,
}

/// Cómo se funden dos platos durante un salto.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    Portal,
    Tragar,
    Salir,
}

pub struct Costura {
    pub modo: Modo,
    /// Centro en pantalla (0..1, y hacia arriba) y radio en alturas de pantalla.
    pub centro: Vec2,
    pub radio: f32,
    pub avance: f32,
}

struct Lienzos {
    tam: (u32, u32),
    escena: RenderTarget,
    /// Segunda ciudad y mezcla de ambas: solo existen si ha hecho falta.
    otra: Option<RenderTarget>,
    mezcla: Option<RenderTarget>,
    halo_a: RenderTarget,
    halo_b: RenderTarget,
    rotulos: RenderTarget,
}

/// Una ciudad ya subida a la GPU.
struct Obra {
    panel: Texture2D,
    panel_dim: Vec2,
    mallas: Vec<Mesh>,
}

pub struct Render {
    edificio: Material,
    suelo: Material,
    letra: Material,
    cielo: Material,
    halo: Material,
    costura: Material,
    cine: Material,
    foto: Texture2D,
    crt: Material,
    lienzos: Lienzos,
    pub letras: Letras,
    obra: Obra,
    /// La ciudad que se queda atrás mientras se abre un portal.
    vieja: Option<Obra>,
}

fn material(vertex: &str, fragment: &str, pp: PipelineParams, unif: &[&str], tex: &[&str]) -> Material {
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            pipeline_params: pp,
            uniforms: unif.iter().map(|u| UniformDesc::new(u, UniformType::Float4)).collect(),
            textures: tex.iter().map(|t| t.to_string()).collect(),
        },
    )
    .unwrap_or_else(|e| panic!("shader: {e}"))
}

fn lienzo(w: u32, h: u32, sample_count: i32, depth: bool) -> RenderTarget {
    let r = render_target_ex(w.max(1), h.max(1), RenderTargetParams { sample_count, depth });
    r.texture.set_filter(FilterMode::Linear);
    r
}

fn lienzos(w: u32, h: u32) -> Lienzos {
    let rt = lienzo;
    Lienzos {
        otra: None,
        mezcla: None,
        tam: (w, h),
        escena: rt(w, h, 4, true),
        halo_a: rt(w / 4, h / 4, 1, false),
        halo_b: rt(w / 4, h / 4, 1, false),
        rotulos: rt(w, h, 1, false),
    }
}

fn v4(c: Rgb, w: f32) -> Vec4 {
    vec4(c[0], c[1], c[2], w)
}

fn usar(m: &Material, unif: &[(&str, Vec4)]) {
    for (n, v) in unif {
        m.set_uniform(n, *v);
    }
    gl_use_material(m);
}

/// Rectángulo a pantalla completa en coordenadas de recorte.
fn pantalla(textura: Option<Texture2D>) {
    let v = |x: f32, y: f32| Vertex::new(x, y, 0.0, x * 0.5 + 0.5, y * 0.5 + 0.5, WHITE);
    draw_mesh(&Mesh {
        vertices: vec![v(-1., -1.), v(1., -1.), v(1., 1.), v(-1., 1.)],
        indices: vec![0, 1, 2, 0, 2, 3],
        texture: textura,
    });
}

/// Parte una sopa de cuadriláteros en mallas que quepan en una llamada.
fn trocear(verts: &[Vertex], textura: Option<&Texture2D>) -> Vec<Mesh> {
    verts
        .chunks(CUADROS * 4)
        .map(|v| Mesh {
            vertices: v.to_vec(),
            indices: (0..v.len() as u16 / 4)
                .flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i))
                .collect(),
            texture: textura.cloned(),
        })
        .collect()
}

impl Render {
    pub fn nuevo() -> Render {
        let mundo = include_str!("shaders/mundo.vert");
        let plana = include_str!("shaders/pantalla.vert");
        let mezcla = Some(BlendState::new(
            Equation::Add,
            BlendFactor::Value(BlendValue::SourceAlpha),
            BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
        ));
        let solido = PipelineParams {
            depth_test: Comparison::LessOrEqual,
            depth_write: true,
            ..Default::default()
        };
        let cristal = PipelineParams { color_blend: mezcla, ..solido };
        let nada = PipelineParams::default();
        Render {
            edificio: material(
                mundo,
                include_str!("shaders/edificio.frag"),
                solido,
                &["Varios", "Hoyo", "Nace", "PanelDim", "Ojo", "Niebla", "Sel"],
                &["Panel"],
            ),
            suelo: material(
                mundo,
                include_str!("shaders/suelo.frag"),
                cristal,
                &["Varios", "Hoyo", "Nace", "Ojo", "Niebla", "Neon1", "Neon2", "Dim"],
                &[],
            ),
            letra: material(
                mundo,
                include_str!("shaders/letras.frag"),
                // Con depth_write a false, miniquad apaga también la prueba de
                // profundidad y los rótulos se verían a través de las torres.
                cristal,
                &["Varios", "Hoyo", "Nace", "Ojo", "Niebla"],
                &[],
            ),
            cielo: material(
                plana,
                include_str!("shaders/cielo.frag"),
                nada,
                &["Frente", "Derecha", "Arriba", "Niebla", "Neon1", "Neon2", "Hoyo", "Dim"],
                &[],
            ),
            cine: material(
                mundo,
                include_str!("shaders/cine.frag"),
                solido,
                &["Varios", "Hoyo", "Nace", "Cine", "Medida", "Ojo", "Niebla", "Neon1", "Neon2"],
                &["Foto"],
            ),
            foto: Texture2D::from_rgba8(1, 1, &[0, 0, 0, 255]),
            costura: material(
                plana,
                include_str!("shaders/costura.frag"),
                nada,
                &["Boca", "Modo", "Neon1", "Neon2"],
                &["Fuera", "Dentro"],
            ),
            halo: material(plana, include_str!("shaders/halo.frag"), nada, &["Paso"], &[]),
            crt: material(
                plana,
                include_str!("shaders/crt.frag"),
                nada,
                &["Pantalla", "Efecto", "Tinte"],
                &["Escena", "Halo", "Rotulos"],
            ),
            lienzos: lienzos(screen_width() as u32, screen_height() as u32),
            letras: Letras::nuevas(),
            obra: Obra { panel: Texture2D::from_rgba8(1, 1, &[0; 4]), panel_dim: Vec2::ONE, mallas: vec![] },
            vieja: None,
        }
    }

    /// Sube a la GPU una ciudad recién levantada. Con `relevo`, la anterior se
    /// conserva para seguir viéndola al otro lado del portal.
    pub fn construir(&mut self, c: &Ciudad, tema: &Tema, relevo: bool) {
        // Un texel por ventana: color del tipo y, en alfa, clase*16 + brillo.
        let total = c.torres.last().map_or(0, |t| t.inicio + t.geo.huecos());
        let filas = total.div_ceil(PANEL_ANCHO).max(1);
        let mut px = vec![0u8; PANEL_ANCHO * filas * 4];
        for t in &c.torres {
            for (i, e) in t.entradas.iter().enumerate() {
                let o = (t.inicio + i) * 4;
                px[o..o + 3].copy_from_slice(&e.clase.color());
                px[o + 3] = e.clase.id() * 16 + c.brillo(t.inicio + i, e);
            }
        }
        let panel = Texture2D::from_rgba8(PANEL_ANCHO as u16, filas as u16, &px);
        panel.set_filter(FilterMode::Nearest);

        let mut verts = Vec::with_capacity(c.torres.len() * 20);
        for (n, t) in c.torres.iter().enumerate() {
            let g = &t.geo;
            let azar = (n as u32).wrapping_mul(2654435761) >> 24;
            let (tono, estado) = match t.estado {
                Estado::Bloqueada => ([1.0, 0.12, 0.10], 1.0),
                Estado::Enlace => ([0.75, 0.75, 1.0], 2.0),
                Estado::Central => (tema.neon1, 3.0),
                Estado::Normal if azar.is_multiple_of(3) => (tema.neon1b, 0.0),
                Estado::Normal => (tema.neon1, 0.0),
            };
            let col = [tono[0], tono[1], tono[2], azar as f32 / 255.0].map(|x| (x * 255.0) as u8);
            let mut cuadro = |p: Vec3, d: Vec3, a: Vec3, w: f32, h: f32, cara: usize| {
                for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                    let mut x = Vertex::new2(p + d * (u * w) + a * (v * h), vec2(u * w, v * h), WHITE);
                    x.color = col;
                    x.normal = vec4(w, h, t.inicio as f32, cara as f32 + 10.0 * estado);
                    verts.push(x);
                }
            };
            for c in 0..4 {
                cuadro(g.esquina(c), cara(c).1, Vec3::Y, g.ancho, g.alto, c);
            }
            let techo = g.esquina(0) + Vec3::Y * g.alto;
            cuadro(techo, Vec3::X, -Vec3::Z, g.ancho, g.ancho, 4);
        }
        let nueva = Obra {
            panel,
            panel_dim: vec2(PANEL_ANCHO as f32, filas as f32),
            mallas: trocear(&verts, None),
        };
        let antes = std::mem::replace(&mut self.obra, nueva);
        self.vieja = relevo.then_some(antes);
    }

    /// Sube el fotograma que toca en la pantalla gigante.
    pub fn fotograma(&mut self, q: &Cuadro) {
        if self.foto.size() == vec2(q.ancho as f32, q.alto as f32) {
            self.foto.update_from_bytes(q.ancho, q.alto, &q.rgba);
        } else {
            self.foto = Texture2D::from_rgba8(q.ancho as u16, q.alto as u16, &q.rgba);
            // El visualizador, en píxeles gordos y sin emborronar.
            self.foto.set_filter(if (q.ancho, q.alto) == crate::visor::TAMANO { FilterMode::Nearest } else { FilterMode::Linear });
        }
    }

    /// Terminado el salto, la ciudad de antes sobra.
    pub fn olvidar_vieja(&mut self) {
        self.vieja = None;
    }

    /// Nombres en cabeceras, azoteas y ventanas cercanas.
    fn rotular(&mut self, c: &Ciudad, ojo: &Ojo, sel: Sel, encima: Sel, en_hoyo: bool) {
        let l = &mut self.letras;
        l.verts.clear();
        let p = ojo.pose.pos;
        let (frente, der, arr) = ojo.ejes();
        if let Some(h) = &c.hoyo {
            // Bajo el agujero, el nombre de adónde lleva. Lo escribimos más
            // cerca de lo que está para que no se lo coma la niebla.
            let v = h.pos - Vec3::Y * h.radio * 2.1 - p;
            let k = (90.0 / v.length()).min(1.0);
            let em = v.length() * k * if en_hoyo { 0.036 } else { 0.028 };
            let tinta = Color::new(1.0, 0.95, 0.85, if en_hoyo { 1.0 } else { 0.85 });
            l.centrado(&format!(".. {}", recortar(&h.nombre, 24)), p + v * k, der, arr, em, tinta);
        }
        for (n, t) in c.torres.iter().enumerate() {
            let g = &t.geo;
            let hasta = g.centro3(p.y.clamp(0.0, g.alto)) - p;
            let lejos = hasta.length() - g.ancho * 0.5;
            let mia = sel.torre() == Some(n) || encima.torre() == Some(n);
            if lejos > 210.0 && !mia {
                continue;
            }
            if hasta.dot(frente) < -g.ancho {
                continue; // a nuestra espalda
            }
            let rojo = t.estado == Estado::Bloqueada;
            let tinta = if rojo { Color::new(1.0, 0.45, 0.4, 1.0) } else { Color::new(0.88, 0.97, 1.0, 1.0) };
            // Rótulo flotante sobre la azotea.
            // Solo de lejos: de cerca ya se lee el cartel de la fachada.
            let techo = g.centro3(g.alto + 1.4);
            let d = (techo - p).length();
            if d > 55.0 {
                let em = (d * 0.028).clamp(1.1, 4.6);
                let a = if mia { 1.0 } else { (1.0 - (d - 120.0) / 90.0).clamp(0.0, 1.0) };
                let a = a * ((d - 55.0) / 12.0).min(1.0);
                if a > 0.02 {
                    let max = if mia { 40 } else { 18 };
                    l.centrado(&recortar(&t.nombre, max), techo, der, arr, em, Color { a, ..tinta });
                }
            }
            for f in 0..4 {
                let (nor, d) = cara(f);
                let esq = g.esquina(f) + nor * 0.05;
                if (p - esq).dot(nor) < 0.1 {
                    continue;
                }
                if lejos < 130.0 {
                    let cabe = g.ancho - 1.0;
                    let largo = t.nombre.chars().count().max(1) as f32;
                    let em = (cabe / (largo * AVANCE)).clamp(1.0, 1.9);
                    let txt = recortar(&t.nombre, (cabe / (em * AVANCE) + 0.01) as usize);
                    let q = esq + d * (g.ancho * 0.5) + Vec3::Y * (g.alto - CABECERA * 0.5 - em * 0.27);
                    l.centrado(&txt, q, d, Vec3::Y, em, tinta);
                }
                if lejos > 24.0 || t.entradas.is_empty() {
                    continue;
                }
                // Solo las ventanas que podrían leerse desde aquí.
                let u = (p - esq).dot(d);
                let v = g.alto - CABECERA - p.y;
                let rango = |x: f32, paso: f32, n: usize| {
                    let a = ((x - 17.0) / paso).floor().max(0.0) as usize;
                    let b = ((x + 17.0) / paso).ceil().max(0.0) as usize;
                    a.min(n)..b.min(n)
                };
                for fila in rango(v, VENTANA.y, g.filas) {
                    for col in rango(u - MARGEN, VENTANA.x, g.cols) {
                        let i = g.indice(f, col, fila);
                        let Some(e) = t.entradas.get(i) else { continue };
                        let (centro, _) = g.ventana(i);
                        let lejos = (centro - p).length();
                        let a = 1.0 - (lejos - 9.0) / 9.0;
                        if a <= 0.02 {
                            continue;
                        }
                        let nombre = crate::letras::mostrable(&e.nombre.to_string_lossy());
                        let [r, gg, b] = e.clase.color().map(|x| x as f32 / 255.0 * 0.45 + 0.55);
                        let color = Color::new(r, gg, b, a.min(1.0));
                        let em = 0.235;
                        let max = (1.72 / (em * AVANCE)) as usize;
                        let o = centro - d * 0.86 + nor * 0.03;
                        let largo = nombre.chars().count();
                        if largo <= max {
                            l.escribir(&nombre, o - Vec3::Y * 0.30, d, Vec3::Y, em, color);
                        } else {
                            let s = recortar(&nombre, max * 2);
                            let uno: String = s.chars().take(max).collect();
                            let dos: String = s.chars().skip(max).collect();
                            l.escribir(&uno, o - Vec3::Y * 0.205, d, Vec3::Y, em, color);
                            l.escribir(&dos, o - Vec3::Y * 0.405, d, Vec3::Y, em, color);
                        }
                    }
                }
            }
        }
    }

    /// Pinta una ciudad. `atras`: es la que se queda al otro lado del portal.
    fn escena(&mut self, pl: &Plato, tiempo: f32, atras: bool, dst: RenderTarget) {
        let (w, h) = (screen_width(), screen_height());
        let ojo = &pl.ojo;
        let (f, d, a) = ojo.ejes();
        let p = ojo.pose.pos;
        let tan = (ojo.fov * 0.5).tan();
        set_camera(&Camera3D {
            position: p,
            target: p + f,
            up: a,
            fovy: ojo.fov,
            z_near: 0.15,
            z_far: 2500.0,
            render_target: Some(dst),
            ..Default::default()
        });
        clear_background(BLACK);

        let tema = &pl.tema;
        let niebla = v4(tema.niebla, 1.0 / 190.0);
        let (n1, n2) = (v4(tema.neon1, 1.0), v4(tema.neon2, 1.0));
        let dim = vec4(tema.cielo, tema.suelo, 0.0, 0.0);
        let c = pl.ciudad.filter(|_| !pl.tunel);
        let hoyo = c.and_then(|c| c.hoyo.as_ref());
        let cielo_hoyo = hoyo.map_or(Vec4::ZERO, |x| {
            let v = x.pos - p;
            // Engorda según traga y también al apuntarle.
            let k = 1.0 + pl.tragado * 1.2 + if pl.en_hoyo { 0.10 + 0.04 * (tiempo * 5.0).sin() } else { 0.0 };
            v.normalize().extend(x.radio * k / v.length())
        });
        usar(
            &self.cielo,
            &[
                ("Frente", f.extend(tiempo)),
                ("Derecha", (d * tan * w / h).extend(pl.tunel as u8 as f32)),
                ("Arriba", (a * tan).extend(tema.sol as u8 as f32)),
                ("Niebla", niebla),
                ("Neon1", n1),
                ("Neon2", n2),
                ("Hoyo", cielo_hoyo),
                ("Dim", dim),
            ],
        );
        pantalla(None);

        let Some(c) = c else { return };
        let o = p.extend(tiempo);
        let pixel = 2.0 * tan / h;
        let radio = (c.plano.r as f32 + 1.0) * PASO;
        // Deformaciones que aplica mundo.vert.
        let traga = hoyo.map_or(Vec4::ZERO, |x| x.pos.extend(pl.tragado));
        let alcance = hoyo.map_or(1.0, |x| x.pos.length() + radio * 1.5);
        let nace = vec4(1.0 / alcance, pl.nace, 1.0 / (radio * 1.42).min(260.0), 0.0);
        let marca = |s: Sel| match s {
            Sel::Nada => (-9.0, -9.0),
            Sel::Torre(t) => (c.torres[t].inicio as f32, -9.0),
            Sel::Ventana(t, i) => (-9.0, (c.torres[t].inicio + i) as f32),
        };
        let (s, e) = (marca(pl.sel), marca(pl.encima));
        let obra = if atras { self.vieja.as_ref().unwrap_or(&self.obra) } else { &self.obra };
        self.edificio.set_texture("Panel", obra.panel.weak_clone());
        let comunes = [
            ("PanelDim", obra.panel_dim.extend(0.0).extend(0.0)),
            ("Hoyo", traga),
            ("Nace", nace),
            ("Ojo", o),
            ("Niebla", niebla),
            ("Sel", vec4(s.0, e.0, s.1, e.1)),
        ];
        // Primero el reflejo (la ciudad boca abajo), luego el suelo de
        // cristal encima y por último la ciudad de verdad.
        let pulso = pl.cine.map_or(Vec2::ZERO, |c| c.0.pulso());
        for espejo in [-1.0, 1.0] {
            usar(&self.edificio, &comunes);
            self.edificio.set_uniform("Varios", vec4(pixel, espejo, pulso.x, pulso.y));
            obra.mallas.iter().for_each(draw_mesh);
            if let Some((p, estilo)) = pl.cine {
                self.cine.set_texture("Foto", self.foto.weak_clone());
                let ap = p.apertura();
                usar(
                    &self.cine,
                    &[
                        ("Varios", vec4(pixel, espejo, 0.0, 0.0)),
                        ("Hoyo", Vec4::ZERO),
                        ("Nace", vec4(0.0, 1.0, 0.0, 0.0)),
                        ("Cine", vec4(estilo as f32, p.nieve, tiempo % 600.0, p.sentido)),
                        ("Medida", vec4(p.medio.x, p.medio.y, ap.x, ap.y)),
                        ("Ojo", o),
                        ("Niebla", niebla),
                        ("Neon1", n1),
                        ("Neon2", n2),
                    ],
                );
                draw_mesh(&Mesh {
                    vertices: p.esquinas().map(|(q, uv)| Vertex::new2(q, uv, WHITE)).to_vec(),
                    indices: vec![0, 1, 2, 0, 2, 3],
                    texture: None,
                });
            }
            if espejo < 0.0 {
                usar(
                    &self.suelo,
                    &[
                        ("Varios", vec4(pixel, 1.0, PASO, radio)),
                        // El suelo no se estira con los edificios: el agujero
                        // lo deforma en su propio shader.
                        ("Hoyo", traga),
                        ("Nace", vec4(0.0, 1.0, 0.0, 0.0)),
                        ("Ojo", o),
                        ("Niebla", niebla),
                        ("Neon1", n1),
                        ("Neon2", n2),
                        ("Dim", dim),
                    ],
                );
                let v = |x: f32, z: f32| Vertex::new(p.x + x * 1800.0, 0.0, p.z + z * 1800.0, 0.0, 0.0, WHITE);
                draw_mesh(&Mesh {
                    vertices: vec![v(-1., -1.), v(1., -1.), v(1., 1.), v(-1., 1.)],
                    indices: vec![0, 1, 2, 0, 2, 3],
                    texture: None,
                });
            }
        }
        self.rotular(c, ojo, pl.sel, pl.encima, pl.en_hoyo);
        usar(
            &self.letra,
            &[
                ("Varios", vec4(pixel, 1.0, 0.0, 0.0)),
                ("Hoyo", traga),
                ("Nace", nace),
                ("Ojo", o),
                ("Niebla", niebla),
            ],
        );
        trocear(&self.letras.verts, Some(&self.letras.textura)).iter().for_each(draw_mesh);
    }

    /// Pinta el mundo (uno o los dos, si estamos saltando) y deja puesta la
    /// cámara de la interfaz para quien venga detrás.
    pub fn pintar(&mut self, pl: &Plato, salto: Option<(&Costura, Option<&Plato>)>, fx: &Efectos) {
        let tam = (screen_width() as u32, screen_height() as u32);
        if tam != self.lienzos.tam {
            self.lienzos = lienzos(tam.0, tam.1);
        }
        let (w, h) = (screen_width(), screen_height());
        let l = self.lienzos.escena.clone();
        self.escena(pl, fx.tiempo, false, l);
        let mut mundo = self.lienzos.escena.texture.weak_clone();
        if let Some((c, vieja)) = salto {
            let mezcla = self.lienzos.mezcla.get_or_insert_with(|| lienzo(tam.0, tam.1, 1, false)).clone();
            if let Some(v) = vieja {
                let otra = self.lienzos.otra.get_or_insert_with(|| lienzo(tam.0, tam.1, 4, true)).clone();
                self.escena(v, fx.tiempo, true, otra.clone());
                self.costura.set_texture("Fuera", otra.texture.weak_clone());
            } else {
                self.costura.set_texture("Fuera", mundo.weak_clone());
            }
            self.costura.set_texture("Dentro", mundo.weak_clone());
            set_camera(&Camera2D { render_target: Some(mezcla.clone()), ..Default::default() });
            usar(
                &self.costura,
                &[
                    ("Boca", vec4(c.centro.x, c.centro.y, c.radio, w / h)),
                    ("Modo", vec4(c.modo as u8 as f32, fx.tiempo, c.avance, 0.0)),
                    ("Neon1", v4(pl.tema.neon1, 1.0)),
                    ("Neon2", v4(pl.tema.neon2, 1.0)),
                ],
            );
            pantalla(None);
            mundo = mezcla.texture.weak_clone();
        }
        self.crt.set_texture("Escena", mundo.weak_clone());

        // Halo de neón: dos pasadas de desenfoque a un cuarto de resolución.
        for (dst, src, paso) in [
            (&self.lienzos.halo_a, &mundo, vec4(4.0 / w, 0.0, 0.30, 0.0)),
            (&self.lienzos.halo_b, &self.lienzos.halo_a.texture, vec4(0.0, 4.0 / h, 0.0, 0.0)),
        ] {
            set_camera(&Camera2D { render_target: Some(dst.clone()), ..Default::default() });
            usar(&self.halo, &[("Paso", paso)]);
            pantalla(Some(src.weak_clone()));
        }

        // Dejamos listo el lienzo de los rótulos para quien dibuje la interfaz.
        gl_use_default_material();
        let s = crate::hud::escala();
        // La interfaz tampoco se libra del agujero: encoge y gira hacia él.
        let (centro, k) = match salto {
            Some((c, _)) if c.modo == Modo::Tragar => (c.centro, (c.avance * 1.5).min(1.0).powi(2)),
            _ => (vec2(0.5, 0.5), 0.0),
        };
        set_camera(&Camera2D {
            target: vec2(w * centro.x, h * (1.0 - centro.y)) / s,
            zoom: vec2(2.0 / w, -2.0 / h) * s * (1.0 - k).max(1e-4),
            offset: centro * 2.0 - 1.0,
            rotation: k * 260.0,
            render_target: Some(self.lienzos.rotulos.clone()),
            ..Default::default()
        });
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    }

    /// Junta las capas y pasa el resultado por el tubo.
    pub fn revelar(&mut self, tema: &Tema, fx: &Efectos) {
        set_default_camera();
        let l = &self.lienzos;
        self.crt.set_texture("Halo", l.halo_b.texture.weak_clone());
        self.crt.set_texture("Rotulos", l.rotulos.texture.weak_clone());
        let curva = if fx.crt { CURVATURA } else { 0.0 };
        usar(
            &self.crt,
            &[
                ("Pantalla", vec4(screen_width(), screen_height(), fx.tiempo, curva)),
                ("Efecto", vec4(fx.interferencia, fx.fogonazo, 0.0, 0.0)),
                ("Tinte", v4(tema.mono.unwrap_or(tema.neon1), tema.mono.is_some() as u8 as f32)),
            ],
        );
        pantalla(None);
        gl_use_default_material();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El rayo del ratón y la cámara que pinta tienen que contar lo mismo.
    #[test]
    fn el_rayo_deshace_la_proyeccion() {
        let aspecto = 16.0 / 9.0;
        for (yaw, pitch, alabeo) in [(0.3, -0.2, 0.0), (2.5, 0.7, 0.2), (-1.9, -1.2, -0.25)] {
            let pos = vec3(4.0, 9.0, -30.0);
            let ojo = Ojo { pose: Pose { pos, yaw, pitch }, alabeo, fov: 1.1 };
            let (f, _, a) = ojo.ejes();
            let m = Mat4::perspective_rh_gl(ojo.fov, aspecto, 0.15, 2500.0)
                * Mat4::look_at_rh(pos, pos + f, a);
            for p in [vec2(0.5, 0.5), vec2(0.1, 0.8), vec2(0.93, 0.07)] {
                let q = m.project_point3(pos + ojo.rayo(p, aspecto) * 25.0);
                assert!((q.x * 0.5 + 0.5 - p.x).abs() < 1e-3, "{q:?} {p:?}");
                assert!((0.5 - q.y * 0.5 - p.y).abs() < 1e-3, "{q:?} {p:?}");
                let (s, z) = ojo.proyectar(pos + ojo.rayo(p, aspecto) * 25.0, aspecto).unwrap();
                assert!((s.x - p.x).abs() < 1e-3 && (1.0 - s.y - p.y).abs() < 1e-3 && z <= 25.001);
            }
        }
    }
}
