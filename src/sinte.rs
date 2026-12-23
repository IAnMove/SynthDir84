//! Sintetizador y compositor. Nada de grabaciones: todo sale de osciladores,
//! filtros y ruido, y cada directorio toca siempre su propia pieza.
//!
//! El estilo lo pone la dimensión (ver `ESTILOS`) y las notas, una semilla que
//! depende de la ruta.

use std::f32::consts::{PI, TAU};

// ------------------------------------------------------------- composición --

struct Azar(u32);

impl Azar {
    fn n(&mut self, max: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as usize % max
    }
    fn si(&mut self, porciento: usize) -> bool {
        self.n(100) < porciento
    }
    fn de<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.n(v.len())]
    }
}

struct Estilo {
    bpm: f32,
    escala: [i32; 7],
    /// Grados de la escala, un acorde cada dos compases.
    acordes: &'static [[usize; 4]],
    bombo: &'static str,
    caja: &'static str,
    platos: &'static str,
    bajo: Bajo,
    arpegio: Arpegio,
    /// Volúmenes: colchón, bajo, arpegio, melodía, batería.
    mezcla: [f32; 5],
    /// Frecuencia de corte del bajo y resonancia (0..1).
    bajo_hz: f32,
    bajo_res: f32,
    eco: f32,
    sala: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Bajo {
    /// Notas largas y hondas.
    Hondo,
    /// Semicorcheas con acentos y deslizamientos, estilo 303.
    Acido,
    /// Corcheas saltando de octava.
    Octavas,
    /// Casi un latido.
    Latido,
}

#[derive(Clone, Copy, PartialEq)]
enum Arpegio {
    /// Notas cortas repetidas, como cuerdas pellizcadas.
    Obstinado,
    /// Gotas sueltas y agudas.
    Lluvia,
    /// Acordes a toda velocidad, como los ordenadores con un solo altavoz.
    Chip,
    Subida,
}

const MENOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const FRIGIO: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const DORICO: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const ARMONICA: [i32; 7] = [0, 2, 3, 5, 7, 8, 11];

const ESTILOS: [Estilo; 6] = [
    // La madriguera: ritmo roto, bajo hondo y código que llueve.
    Estilo {
        bpm: 103.0, escala: MENOR,
        acordes: &[[0, 0, 5, 4], [0, 5, 2, 6], [0, 3, 5, 4]],
        bombo: "X..x..X...X..x..", caja: "....X..x.x..X...", platos: "x.xxx.x.x.xxx.xo",
        bajo: Bajo::Hondo, arpegio: Arpegio::Obstinado,
        mezcla: [0.50, 0.80, 0.42, 0.34, 0.85], bajo_hz: 210.0, bajo_res: 0.35, eco: 0.34, sala: 0.42,
    },
    // Sótano con láser: bombo a negras y línea ácida.
    Estilo {
        bpm: 126.0, escala: FRIGIO,
        acordes: &[[0, 0, 0, 1], [0, 0, 5, 6], [0, 0, 3, 1]],
        bombo: "X...X...X...X...", caja: "....X.......X..x", platos: "..o...o...o.x.o.",
        bajo: Bajo::Acido, arpegio: Arpegio::Lluvia,
        mezcla: [0.26, 0.62, 0.30, 0.20, 0.85], bajo_hz: 380.0, bajo_res: 0.86, eco: 0.40, sala: 0.25,
    },
    // Coches voladores bajo la lluvia: lento, metales y mucha sala.
    Estilo {
        bpm: 74.0, escala: DORICO,
        acordes: &[[0, 3, 5, 4], [0, 2, 6, 3], [5, 6, 0, 0]],
        bombo: "X.........x.....", caja: "........x.......", platos: "....o.......o...",
        bajo: Bajo::Latido, arpegio: Arpegio::Lluvia,
        mezcla: [0.95, 0.58, 0.34, 0.50, 0.42], bajo_hz: 160.0, bajo_res: 0.2, eco: 0.48, sala: 0.75,
    },
    // Presentación de disquete pirata.
    Estilo {
        bpm: 128.0, escala: MENOR,
        acordes: &[[0, 5, 2, 6], [0, 6, 5, 6], [0, 3, 6, 2]],
        bombo: "X...X...X..xX...", caja: "....X.......X...", platos: "x.o.x.o.x.o.xxo.",
        bajo: Bajo::Octavas, arpegio: Arpegio::Chip,
        mezcla: [0.22, 0.55, 0.34, 0.42, 0.75], bajo_hz: 900.0, bajo_res: 0.25, eco: 0.30, sala: 0.15,
    },
    // Autopista de neón de madrugada.
    Estilo {
        bpm: 104.0, escala: MENOR,
        acordes: &[[0, 5, 6, 4], [5, 6, 0, 2], [0, 2, 5, 6]],
        bombo: "X...X...X...X...", caja: "....X.......X...", platos: "x.x.x.x.x.x.x.xo",
        bajo: Bajo::Octavas, arpegio: Arpegio::Subida,
        mezcla: [0.60, 0.70, 0.36, 0.44, 0.80], bajo_hz: 420.0, bajo_res: 0.30, eco: 0.36, sala: 0.50,
    },
    // Máquinas que han decidido por su cuenta: yunques y compás cojo.
    Estilo {
        bpm: 92.0, escala: ARMONICA,
        acordes: &[[0, 0, 5, 4], [0, 1, 0, 4], [0, 5, 3, 4]],
        bombo: "X..X..X...X.X...", caja: "......M.......M.", platos: "o.......o.......",
        bajo: Bajo::Hondo, arpegio: Arpegio::Obstinado,
        mezcla: [0.70, 0.78, 0.26, 0.30, 0.90], bajo_hz: 180.0, bajo_res: 0.45, eco: 0.30, sala: 0.62,
    },
];

/// Qué suena en cada bloque de ocho compases, para que respire.
/// Bits: 1 colchón, 2 bajo, 4 arpegio, 8 melodía, 16 bombo, 32 caja, 64 platos.
const PARTES: [u8; 8] = [
    1 | 4 | 16,
    1 | 2 | 4 | 16 | 64,
    1 | 2 | 4 | 16 | 32 | 64,
    1 | 2 | 4 | 8 | 16 | 32 | 64,
    1 | 4 | 8,
    1 | 2 | 16 | 32 | 64,
    1 | 2 | 4 | 8 | 16 | 32 | 64,
    1 | 2 | 4 | 32,
];

#[derive(Clone, Copy, Default)]
struct Nota {
    /// Grado de la escala; None es silencio.
    grado: Option<i32>,
    acento: bool,
    liga: bool,
    largo: f32,
}

struct Cancion {
    e: &'static Estilo,
    clave: (usize, u32),
    tonica: i32,
    acordes: [usize; 4],
    bajo: [Nota; 16],
    arpegio: [Nota; 16],
    /// Dos frases de cuatro compases.
    melodia: [[Nota; 64]; 2],
}

impl Cancion {
    fn nueva(dim: usize, semilla: u32) -> Cancion {
        let e = &ESTILOS[dim % ESTILOS.len()];
        let mut z = Azar(semilla ^ 0x9E37_79B9 | 1);
        (0..4).for_each(|_| { z.n(2); });
        let nota = |g: i32, acento, liga, largo| Nota { grado: Some(g), acento, liga, largo };
        let mut c = Cancion {
            e,
            clave: (dim, semilla),
            tonica: 33 + z.n(8) as i32, // de la1 a mi2
            acordes: z.de(e.acordes),
            bajo: Default::default(),
            arpegio: Default::default(),
            melodia: [[Nota::default(); 64]; 2],
        };
        match e.bajo {
            Bajo::Hondo => {
                c.bajo[0] = nota(0, true, false, 5.0);
                for p in [6, 10, 11, 14] {
                    if z.si(55) {
                        c.bajo[p] = nota(z.de(&[0, 0, 4, 6, 7]), false, z.si(30), 1.6);
                    }
                }
            }
            Bajo::Acido => {
                for (i, n) in c.bajo.iter_mut().enumerate() {
                    if i == 0 || z.si(76) {
                        let g = if i == 0 { 0 } else { z.de(&[0, 0, 0, 7, 7, 1, 2, 4, 6, -1]) };
                        *n = nota(g, i % 4 == 2 || z.si(22), z.si(28), 0.55);
                    }
                }
            }
            Bajo::Octavas => {
                for (i, n) in c.bajo.iter_mut().enumerate() {
                    if i % 2 == 0 {
                        let sube = i % 4 == 2;
                        let g = if i == 14 && z.si(60) { z.de(&[4, 6, 9]) } else if sube { 7 } else { 0 };
                        *n = nota(g, sube, false, 0.8);
                    }
                }
            }
            Bajo::Latido => {
                c.bajo[0] = nota(0, true, false, 7.0);
                if z.si(70) {
                    c.bajo[10] = nota(z.de(&[0, 4, 7]), false, true, 5.0);
                }
            }
        }
        // El arpegio se escribe en notas del acorde: 0, 1, 2 son las suyas y 3
        // vuelve a empezar una octava más arriba.
        let subida: [i32; 8] = z.de(&[[0, 1, 2, 3, 4, 3, 2, 1], [0, 2, 1, 3, 2, 4, 3, 5], [0, 3, 1, 4, 2, 5, 1, 3]]);
        let obst: [i32; 8] = z.de(&[[0, 0, 2, 0, 1, 0, 2, 3], [0, 3, 0, 2, 0, 1, 0, 2], [3, 0, 2, 0, 3, 1, 0, 0]]);
        for (i, n) in c.arpegio.iter_mut().enumerate() {
            *n = match e.arpegio {
                Arpegio::Obstinado if z.si(88) => nota(obst[i % 8], i % 8 == 0 || z.si(18), false, 0.4),
                Arpegio::Subida => nota(subida[i % 8], i % 4 == 0, false, 0.6),
                Arpegio::Lluvia if z.si(34) => nota(3 + z.n(5) as i32, z.si(30), false, 0.3),
                Arpegio::Chip => nota(0, i % 4 == 0, false, 0.9),
                _ => Nota::default(),
            };
        }
        // Melodía: paso a paso, con saltos contados, y descansa en notas del acorde.
        for frase in 0..2 {
            let mut g = z.de(&[2, 4, 7]);
            let mut p = z.n(3) * 2;
            while p < 60 {
                let largo = z.de(&[2, 2, 3, 4, 4, 6, 8]);
                let fuerte = p.is_multiple_of(8);
                if fuerte {
                    let a = c.acordes[p / 16 % 4 / 2] as i32;
                    g = [a, a + 2, a + 4, a + 7, a - 3].into_iter().min_by_key(|x| (x - g).abs()).unwrap();
                }
                if !z.si(16) {
                    c.melodia[frase][p] = nota(g, fuerte, z.si(35), largo as f32 * 0.9);
                }
                p += largo;
                g = (g + z.de(&[-2, -1, -1, 1, 1, 2, 3])).clamp(-1, 11);
            }
        }
        c
    }

    /// De grado de la escala a semitonos sobre la tónica.
    fn semitono(&self, g: i32) -> f32 {
        (self.e.escala[g.rem_euclid(7) as usize] + 12 * g.div_euclid(7)) as f32
    }

    fn hz(&self, grado: i32, octava: i32) -> f32 {
        440.0 * 2f32.powf(((self.tonica + octava * 12 - 69) as f32 + self.semitono(grado)) / 12.0)
    }

    fn del_acorde(&self, a: i32, n: i32) -> i32 {
        a + [0, 2, 4][n.rem_euclid(3) as usize] + 7 * n.div_euclid(3)
    }
}

// ---------------------------------------------------------- piezas de sonido --

/// Quita el zumbido de los escalones en las ondas con esquinas.
fn pulir(fase: f32, paso: f32) -> f32 {
    if fase < paso {
        let t = fase / paso;
        t + t - t * t - 1.0
    } else if fase > 1.0 - paso {
        let t = (fase - 1.0) / paso;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Default)]
struct Onda(f32);

impl Onda {
    fn avanza(&mut self, paso: f32) -> f32 {
        self.0 = (self.0 + paso).fract();
        self.0
    }
    fn sierra(&mut self, paso: f32) -> f32 {
        let f = self.avanza(paso);
        2.0 * f - 1.0 - pulir(f, paso)
    }
    fn pulso(&mut self, paso: f32, ancho: f32) -> f32 {
        let f = self.avanza(paso);
        let s = if f < ancho { 1.0 } else { -1.0 };
        s + pulir(f, paso) - pulir((f - ancho).rem_euclid(1.0), paso) - (2.0 * ancho - 1.0)
    }
    fn seno(&mut self, paso: f32) -> f32 {
        (self.avanza(paso) * TAU).sin()
    }
}

/// Filtro de estado variable (diseño TPT, estable aunque se mueva deprisa).
#[derive(Clone, Copy, Default)]
struct Filtro(f32, f32);

impl Filtro {
    /// Devuelve (graves, banda, agudos). `res`: 0..1.
    fn pasa(&mut self, x: f32, hz: f32, res: f32, sr: f32) -> (f32, f32, f32) {
        let g = (PI * (hz / sr).clamp(0.0005, 0.45)).tan();
        let k = 2.0 - 1.93 * res;
        let a = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.1;
        let v1 = a * (self.0 + g * v3);
        let v2 = self.1 + g * v1;
        self.0 = 2.0 * v1 - self.0;
        self.1 = 2.0 * v2 - self.1;
        (v2, v1, x - k * v1 - v2)
    }
}

/// Retardo circular.
struct Cola {
    v: Vec<f32>,
    i: usize,
}

impl Cola {
    fn nueva(n: usize) -> Cola {
        Cola { v: vec![0.0; n.max(1)], i: 0 }
    }
    fn hace(&self, n: usize) -> f32 {
        let l = self.v.len();
        self.v[(self.i + l - n.clamp(1, l)) % l]
    }
    fn mete(&mut self, x: f32) {
        // Los números minúsculos frenan mucho la CPU y no se oyen.
        self.v[self.i] = if x.abs() < 1e-15 { 0.0 } else { x };
        self.i = (self.i + 1) % self.v.len();
    }
}

/// Reverberación de las de toda la vida: peines en paralelo y pasatodos.
struct Sala {
    peines: [[(Cola, f32); 4]; 2],
    pasos: [[Cola; 2]; 2],
}

impl Sala {
    fn nueva(sr: f32) -> Sala {
        let n = |x: usize| (x as f32 * sr / 44_100.0) as usize;
        let lado = |d: usize| [1557, 1617, 1491, 1422].map(|x| (Cola::nueva(n(x + d)), 0.0));
        let paso = |d: usize| [225, 556].map(|x| Cola::nueva(n(x + d)));
        Sala { peines: [lado(0), lado(23)], pasos: [paso(0), paso(23)] }
    }
    fn pasa(&mut self, x: f32) -> [f32; 2] {
        let mut o = [0.0; 2];
        for (l, o) in o.iter_mut().enumerate() {
            for (c, amor) in &mut self.peines[l] {
                let y = c.hace(c.v.len());
                *amor = y * 0.72 + *amor * 0.28;
                c.mete(x + *amor * 0.86);
                *o += y * 0.25;
            }
            for c in &mut self.pasos[l] {
                let y = c.hace(c.v.len());
                c.mete(*o + y * 0.5);
                *o = y - *o * 0.5;
            }
        }
        o
    }
}

// --------------------------------------------------------------- el aparato --

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Efecto {
    Portal,
    /// Final del agujero negro.
    Estampido,
    Error,
    Toque,
    /// La tele que se enciende o se apaga.
    Tele,
    Modem,
}

#[derive(Default)]
struct Voz {
    hz: f32,
    /// A la que tiende (para los deslizamientos).
    meta: f32,
    ondas: [Onda; 3],
    filtro: [Filtro; 2],
    env: f32,
    /// Segundos que quedan de nota.
    queda: f32,
    acento: f32,
}

impl Voz {
    fn toca(&mut self, hz: f32, segundos: f32, acento: bool, liga: bool) {
        self.meta = hz;
        if !liga || self.hz == 0.0 {
            self.hz = hz;
            self.env = 1.0;
        }
        self.queda = segundos;
        self.acento = if acento { 1.0 } else { 0.0 };
    }
}

pub struct Sinte {
    sr: f32,
    dt: f32,
    c: Cancion,
    /// La que entra cuando esta acabe de callarse.
    espera: Option<Cancion>,
    volumen: f32,
    /// Nadie ha pedido música todavía.
    muda: bool,
    /// Semicorcheas desde el comienzo, y lo que falta para la siguiente.
    paso: usize,
    falta: f32,
    t: f32,
    ruido: u32,
    colchon: [[Onda; 2]; 8],
    /// Dos acordes que se relevan: (frecuencias, volumen).
    acorde: [([f32; 4], f32); 2],
    turno: usize,
    f_colchon: [Filtro; 2],
    bajo: Voz,
    arpegio: [Voz; 2],
    otra: usize,
    melodia: Voz,
    env_melodia: f32,
    // Batería: segundos desde cada golpe.
    bombo: (f32, f32, Onda),
    caja: (f32, f32),
    plato: (f32, f32, bool),
    metal: f32,
    f_caja: Filtro,
    f_plato: Filtro,
    agacha: f32,
    eco: [Cola; 2],
    sala: Sala,
    // Ambiente: valores suavizados y sus metas.
    vuelo: (f32, f32),
    traga: (f32, f32),
    f_final: [Filtro; 2],
    brillo: [f32; 2],
    viento: Filtro,
    rugido: Onda,
    efectos: [Option<(Efecto, f32)>; 4],
    f_efecto: Filtro,
    o_efecto: [Onda; 2],
}

impl Sinte {
    pub fn nuevo(sr: f32) -> Sinte {
        Sinte {
            sr,
            dt: 1.0 / sr,
            c: Cancion::nueva(0, 1),
            espera: None,
            volumen: 0.0,
            muda: true,
            paso: 0,
            falta: 0.0,
            t: 0.0,
            ruido: 0x1234_5678,
            // Fases repartidas para que el acorde no empiece con un golpe.
            colchon: std::array::from_fn(|i| std::array::from_fn(|j| Onda((i * 2 + j) as f32 * 0.137 % 1.0))),
            acorde: [([110.0; 4], 0.0); 2],
            turno: 0,
            f_colchon: Default::default(),
            bajo: Voz::default(),
            arpegio: Default::default(),
            otra: 0,
            melodia: Voz::default(),
            env_melodia: 0.0,
            bombo: (9.0, 0.0, Onda(0.0)),
            caja: (9.0, 0.0),
            plato: (9.0, 0.0, false),
            metal: 9.0,
            f_caja: Filtro::default(),
            f_plato: Filtro::default(),
            agacha: 0.0,
            eco: std::array::from_fn(|_| Cola::nueva((sr * 1.3) as usize)),
            sala: Sala::nueva(sr),
            vuelo: (0.0, 0.0),
            traga: (0.0, 0.0),
            f_final: Default::default(),
            brillo: [0.0; 2],
            viento: Filtro::default(),
            rugido: Onda(0.0),
            efectos: [None; 4],
            f_efecto: Filtro::default(),
            o_efecto: Default::default(),
        }
    }

    pub fn tocar(&mut self, dim: usize, semilla: u32) {
        if self.muda || self.espera.as_ref().unwrap_or(&self.c).clave != (dim, semilla) {
            self.muda = false;
            self.espera = Some(Cancion::nueva(dim, semilla));
        }
    }

    pub fn ambiente(&mut self, vuelo: f32, traga: f32) {
        self.vuelo.1 = vuelo;
        self.traga.1 = traga;
    }

    pub fn efecto(&mut self, e: Efecto) {
        let i = self.efectos.iter().position(Option::is_none).unwrap_or(0);
        self.efectos[i] = Some((e, 0.0));
    }

    fn blanco(&mut self) -> f32 {
        self.ruido = self.ruido.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.ruido as i32 as f32 / 2_147_483_648.0
    }

    /// Una semicorchea nueva: quién entra.
    fn compas(&mut self) {
        let c = &self.c;
        let (p, compas) = (self.paso % 16, self.paso / 16);
        let partes = PARTES[compas / 8 % PARTES.len()];
        let hay = |b: u8| partes & b != 0;
        let semi = 15.0 / c.e.bpm;
        let acorde = c.acordes[compas / 2 % 4] as i32;

        if self.paso.is_multiple_of(32) {
            self.turno ^= 1;
            // Fundamental, quinta, tercera y novena o séptima, bien abiertas.
            let cima = if compas / 8 % 2 == 0 { 8 } else { 6 };
            self.acorde[self.turno].0 =
                [(0, 1), (4, 1), (2, 2), (cima, 1)].map(|(g, o)| c.hz(acorde + g, o));
        }
        let golpe = |s: &str| match s.as_bytes()[p] {
            b'X' => 1.0,
            b'x' => 0.55,
            b'o' => 0.8,
            b'M' => 2.0,
            _ => 0.0,
        };
        // Al final de cada bloque, redoble.
        let redoble = compas % 8 == 7 && p >= 12 && hay(32);
        let b = golpe(c.e.bombo);
        if b > 0.0 && hay(16) {
            self.bombo = (0.0, b, Onda(0.0));
        }
        let k = golpe(c.e.caja).max(if redoble { 0.5 + 0.1 * (p - 12) as f32 } else { 0.0 });
        if k >= 2.0 && hay(32) {
            self.metal = 0.0;
        } else if k > 0.0 && hay(32) {
            self.caja = (0.0, k);
        }
        let h = golpe(c.e.platos);
        // Volando deprisa entran platos aunque la parte sea tranquila.
        if h > 0.0 && (hay(64) || self.vuelo.0 > 0.35) {
            self.plato = (0.0, h * if p % 4 == 2 { 1.0 } else { 0.7 }, c.e.platos.as_bytes()[p] == b'o');
        }
        let n = c.bajo[p];
        if let (Some(g), true) = (n.grado, hay(2)) {
            let oct = if c.e.bajo == Bajo::Acido { 1 } else { 0 };
            // Muy grave no se oye en altavoces pequeños: lo doblamos arriba.
            self.bajo.toca(c.hz(acorde + g, oct), n.largo * semi, n.acento, n.liga);
        }
        let n = c.arpegio[p];
        if let (Some(g), true) = (n.grado, hay(4)) {
            let oct = if c.e.arpegio == Arpegio::Lluvia { 3 } else { 2 };
            let g = c.del_acorde(acorde, g);
            self.otra ^= 1;
            self.arpegio[self.otra].toca(c.hz(g, oct), n.largo * semi, n.acento, false);
        }
        let n = c.melodia[compas / 4 % 2][self.paso % 64];
        if let (Some(g), true) = (n.grado, hay(8)) {
            self.melodia.toca(c.hz(g, 3), n.largo * semi, n.acento, n.liga);
        }
        self.paso += 1;
    }

    /// Siguiente muestra: (música, efectos), en estéreo.
    pub fn muestra(&mut self) -> ([f32; 2], [f32; 2]) {
        let (sr, dt) = (self.sr, self.dt);
        self.t += dt;
        self.vuelo.0 += (self.vuelo.1 - self.vuelo.0) * dt * 2.5;
        self.traga.0 += (self.traga.1 - self.traga.0) * dt * 9.0;
        let (v, traga) = (self.vuelo.0, self.traga.0);

        // Relevo de canciones: calla una, entra otra.
        let cambia = self.espera.is_some();
        self.volumen += ((if cambia || self.muda { 0.0 } else { 1.0 }) - self.volumen) * dt * if cambia { 9.0 } else { 1.6 };
        if cambia && self.volumen < 0.01 {
            self.c = self.espera.take().unwrap();
            (self.paso, self.falta) = (0, 0.0);
            self.bajo.queda = 0.0;
            self.melodia.queda = 0.0;
        }

        // El agujero negro frena la cinta: baja el tono y el compás.
        let cinta = 1.0 - 0.8 * traga * traga;
        self.falta -= dt * cinta;
        if self.falta <= 0.0 {
            // Un poco de cojera en las semicorcheas pares.
            let cojera = if self.paso.is_multiple_of(2) { 1.06 } else { 0.94 };
            self.falta += 15.0 / self.c.e.bpm * cojera;
            self.compas();
        }
        let e = self.c.e;
        let [m_col, m_baj, m_arp, m_mel, m_bat] = e.mezcla;
        let h = dt * cinta;

        // Colchón: cuatro notas, dos sierras desafinadas cada una.
        let mut col = [0.0; 2];
        for (i, a) in self.acorde.iter_mut().enumerate() {
            let meta = if i == self.turno && PARTES[(self.paso.max(1) - 1) / 128 % 8] & 1 != 0 { 1.0 } else { 0.0 };
            a.1 += (meta - a.1) * dt * 1.3;
            if a.1 < 0.001 {
                continue;
            }
            for (j, hz) in a.0.iter().enumerate() {
                let o = &mut self.colchon[i * 4 + j];
                let d = 0.0035 + 0.0008 * j as f32;
                let (x, y) = (o[0].sierra(hz * (1.0 + d) * h), o[1].sierra(hz * (1.0 - d) * h));
                let k = a.1 * [0.30, 0.24, 0.22, 0.16][j];
                col[0] += (x * 0.75 + y * 0.35) * k;
                col[1] += (x * 0.35 + y * 0.75) * k;
            }
        }
        let corte = (640.0 + 460.0 * (self.t * 0.21).sin() * (self.t * 0.063).cos() + 900.0 * v) * (1.0 - 0.7 * traga);
        for (x, f) in col.iter_mut().zip(&mut self.f_colchon) {
            *x = f.pasa(*x, corte.max(90.0), 0.25, sr).0 * m_col;
        }

        // Bajo: sierra, cuadrada y un seno que sostiene, por dos filtros.
        let b = &mut self.bajo;
        b.queda -= h;
        b.hz += (b.meta - b.hz) * dt * 28.0;
        let vivo = if b.queda > 0.0 { 1.0 } else { 0.0 };
        b.env += (vivo - b.env) * dt * if vivo > 0.0 { 400.0 } else { 45.0 };
        let gasto = (-(1.0 - (b.queda * 4.0).min(1.0)) * 1.2).exp();
        let mueve = if e.bajo == Bajo::Acido { 1.0 + 0.8 * (self.t * 0.17).sin() } else { 1.0 };
        let hz = e.bajo_hz * mueve * (1.0 + 1.3 * b.acento) * (0.5 + 1.6 * gasto) * (1.0 + 1.1 * v) * (1.0 - 0.6 * traga);
        let x = b.ondas[0].sierra(b.hz * h) * 0.55 + b.ondas[1].pulso(b.hz * 1.003 * h, 0.42) * 0.35;
        let y = b.filtro[0].pasa(x, hz, e.bajo_res * 0.9, sr).0;
        let y = b.filtro[1].pasa((y * 1.6).tanh(), hz * 1.6, e.bajo_res * 0.35, sr).0;
        let hondo = b.ondas[2].seno(b.hz * h * if e.bajo == Bajo::Acido { 0.5 } else { 1.0 });
        let bajo = (y * 0.75 + hondo * 0.42) * b.env * m_baj * (0.85 + 0.25 * b.acento);

        // Arpegio.
        let mut arp = [0.0; 2];
        for (i, a) in self.arpegio.iter_mut().enumerate() {
            a.queda -= h;
            let cae = if a.queda > 0.0 { 7.0 } else { 26.0 };
            a.env -= a.env * dt * cae;
            if a.env < 1e-4 {
                continue;
            }
            let (x, hz) = match e.arpegio {
                Arpegio::Chip => {
                    // El truco de los ordenadores de una voz: cambiar de nota
                    // cincuenta veces por segundo y que parezca un acorde.
                    let k = [1.0, 1.2, 1.5, 2.0][(self.t * 50.0) as usize % 4];
                    (a.ondas[0].pulso(a.hz * k * h, 0.25) * 0.6, 5200.0)
                }
                Arpegio::Lluvia => (a.ondas[0].seno(a.hz * h) + 0.3 * a.ondas[1].seno(a.hz * 2.01 * h) * a.env, 6000.0),
                _ => {
                    let ancho = 0.5 + 0.28 * (self.t * 0.7 + i as f32).sin();
                    let x = a.ondas[0].pulso(a.hz * h, ancho) * 0.6 + a.ondas[1].sierra(a.hz * 1.004 * h) * 0.5;
                    (x, 800.0 + (2900.0 + 2000.0 * a.acento) * a.env + 2200.0 * v)
                }
            };
            let x = a.filtro[0].pasa(x, hz * (1.0 - 0.6 * traga), 0.3, sr).0 * a.env * m_arp * (0.8 + 0.4 * a.acento);
            let lado = if i == 0 { 0.32 } else { 0.68 };
            arp[0] += x * (1.0 - lado);
            arp[1] += x * lado;
        }

        // Melodía: dos sierras con vibrato que tarda en llegar.
        let m = &mut self.melodia;
        m.queda -= h;
        m.hz += (m.meta - m.hz) * dt * 18.0;
        let vivo = if m.queda > 0.0 { 1.0 } else { 0.0 };
        self.env_melodia += (vivo - self.env_melodia) * dt * if vivo > 0.0 { 22.0 } else { 6.0 };
        let vib = 1.0 + 0.0045 * (self.t * 5.4 * TAU).sin();
        let x = m.ondas[0].sierra(m.hz * vib * h) + m.ondas[1].sierra(m.hz * 0.5 * vib * 1.004 * h) * 0.7;
        let mel = m.filtro[0].pasa(x, 1000.0 + 2400.0 * self.env_melodia + 900.0 * v, 0.3, sr).0 * self.env_melodia * m_mel * 0.42;

        // Batería.
        let bl = self.blanco();
        let mut bat = 0.0;
        let (t, k, o) = &mut self.bombo;
        *t += h;
        if *t < 0.6 {
            let hz = 46.0 + 150.0 * (-*t * 34.0).exp() + 420.0 * (-*t * 260.0).exp();
            bat += o.seno(hz * h) * (-*t * 7.5).exp() * *k * 1.05;
            self.agacha = self.agacha.max(*k * (1.0 - *t * 60.0).max(0.0));
        }
        self.agacha -= self.agacha * dt * 9.0;
        let (t, k) = &mut self.caja;
        *t += h;
        let mut caja = 0.0;
        if *t < 0.5 {
            let (_, banda, agudo) = self.f_caja.pasa(bl, 1900.0, 0.2, sr);
            // Reverberación cortada en seco: la caja de los 80.
            let cola = if *t < 0.17 { 0.35 } else { 0.35 * (-(*t - 0.17) * 60.0).exp() };
            caja = ((banda * 0.8 + agudo * 0.6) * ((-*t * 22.0).exp() + cola * 0.6)
                + (*t * 188.0 * TAU).sin() * (-*t * 24.0).exp() * 0.6) * *k * 0.62;
        }
        let (t, k, abierto) = &mut self.plato;
        *t += h;
        if *t < 0.4 {
            let cae = if *abierto { 12.0 } else { 55.0 };
            bat += self.f_plato.pasa(bl, 7800.0, 0.3, sr).2 * (-*t * cae).exp() * *k * 0.40;
        }
        self.metal += h;
        let mut metal = 0.0;
        if self.metal < 1.2 {
            // Yunque: parciales que no se llevan bien.
            for (r, a) in [(1.0, 0.5), (1.483, 0.4), (2.317, 0.35), (3.871, 0.3), (5.19, 0.2)] {
                metal += (self.metal * 212.0 * r * TAU).sin() * a * (-self.metal * (4.0 + r * 1.6)).exp();
            }
            metal = (metal + bl * 0.6 * (-self.metal * 90.0).exp()) * 0.42;
        }
        bat = (bat + caja + metal) * m_bat;

        // Eco a contratiempo que salta de lado a lado.
        let n = (sr * 60.0 / e.bpm * 0.75) as usize;
        let (izq, der) = (self.eco[0].hace(n), self.eco[1].hace(n));
        self.eco[0].mete((arp[0] + arp[1]) * 0.55 + mel * 0.8 + der * 0.46);
        self.eco[1].mete(izq * 0.72);
        let bombea = 1.0 - 0.55 * self.agacha;
        let mut o = [0.0; 2];
        let mojado = self.sala.pasa((col[0] + col[1]) * 0.45 + (arp[0] + arp[1]) * 0.35 + mel * 0.5 + (caja + metal) * 0.30 * m_bat);
        for (i, o) in o.iter_mut().enumerate() {
            let eco = [izq, der][i] * e.eco;
            *o = ((col[i] + mojado[i] * e.sala + eco) * bombea + arp[i] + mel * 0.8 + bajo * (0.4 + 0.6 * bombea) * 0.8 + bat) * 0.56;
            // Realce de agudos: +6 dB a partir de unos 2 kHz.
            self.brillo[i] += (*o - self.brillo[i]) * (TAU * 2100.0 * dt).min(0.9);
            *o += *o - self.brillo[i];
            // Dentro del agujero no llegan los agudos.
            if traga > 0.002 {
                *o = self.f_final[i].pasa(*o, 14_000.0 * (1.0 - traga).powi(3) + 130.0, 0.2, sr).0;
            }
            *o *= self.volumen;
        }

        // Viento al volar, rugido al caer y efectos sueltos.
        let aire = self.viento.pasa(bl, 260.0 + 1100.0 * v, 0.35, sr).1 * v * v * 0.13;
        let ruge = (self.rugido.seno((58.0 - 24.0 * traga) * dt) + bl * 0.12) * traga * 0.36;
        let fx = self.sueltos(bl) + aire + ruge;
        ([o[0], o[1]], [fx, fx * 0.96])
    }

    fn sueltos(&mut self, bl: f32) -> f32 {
        let (sr, dt) = (self.sr, self.dt);
        let mut s = 0.0;
        for i in 0..self.efectos.len() {
            let Some((e, t)) = self.efectos[i] else { continue };
            let sube = |a: f32| (t / a).min(1.0);
            let (x, dura) = match e {
                Efecto::Portal => {
                    // Barrido que sube y una quinta que se abre.
                    let k = t / 1.1;
                    let r = self.f_efecto.pasa(bl, 200.0 * 24f32.powf(k), 0.75, sr).1;
                    let f = 110.0 * 4f32.powf(k);
                    let tono = self.o_efecto[0].sierra(f * dt) + self.o_efecto[1].sierra(f * 1.498 * dt);
                    ((r * 0.30 + tono * 0.035) * sube(0.2) * (1.0 - k), 1.1)
                }
                Efecto::Estampido => {
                    let f = 32.0 + 70.0 * (-t * 5.0).exp();
                    ((self.o_efecto[0].seno(f * dt) * 0.55 + bl * 0.10 * (-t * 9.0).exp()) * (-t * 2.6).exp() * sube(0.004), 1.6)
                }
                Efecto::Error => {
                    let toca = t % 0.19 < 0.13;
                    (if toca { self.o_efecto[0].pulso(104.0 * dt, 0.5) * 0.13 } else { 0.0 }, 0.36)
                }
                Efecto::Toque => {
                    let f = if t < 0.035 { 1240.0 } else { 1860.0 };
                    ((t * f * TAU).sin() * 0.07 * (-t * 26.0).exp() * sube(0.002), 0.16)
                }
                Efecto::Tele => {
                    let clic = bl * (-t * 160.0).exp() * 0.25;
                    (clic + (t * 58.0 * TAU).sin() * 0.30 * (-t * 13.0).exp() + (t * 2900.0 * TAU).sin() * 0.016 * (-t * 6.0).exp(), 0.5)
                }
                Efecto::Modem => (modem(t, bl) * 0.085, 3.3),
            };
            s += x;
            self.efectos[i] = (t + dt < dura).then_some((e, t + dt));
        }
        s
    }
}

/// PIIII-KRRRRSSSH-BONG-BONG.
fn modem(t: f32, bl: f32) -> f32 {
    let s = |f: f32| (t * f * TAU).sin();
    if t < 0.7 {
        // Marcando 555-0690.
        let teclas = [(770., 1336.), (770., 1336.), (770., 1336.), (941., 1336.), (770., 1477.), (852., 1477.), (941., 1336.)];
        let (a, b) = teclas[((t * 10.0) as usize).min(6)];
        if t * 10.0 % 1.0 < 0.6 { (s(a) + s(b)) * 0.5 } else { 0.0 }
    } else if t < 1.25 {
        s(2100.0)
    } else if t < 1.6 {
        if ((t * 75.0) as u32).is_multiple_of(2) { s(1180.0) } else { s(980.0) }
    } else if t < 1.75 {
        (s(1375.0) + s(2002.0)) * 0.5
    } else if t < 1.9 {
        (s(1529.0) + s(2225.0)) * 0.5
    } else if t < 3.3 {
        // Las dos máquinas hablando a la vez.
        let trozo = ((t * 6.0) as u32 % 3) as f32;
        (bl * 0.55 + s(1800.0) * 0.18 * trozo + s(600.0) * 0.12) * ((3.3 - t) * 6.0).min(1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada estilo con varias semillas: ni explota, ni satura, ni se calla.
    #[test]
    fn suena_y_no_explota() {
        let hilos: Vec<_> = (0..6)
            .map(|d| {
                std::thread::spawn(move || {
                    for semilla in [1, 77_777] {
                        let mut s = Sinte::nuevo(22_050.0);
                        s.tocar(d, semilla);
                        let (mut pico, mut suma, mut n, mut dc) = (0f32, 0f64, 0, 0f64);
                        // Los bloques 1 a 4: con todo sonando a la vez.
                        let seg = 34.0 * 4.0 * 60.0 / ESTILOS[d].bpm;
                        for i in 0..(22_050.0 * seg) as usize {
                            let (m, fx) = s.muestra();
                            assert!(m[0].is_finite() && m[1].is_finite() && fx[0].is_finite());
                            pico = pico.max(m[0].abs()).max(m[1].abs());
                            if i > 22_050 * 4 {
                                suma += (m[0] * m[0]) as f64;
                                dc += m[0] as f64;
                                n += 1;
                            }
                        }
                        let rms = (suma / n as f64).sqrt();
                        println!("estilo {d} semilla {semilla}: pico {pico:.2} rms {rms:.3}");
                        assert!(pico < 1.6 && rms > 0.03 && rms < 0.35, "estilo {d}: pico {pico} rms {rms}");
                        assert!((dc / n as f64).abs() < 0.01);
                    }
                })
            })
            .collect();
        hilos.into_iter().for_each(|h| h.join().unwrap());
    }

    #[test]
    fn cada_sitio_tiene_su_pieza_y_siempre_la_misma() {
        let huella = |d, s| {
            let c = Cancion::nueva(d, s);
            let g: Vec<_> = c.bajo.iter().chain(&c.arpegio).chain(&c.melodia[0]).map(|n| n.grado).collect();
            (c.tonica, c.acordes, g)
        };
        assert_eq!(huella(0, 5), huella(0, 5));
        assert_ne!(huella(0, 5), huella(0, 6));
        for d in 0..6 {
            for s in 0..200 {
                Cancion::nueva(d, s); // que ninguna semilla se salga de las tablas
            }
        }
    }

    #[test]
    fn los_efectos_acaban() {
        let mut s = Sinte::nuevo(8000.0);
        for e in [Efecto::Portal, Efecto::Estampido, Efecto::Error, Efecto::Toque, Efecto::Tele, Efecto::Modem] {
            s.efecto(e);
        }
        s.ambiente(1.0, 1.0);
        for _ in 0..8000 * 4 {
            let (_, fx) = s.muestra();
            assert!(fx[0].abs() < 2.0);
        }
        assert!(s.efectos.iter().all(Option::is_none));
    }
}
