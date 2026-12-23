//! Interfaz superpuesta. Se dibuja en unidades lógicas: ver `escala`.

use crate::app::{App, Fase};
use crate::cine::Proyeccion;
use crate::ciudad::{Ciudad, Estado, Sel};
use crate::escaner::{Clase, MAX_CONTAR};
use crate::idioma::{con, contar, par, tr};
use crate::letras::{en_fuente, mostrable, recortar, AVANCE, FUENTE};
use crate::plano::PASO;
use crate::tema::{Rgb, Tema};
use macroquad::prelude::*;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

/// Lo que se puede pulsar con el ratón.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Volver,
    Pausa,
    Estilo,
    Sonido,
    Fuera,
    Anterior,
    Siguiente,
    /// La barra de tiempo, y en qué punto (0..1).
    Barra(f32),
}

/// Botones que hay ahora mismo en pantalla, en unidades lógicas.
pub fn botones(a: &App) -> Vec<(Boton, Rect, String)> {
    let (w, h) = (screen_width() / escala(), screen_height() / escala());
    let ancho = |s: &str, tam: f32| s.chars().count() as f32 * tam * AVANCE;
    let mut v = vec![];
    let normal = matches!(a.fase, Fase::Ciudad) && a.busqueda.is_none() && !a.ayuda && a.tragado() == 0.0;
    // El del sonido está siempre, hasta en el arranque: quien lo quiera quitar
    // no tiene que buscarlo. Con la pantalla encendida va en su fila.
    let hay_sonido = a.sonido.ritmo.is_some() || a.simulado;
    let sonido = tr(if a.mudo { "boton.sonido_no" } else { "boton.sonido_si" });
    if hay_sonido && !(normal && a.cine.as_ref().is_some_and(|p| !p.cerrando)) {
        let bw = ancho(sonido, 24.0) + 24.0;
        v.push((Boton::Sonido, Rect::new(w - bw - 20.0, h - 84.0, bw, 32.0), sonido.to_string()));
    }
    if !normal {
        return v;
    }
    let Some(p) = &a.cine else {
        if let Some(o) = a.ciudad.as_ref().and_then(|c| c.hoyo.as_ref()) {
            let s = con("boton.volver_a", &[("nombre", &recortar(&o.nombre, 22))]);
            v.push((Boton::Volver, Rect::new(20.0, 94.0, ancho(&s, 24.0) + 48.0, 32.0), s));
        }
        return v;
    };
    if p.cerrando {
        return v;
    }
    let s = tr("boton.volver").to_string();
    v.push((Boton::Volver, Rect::new(20.0, 16.0, ancho(&s, 32.0) + 52.0, 40.0), s));
    let mut fila = vec![];
    if p.corre {
        fila.push((Boton::Pausa, tr(if p.fin { "boton.repetir" } else if p.pausa { "boton.seguir" } else { "boton.pausa" }).to_string()));
    }
    fila.push((Boton::Anterior, tr("boton.anterior").into()));
    fila.push((Boton::Siguiente, tr("boton.siguiente").into()));
    let aspecto = if p.visor.is_some() { crate::visor::VISUALES[a.visual] } else { crate::cine::ESTILOS[a.estilo] };
    fila.push((Boton::Estilo, format!("V {}", tr(aspecto))));
    if hay_sonido {
        fila.push((Boton::Sonido, sonido.to_string()));
    }
    fila.push((Boton::Fuera, tr("boton.fuera").into()));
    let hueco = 10.0;
    let columnas = if w < ANCHO_MANDOS { fila.len().div_ceil(2) } else { fila.len() };
    for (i, grupo) in fila.chunks(columnas).enumerate() {
        let total = grupo.iter().map(|(_, s)| ancho(s, 24.0) + 24.0 + hueco).sum::<f32>() - hueco;
        let mut x = (w - total) * 0.5;
        let y = base_mandos(w, h) - 36.0 + i as f32 * 36.0;
        for (b, s) in grupo {
            let bw = ancho(s, 24.0) + 24.0;
            v.push((*b, Rect::new(x, y, bw, 30.0), s.clone()));
            x += bw + hueco;
        }
    }
    if p.dur().is_some() {
        v.push((Boton::Barra(0.0), barra(w, h), String::new()));
    }
    v
}

// En un mosaico estrecho los controles del reproductor ocupan dos filas.
const ANCHO_MANDOS: f32 = 940.0;

fn base_mandos(w: f32, h: f32) -> f32 {
    if w < ANCHO_MANDOS { h - 36.0 } else { h }
}

fn barra(w: f32, h: f32) -> Rect {
    Rect::new(150.0, base_mandos(w, h) - 58.0, (w - 300.0).max(1.0), 12.0)
}

/// Botón que hay en un punto de la pantalla.
pub fn boton_en(a: &App, p: Vec2) -> Option<Boton> {
    botones(a).into_iter().find_map(|(b, r, _)| match b {
        Boton::Barra(_) => {
            // La barra es fina: damos algo de margen.
            let g = Rect::new(r.x, r.y - 6.0, r.w, r.h + 12.0);
            g.contains(p).then(|| Boton::Barra(((p.x - r.x) / r.w).clamp(0.0, 1.0)))
        }
        _ => r.contains(p).then_some(b),
    })
}

fn reloj(t: f32) -> String {
    let t = t.max(0.0) as u32;
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

pub struct Hud {
    fuente: Font,
    /// Ancho de una letra respecto a su tamaño.
    av: f32,
    /// Aumento para el que ya están rasterizadas las letras.
    lista: std::cell::Cell<f32>,
}

const FONDO: Color = Color::new(0.0, 0.012, 0.04, 0.86);

fn col(c: Rgb, a: f32) -> Color {
    Color::new(c[0], c[1], c[2], a)
}

/// Aumento de la interfaz según la ventana, a saltos de un cuarto para no
/// llenar la memoria de letras con cada tamaño intermedio al redimensionar.
pub fn escala() -> f32 {
    let s = (screen_width() / 1180.0).min(screen_height() / 660.0);
    ((s * 4.0).floor() / 4.0).clamp(0.5, 4.0)
}

fn tamano(b: u64) -> String {
    let mut v = b as f64;
    for u in ["B", "KB", "MB", "GB", "TB"] {
        if v < 1024.0 {
            return if u == "B" { format!("{b} B") } else { format!("{v:.1} {u}") };
        }
        v /= 1024.0;
    }
    format!("{v:.1} PB")
}

fn fecha(t: SystemTime) -> String {
    // chrono entra en pánico con fechas disparatadas; el disco puede tenerlas.
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) if d.as_secs() < 100_000_000_000 => {
            chrono::DateTime::<chrono::Local>::from(t).format(tr("ficha.fecha")).to_string()
        }
        _ => tr("ficha.antiguo").into(),
    }
}

impl Hud {
    pub fn nuevo() -> Hud {
        let fuente = load_ttf_font_from_bytes(FUENTE).expect("fuente empotrada");
        Hud { fuente, av: AVANCE, lista: 0.0.into() }
    }

    /// Rasteriza todas las letras de golpe. Si se hiciera según aparecen, la
    /// textura crecería a mitad de un fotograma y los textos ya puestos en él
    /// parpadearían.
    fn preparar(&self) {
        if self.lista.replace(escala()) != escala() {
            let letras: Vec<char> = (' '..='€').filter(|&c| en_fuente(c)).collect();
            for tam in [24.0, 28.0, 32.0, 40.0, 48.0, 64.0] {
                self.fuente.populate_font_cache(&letras, (tam * escala()).round() as u16);
            }
        }
    }

    fn texto(&self, s: &str, x: f32, y: f32, tam: f32, color: Color) {
        // Se rasteriza al tamaño real en pantalla para que salga nítida.
        let real = (tam * escala()).round().max(1.0);
        let p = TextParams {
            font: Some(&self.fuente),
            font_size: real as u16,
            font_scale: tam / real,
            color,
            ..Default::default()
        };
        draw_text_ex(s, x.round(), y.round(), p);
    }

    fn ancho(&self, s: &str, tam: f32) -> f32 {
        s.chars().count() as f32 * tam * self.av
    }

    fn centrado(&self, s: &str, x: f32, y: f32, tam: f32, color: Color) {
        self.texto(s, x - self.ancho(s, tam) * 0.5, y, tam, color);
    }

    /// Cuadro con esquinas de mira telescópica.
    fn marco(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(x, y, w, h, FONDO);
        draw_rectangle_lines(x, y, w, h, 1.5, Color { a: c.a * 0.35, ..c });
        let l = 14.0;
        for (px, py, sx, sy) in [(x, y, 1., 1.), (x + w, y, -1., 1.), (x, y + h, 1., -1.), (x + w, y + h, -1., -1.)] {
            draw_line(px, py, px + l * sx, py, 3.0, c);
            draw_line(px, py, px, py + l * sy, 3.0, c);
        }
    }

    pub fn dibujar(&self, a: &App, tema: &Tema) {
        self.preparar();
        let (w, h) = (screen_width() / escala(), screen_height() / escala());
        // El neón de algunas dimensiones es demasiado oscuro para letra pequeña.
        let [r, g, b] = tema.neon1;
        let blanco = ((0.60 - (r * 0.3 + g * 0.59 + b * 0.11)) / 0.6).clamp(0.0, 0.5);
        let n1 = col([r, g, b].map(|x| x + (1.0 - x) * blanco), 1.0);
        if let Fase::Tunel { t, .. } = a.fase {
            if a.intro {
                self.arranque(t, w, h, n1);
            } else if t > 0.3 {
                let p = &a.esc.progreso;
                let (x, y) = (p.0.load(Ordering::Relaxed), p.1.load(Ordering::Relaxed));
                self.centrado(tr("mundo.accediendo"), w * 0.5, h * 0.5, 64.0, WHITE);
                if t > 0.8 && y > 0 {
                    self.centrado(&con("mundo.sectores", &[("n", &x), ("total", &y)]), w * 0.5, h * 0.5 + 40.0, 32.0, n1);
                }
            }
            self.pulsables(a, n1);
            return;
        }
        let Some(c) = &a.ciudad else { return };
        if let Some(p) = a.cine.as_ref().filter(|_| !a.ayuda) {
            self.cine(a, p, w, h, n1);
            self.pulsables(a, n1);
            self.aviso(a, w, base_mandos(w, h), n1);
            return;
        }
        self.cabecera(a, c, w, n1);
        self.radar(a, c, h, tema);
        if a.busqueda.is_none() && !a.ayuda {
            self.ficha(a, c, w, h, n1);
            self.mirilla(a, w, h, n1);
            self.puntero(a, c, w, h);
        }
        self.pie(a, w, h, n1);
        self.pulsables(a, n1);
        self.buscador(a, c, w, n1);
        if a.ayuda {
            self.ayuda(w, h, n1);
        }
    }

    fn arranque(&self, t: f32, w: f32, h: f32, n1: Color) {
        let lineas = [
            tr("arranque.bios"),
            tr("arranque.marcando"),
            tr("arranque.modem"),
            tr("arranque.cortafuegos"),
            tr("arranque.ciberespacio"),
            "",
            tr(if cfg!(windows) { "arranque.windows" } else { "arranque.unix" }),
        ];
        let tam = 32.0;
        let bw = lineas.iter().map(|l| self.ancho(l, tam)).fold(0.0, f32::max) + 60.0;
        let (x, y) = ((w - bw) * 0.5, h * 0.5 - 150.0);
        self.marco(x, y, bw, 290.0, n1);
        let mut quedan = (t * 95.0) as usize;
        for (i, l) in lineas.iter().enumerate() {
            let s: String = l.chars().take(quedan).collect();
            let c = if i == 6 { WHITE } else { n1 };
            self.texto(&s, x + 30.0, y + 48.0 + i as f32 * 35.0, tam, c);
            let n = l.chars().count();
            if quedan <= n {
                if (t * 6.0) as i32 % 2 == 0 {
                    let cx = x + 30.0 + self.ancho(&s, tam);
                    draw_rectangle(cx + 2.0, y + 28.0 + i as f32 * 35.0, 12.0, 22.0, c);
                }
                break;
            }
            quedan -= n;
        }
    }

    fn cabecera(&self, a: &App, c: &Ciudad, w: f32, n1: Color) {
        let ruta = mostrable(&c.ruta.to_string_lossy());
        let ruta = if ruta.is_empty() { tr("mundo.mi_pc").into() } else { ruta };
        let max = ((w - 480.0) / 32.0 / self.av).max(16.0) as usize;
        // La parte interesante de una ruta larga es el final.
        let n = ruta.chars().count();
        let ruta = if n > max { format!("…{}", ruta.chars().skip(n - max + 1).collect::<String>()) } else { ruta };
        let info = format!(
            "{} · {} · {}{}{}",
            con("mundo.nivel", &[("n", &c.ruta.components().count())]),
            contar("cuantos.edificios", c.torres.len() - 1, &[]),
            contar("cuantos.archivos", c.torres[0].total, &[]),
            if a.ocultos { " · " } else { "" },
            if a.ocultos { tr("mundo.ocultos") } else { "" }
        );
        let bw = self.ancho(&ruta, 32.0).max(self.ancho(&info, 24.0)) + 36.0;
        self.marco(20.0, 18.0, bw, 68.0, n1);
        self.texto(&ruta, 36.0, 46.0, 32.0, WHITE);
        self.texto(&info, 36.0, 72.0, 24.0, Color { a: 0.85, ..n1 });
    }

    fn radar(&self, a: &App, c: &Ciudad, h: f32, tema: &Tema) {
        let r = 78.0;
        let (cx, cy) = (20.0 + r, h - 60.0 - r);
        let n1 = col(tema.neon1, 1.0);
        draw_circle(cx, cy, r, FONDO);
        for k in [0.5, 1.0] {
            draw_circle_lines(cx, cy, r * k, 1.5, Color { a: 0.5, ..n1 });
        }
        // Centrado en la cámara y girado con ella: arriba es adelante.
        let esc = r / ((c.plano.r as f32 + 1.0) * PASO).clamp(45.0, 170.0);
        let (s, k) = a.pose.yaw.sin_cos();
        let pon = |p: Vec2| {
            let d = (p - vec2(a.pose.pos.x, a.pose.pos.z)) * esc;
            vec2(d.x * k + d.y * s, d.y * k - d.x * s)
        };
        let barrido = (a.tiempo * 1.6) % std::f32::consts::TAU;
        draw_line(cx, cy, cx + barrido.sin() * r, cy - barrido.cos() * r, 2.0, Color { a: 0.6, ..n1 });
        for (n, t) in c.torres.iter().enumerate() {
            let q = pon(t.geo.centro);
            let l = (t.geo.ancho * esc * 0.8).max(2.0);
            let elegida = a.sel.torre() == Some(n);
            if q.length() > r - l * 0.5 {
                if elegida {
                    let b = q.normalize() * (r - 4.0);
                    draw_circle(cx + b.x, cy + b.y, 4.0, WHITE);
                }
                continue;
            }
            let color = match t.estado {
                _ if elegida => WHITE,
                Estado::Bloqueada => Color::new(1.0, 0.2, 0.2, 0.9),
                Estado::Central => n1,
                _ => Color { a: 0.55, ..n1 },
            };
            draw_rectangle(cx + q.x - l * 0.5, cy + q.y - l * 0.5, l, l, color);
        }
        draw_triangle(vec2(cx, cy - 7.0), vec2(cx - 5.0, cy + 5.0), vec2(cx + 5.0, cy + 5.0), WHITE);
    }

    /// Datos de lo elegido.
    fn ficha(&self, a: &App, c: &Ciudad, w: f32, h: f32, n1: Color) {
        let Some(t) = a.sel.torre() else { return };
        let torre = &c.torres[t];
        let bw = 408.0f32.min(w * 0.42);
        let cols = ((bw - 36.0) / (24.0 * self.av)) as usize;
        let mut l: Vec<(String, Color)> = vec![];
        let gris = Color::new(0.72, 0.85, 0.95, 1.0);
        let (titulo, tono, accion);
        // Los datos, en columna detrás del nombre más largo.
        let campos = ["ficha.tamano", "ficha.tocado", "ficha.apunta"].map(tr);
        let sangria = campos.iter().map(|s| s.chars().count()).max().unwrap_or(0) + 2;
        let campo = |i: usize, s: String| format!("{:<sangria$}{s}", campos[i]);
        if let Some(e) = c.entrada(a.sel) {
            titulo = mostrable(&e.nombre.to_string_lossy());
            let k = e.clase.color().map(|x| x as f32 / 255.0);
            tono = col(k, 1.0);
            l.push((e.clase.etiqueta().into(), tono));
            if let Some(v) = &a.vista {
                if let Some(b) = v.tam {
                    l.push((campo(0, tamano(b)), gris));
                }
                if let Some(m) = v.mtime {
                    l.push((campo(1, fecha(m)), gris));
                }
                if let Some(d) = &v.destino {
                    let s = mostrable(&d.to_string_lossy());
                    l.push((campo(2, recortar(&s, cols.saturating_sub(sangria))), gris));
                }
                if let Some(e) = &v.error {
                    l.push((recortar(&e.to_uppercase(), cols), Color::new(1.0, 0.4, 0.35, 1.0)));
                }
                if !v.lineas.is_empty() {
                    l.push((String::new(), gris));
                    // Efecto teletipo.
                    let mut quedan = (a.t_sel * 420.0) as usize;
                    for s in &v.lineas {
                        let s: String = s.chars().take(cols.min(quedan)).collect();
                        quedan = quedan.saturating_sub(s.chars().count() + 1);
                        l.push((s, Color::new(0.45, 1.0, 0.62, 0.95)));
                        if quedan == 0 {
                            break;
                        }
                    }
                }
            } else {
                l.push((tr("ficha.leyendo").into(), gris));
            }
            accion = match e.clase {
                Clase::Carpeta => tr("accion.entrar"),
                Clase::Roto | Clase::Especial => "",
                Clase::Imagen | Clase::Video => tr("accion.ver"),
                Clase::Audio => tr("accion.escuchar"),
                // Mirar el destino de un enlace toca el disco: solo una vez.
                Clase::Enlace if a.vista.as_ref().and_then(|v| v.destino.as_ref()).is_some_and(|d| {
                    d.file_name().is_some_and(|n| matches!(Clase::de_nombre(n), Clase::Imagen | Clase::Video | Clase::Audio))
                }) => tr("accion.ver"),
                _ => tr("accion.abrir"),
            };
        } else {
            titulo = torre.nombre.clone();
            let mas = if torre.total >= MAX_CONTAR { "+" } else { "" };
            match torre.estado {
                Estado::Bloqueada => {
                    tono = Color::new(1.0, 0.25, 0.2, 1.0);
                    l.push((tr("ficha.denegado").into(), tono));
                    accion = "";
                }
                e => {
                    tono = n1;
                    let q = match e {
                        Estado::Central => tr("ficha.aqui"),
                        Estado::Enlace => tr("ficha.enlace_dir"),
                        _ => tr("clase.carpeta"),
                    };
                    l.push((q.into(), tono));
                    l.push((format!("{}{mas}", contar("cuantos.elementos", torre.total, &[])), gris));
                    let mut cuenta: Vec<(usize, Clase)> = vec![];
                    for e in &torre.entradas {
                        match cuenta.iter_mut().find(|x| x.1 == e.clase) {
                            Some(x) => x.0 += 1,
                            None => cuenta.push((1, e.clase)),
                        }
                    }
                    cuenta.sort_by_key(|x| std::cmp::Reverse(x.0));
                    let max = cuenta.first().map_or(1, |x| x.0) as f32;
                    for (n, k) in cuenta.into_iter().take(7) {
                        let barra = "=".repeat((n as f32 / max * 12.0).ceil() as usize);
                        let kc = k.color().map(|x| x as f32 / 255.0);
                        l.push((format!("{:<14}{n:>6} {barra}", k.etiqueta()), col(kc, 1.0)));
                    }
                    accion = if e == Estado::Central { "" } else { tr("accion.entrar") };
                }
            }
        }
        let caben = ((h - 290.0) / 23.0).max(3.0) as usize;
        l.truncate(caben);
        let bh = 62.0 + l.len() as f32 * 23.0 + if accion.is_empty() { 4.0 } else { 34.0 };
        let (x, y) = (w - bw - 22.0, 18.0);
        self.marco(x, y, bw, bh, tono);
        let mt = ((bw - 36.0) / (32.0 * self.av)) as usize;
        self.texto(&recortar(&titulo, mt), x + 18.0, y + 32.0, 32.0, WHITE);
        for (i, (s, c)) in l.iter().enumerate() {
            self.texto(s, x + 18.0, y + 58.0 + i as f32 * 23.0, 24.0, *c);
        }
        if !accion.is_empty() && (a.tiempo * 2.0) as i32 % 4 != 0 {
            self.texto(accion, x + 18.0, y + bh - 14.0, 24.0, WHITE);
        }
    }

    /// Con el ratón cogido, a dónde se apunta.
    fn mirilla(&self, a: &App, w: f32, h: f32, n1: Color) {
        if !a.agarrado || a.volando() || a.tragado() > 0.0 {
            return;
        }
        let (x, y) = (w * 0.5, h * 0.5);
        if a.fijada() {
            draw_circle(x, y, 2.5, Color { a: 0.6, ..n1 });
            return;
        }
        let algo = a.en_hoyo || a.encima != Sel::Nada;
        let (r0, r1, c) = if algo { (7.0, 17.0, WHITE) } else { (5.0, 11.0, Color { a: 0.8, ..n1 }) };
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            // Con sombra, para que se vea también sobre las ventanas encendidas.
            draw_line(x + dx * r0, y + dy * r0, x + dx * (r1 + 1.5), y + dy * (r1 + 1.5), 6.0, Color { a: 0.55, ..BLACK });
            draw_line(x + dx * r0, y + dy * r0, x + dx * r1, y + dy * r1, 3.0, c);
        }
    }

    /// Nombre de lo que hay bajo el ratón.
    fn puntero(&self, a: &App, c: &Ciudad, w: f32, h: f32) {
        if a.encima == a.sel && !a.en_hoyo || a.volando() {
            return;
        }
        let (s, k) = match a.encima {
            Sel::Nada => match &c.hoyo {
                Some(h) if a.en_hoyo => (format!("..  {}", con("boton.volver_a", &[("nombre", &h.nombre)])), Color::new(1.0, 0.9, 0.7, 1.0)),
                _ => return,
            },
            Sel::Torre(t) => (c.torres[t].nombre.clone(), WHITE),
            e => {
                let e = c.entrada(e).unwrap();
                (mostrable(&e.nombre.to_string_lossy()), col(e.clase.color().map(|x| x as f32 / 255.0), 1.0))
            }
        };
        let s = recortar(&s, 48);
        let bw = self.ancho(&s, 24.0) + 16.0;
        let r = a.raton / escala();
        let x = (r.x + 18.0).min(w - bw - 10.0);
        let y = (r.y + 14.0).min(h - 40.0);
        draw_rectangle(x, y, bw, 28.0, FONDO);
        draw_rectangle_lines(x, y, bw, 28.0, 1.5, k);
        self.texto(&s, x + 8.0, y + 20.0, 24.0, k);
    }

    fn pulsables(&self, a: &App, n1: Color) {
        // Hay dimensiones muy oscuras: el texto, siempre más claro que el neón.
        let claro = Color::new(n1.r * 0.45 + 0.55, n1.g * 0.45 + 0.55, n1.b * 0.45 + 0.55, 1.0);
        for (b, r, s) in botones(a) {
            if matches!(b, Boton::Barra(_)) {
                continue;
            }
            let encima = a.sobre == Some(b);
            draw_rectangle(r.x, r.y, r.w, r.h, Color { a: 0.95, ..FONDO });
            if encima {
                draw_rectangle(r.x, r.y, r.w, r.h, Color { a: 0.45, ..n1 });
            }
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color { a: if encima { 1.0 } else { 0.75 }, ..n1 });
            let tam = if r.h > 36.0 { 32.0 } else { 24.0 };
            let (cy, y) = (r.y + r.h * 0.5, r.y + r.h * 0.5 + tam * 0.21);
            let c = if encima { WHITE } else { claro };
            if b == Boton::Volver {
                draw_triangle(vec2(r.x + 12.0, cy), vec2(r.x + 26.0, cy - 9.0), vec2(r.x + 26.0, cy + 9.0), c);
                self.texto(&s, r.x + 36.0, y, tam, c);
            } else {
                self.centrado(&s, r.x + r.w * 0.5, y, tam, c);
            }
        }
    }

    /// Rótulos de vídeo doméstico alrededor de la pantalla gigante.
    fn cine(&self, a: &App, p: &Proyeccion, w: f32, h: f32, n1: Color) {
        let base = base_mandos(w, h);
        draw_rectangle(0.0, base - 66.0, w, h - base + 66.0, FONDO);
        let blanco = Color::new(0.95, 1.0, 1.0, 1.0);
        let parpadea = (a.tiempo * 2.0) as i32 % 2 == 0;
        let estado = match p {
            _ if p.cerrando => ("", ""),
            _ if p.corre && p.sentido < 0.0 && p.nieve > 0.3 => (tr("video.rebobinando"), " <<"),
            _ if p.corre && p.sentido > 0.0 && p.nieve > 0.3 => (tr("video.avance"), " >>"),
            _ if !p.hay_imagen => (if parpadea { tr("video.buscando") } else { "" }, ""),
            _ if !p.corre => (tr("video.foto"), ""),
            _ if p.fin => (tr("video.fin"), ""),
            _ if p.pausa => (if parpadea { tr("video.pausa") } else { "" }, ""),
            _ => (tr("video.play"), ""),
        };
        let rueda = !p.cerrando && p.corre && p.hay_imagen && !p.fin && !p.pausa && estado.1.is_empty();
        let estado = &[estado.0, estado.1].concat();
        let ew = self.ancho(estado, 40.0);
        let x = w - 28.0 - ew;
        // Sombra dura, como los títulos de las cámaras de vídeo.
        self.texto(estado, x + 2.0, 50.0, 40.0, BLACK);
        self.texto(estado, x, 48.0, 40.0, blanco);
        if rueda {
            draw_triangle(vec2(x - 14.0, 37.0), vec2(x - 32.0, 27.0), vec2(x - 32.0, 47.0), blanco);
        }
        let hueco = ((w - 28.0 - 320.0 - 186.0) / (32.0 * self.av)).max(8.0) as usize;
        let nombre = recortar(&crate::ciudad::nombre_de(&p.ruta), hueco);
        // Detrás puede haber otros nombres, los de las ventanas.
        let x = 28.0 + self.ancho(tr("boton.volver"), 32.0) + 52.0;
        draw_rectangle(x - 8.0, 16.0, self.ancho(&nombre, 32.0) + 16.0, 40.0, FONDO);
        self.texto(&nombre, x, 45.0, 32.0, WHITE);
        if !p.corre || p.cerrando {
            return;
        }
        let r = barra(w, h);
        self.texto(&reloj(p.tiempo), 26.0, base - 44.0, 28.0, blanco);
        let Some(d) = p.dur() else { return };
        self.texto(&reloj(d), w - 26.0 - self.ancho("00:00:00", 28.0), base - 44.0, 28.0, Color { a: 0.8, ..blanco });
        draw_rectangle(r.x, r.y, r.w, r.h, Color { a: 0.18, ..n1 });
        // A trocitos, como los medidores de la época.
        let n = (r.w / 10.0) as usize;
        let lleno = (p.tiempo / d).clamp(0.0, 1.0) * n as f32;
        for i in 0..n {
            if (i as f32) < lleno {
                draw_rectangle(r.x + i as f32 * r.w / n as f32, r.y, r.w / n as f32 - 2.0, r.h, n1);
            }
        }
        if let Some(Boton::Barra(k)) = a.sobre {
            let x = r.x + r.w * k;
            draw_rectangle(x - 1.5, r.y - 5.0, 3.0, r.h + 10.0, WHITE);
            let s = reloj(d * k);
            draw_rectangle(x - 52.0, r.y - 36.0, 104.0, 28.0, FONDO);
            self.centrado(&s, x, r.y - 15.0, 28.0, WHITE);
        }
    }

    fn pie(&self, a: &App, w: f32, h: f32, n1: Color) {
        let s = tr(if a.agarrado {
            "mundo.pie_mirilla"
        } else if a.raton_libre {
            "mundo.pie_libre"
        } else {
            "mundo.pie_suelto"
        });
        let s = if self.ancho(s, 24.0) + 32.0 > w { tr("mundo.pie_corto") } else { s };
        draw_rectangle(0.0, h - 40.0, w, 40.0, FONDO);
        self.centrado(s, w * 0.5, h - 16.0, 24.0, Color { a: 0.8, ..n1 });
        if a.objetivo.is_some() && (a.tiempo * 3.0) as i32 % 3 != 0 {
            self.centrado(tr("mundo.piloto"), w * 0.5, h - 116.0, 32.0, n1);
        }
        self.aviso(a, w, h, n1);
    }

    fn aviso(&self, a: &App, w: f32, h: f32, n1: Color) {
        let Some(m) = &a.aviso else { return };
        let alfa = (4.5 - m.t).clamp(0.0, 1.0);
        let k = if m.alarma { Color::new(1.0, 0.3, 0.25, alfa) } else { Color { a: alfa, ..n1 } };
        let s = recortar(&mostrable(&m.texto), ((w - 80.0) / (32.0 * self.av)) as usize);
        let bw = self.ancho(&s, 32.0) + 44.0;
        self.marco((w - bw) * 0.5, h - 98.0, bw, 44.0, k);
        self.centrado(&s, w * 0.5, h - 67.0, 32.0, Color { a: alfa, ..WHITE });
    }

    fn buscador(&self, a: &App, c: &Ciudad, w: f32, n1: Color) {
        let Some(b) = &a.busqueda else { return };
        let bw = 760.0f32.min(w - 40.0);
        let (x, y) = ((w - bw) * 0.5, 104.0);
        let filas = b.resultados.len();
        let bh = 96.0 + filas as f32 * 27.0 + if filas > 0 { 12.0 } else { 0.0 };
        draw_rectangle(x, y, bw, bh, FONDO); // doble fondo: que se lea bien
        self.marco(x, y, bw, bh, n1);
        let cursor = if (a.tiempo * 3.0) as i32 % 2 == 0 { "_" } else { " " };
        let max = (((bw - 60.0) / (48.0 * self.av)) as usize).saturating_sub(1);
        let n = b.texto.chars().count();
        let visto: String = b.texto.chars().skip(n.saturating_sub(max)).collect();
        self.texto(&format!("> {}{cursor}", mostrable(&visto)), x + 18.0, y + 48.0, 48.0, WHITE);
        let estado = tr(if a.indice_listo { "mundo.rastreado" } else { "mundo.rastreando" });
        let s = if b.texto.trim().is_empty() {
            format!("{estado}  {}", contar("cuantos.senales", a.indice.len(), &[("nombre", &c.torres[0].nombre)]))
        } else {
            format!("{estado}  {}", contar("cuantos.coincidencias", b.total, &[("total", &a.indice.len())]))
        };
        self.texto(&s, x + 20.0, y + 80.0, 24.0, Color { a: 0.85, ..n1 });
        for (i, &r) in b.resultados.iter().enumerate() {
            let Some(e) = a.indice.get(r) else { continue };
            let yy = y + 114.0 + i as f32 * 27.0;
            if i == b.cursor {
                draw_rectangle(x + 10.0, yy - 20.0, bw - 20.0, 27.0, Color { a: 0.28, ..n1 });
            }
            let nombre = recortar(&crate::ciudad::nombre_de(&e.ruta), 34);
            let nombre = if e.dir { format!("{nombre}/") } else { nombre };
            let rel = e.ruta.strip_prefix(&c.ruta).unwrap_or(&e.ruta);
            let donde = rel.parent().map(|p| mostrable(&p.to_string_lossy())).unwrap_or_default();
            let k = if e.dir { col(Clase::Carpeta.color().map(|x| x as f32 / 255.0), 1.0) } else { WHITE };
            self.texto(&nombre, x + 20.0, yy, 24.0, k);
            let x2 = x + 20.0 + self.ancho(&nombre, 24.0) + 18.0;
            let cab = ((x + bw - 20.0 - x2) / (24.0 * self.av)).max(4.0) as usize;
            self.texto(&recortar(&donde, cab), x2, yy, 24.0, Color::new(0.6, 0.72, 0.85, 0.8));
        }
    }

    fn ayuda(&self, w: f32, h: f32, n1: Color) {
        let filas = [
            "ayuda.clic", "ayuda.enter", "ayuda.doble", "ayuda.retroceso", "ayuda.buscar",
            "ayuda.flechas", "ayuda.wasd", "ayuda.raton", "ayuda.esc", "ayuda.r", "ayuda.h",
            "ayuda.tc", "ayuda.m", "ayuda.n", "ayuda.o", "ayuda.f5", "ayuda.salir",
        ]
        .map(par);
        let largo = |f: fn(&(&str, &str)) -> usize| filas.iter().map(f).max().unwrap_or(0) as f32 * 24.0 * self.av;
        let col2 = 24.0 + largo(|f| f.0.chars().count()) + 28.0;
        let (bw, bh) = (col2 + largo(|f| f.1.chars().count()) + 24.0, 70.0 + filas.len() as f32 * 28.0);
        let (x, y) = ((w - bw) * 0.5, (h - bh) * 0.5);
        draw_rectangle(x, y, bw, bh, FONDO);
        self.marco(x, y, bw, bh, n1);
        self.texto(tr("ayuda.titulo"), x + 24.0, y + 38.0, 32.0, WHITE);
        for (i, (k, d)) in filas.iter().enumerate() {
            let yy = y + 74.0 + i as f32 * 28.0;
            self.texto(k, x + 24.0, yy, 24.0, n1);
            self.texto(d, x + col2, yy, 24.0, Color::new(0.85, 0.93, 1.0, 1.0));
        }
    }
}
