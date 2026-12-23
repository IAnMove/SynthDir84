//! Estado del programa: teclado, ratón, vuelos y saltos entre ciudades.

use crate::cine::{proyectable, Proyeccion, ESTILOS};
use crate::ciudad::{Ciudad, Estado, Sel};
use crate::escaner::{padre, plegar, Clase, Escaner, Foto, Hallazgo, Mensaje, Vista};
use crate::hud::Boton;
use crate::letras::{disfrazar, mostrable};
use crate::render::{curvar, Costura, Efectos, Modo, Ojo, Plato};
use crate::sinte::Efecto;
use crate::sonido::{Orden, Pista, Sonido};
use crate::tema::{huella, Tema, TEMAS};
use crate::idioma::{con, tr};
use crate::visor::VISUALES;
use crate::vuelo::{giro, Pose, Vuelo};
use macroquad::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

pub const RESULTADOS: usize = 9;
const DUR_INTRO: f32 = 3.6;
/// Lo que tarda el agujero negro en tragarse una ciudad, y los edificios de
/// la siguiente en brotar del suelo.
const DUR_TRAGAR: f32 = 1.45;
const DUR_NACER: f32 = 1.3;

pub enum Fase {
    /// Volando por la ciudad.
    Ciudad,
    /// Pasillo de datos mientras se lee el siguiente directorio.
    Tunel { t: f32, minimo: f32 },
}

/// Qué hacer cuando termine el vuelo en curso.
enum AlLlegar {
    Nada,
    Activar,
    Saltar,
}

/// Se ha dado la orden de cambiar de ciudad, pero aún estamos en la vieja.
struct Salto {
    modo: Modo,
    t: f32,
    /// Dónde se va a abrir el portal.
    meta: Vec3,
}

/// Lo que se ve de la ciudad vieja mientras se abre la nueva. Es puro
/// decorado: el programa ya está en la siguiente.
struct Transito {
    modo: Modo,
    /// None mientras la nueva se está leyendo: la vieja sigue en `App::ciudad`.
    ciudad: Option<Ciudad>,
    ojo: Ojo,
    vuelo: Option<Vuelo>,
    meta: Vec3,
    t: f32,
    dur: f32,
}

/// Qué hay que subir a la GPU antes del próximo fotograma.
#[derive(Clone, Copy, PartialEq)]
pub enum Obra {
    Nada,
    /// La ciudad ha cambiado y la de antes no hace falta.
    Nueva,
    /// Ídem, pero la de antes se sigue viendo al otro lado del portal.
    Relevo,
}

#[derive(Default)]
pub struct Busqueda {
    pub texto: String,
    pub resultados: Vec<usize>,
    pub total: usize,
    pub cursor: usize,
    sucia: bool,
    refresco: f32,
}

pub struct Aviso {
    pub texto: String,
    pub t: f32,
    pub alarma: bool,
}

pub struct App {
    pub esc: Escaner,
    pub ciudad: Option<Ciudad>,
    /// Hay que volver a subir la ciudad a la GPU.
    pub obra: Obra,
    pub fase: Fase,
    pub intro: bool,
    pub pose: Pose,
    vel: Vec3,
    alabeo: f32,
    fov: f32,
    vuelo: Option<Vuelo>,
    al_llegar: AlLlegar,
    salto: Option<Salto>,
    transito: Option<Transito>,
    /// Segundos desde que llegamos a esta ciudad.
    nace: f32,
    pub sel: Sel,
    pub encima: Sel,
    /// El ratón está sobre el agujero negro.
    pub en_hoyo: bool,
    pub raton: Vec2,
    arrastre: Option<(Vec2, f32)>,
    /// El ratón es nuestro: no se ve, y moverlo es mirar.
    pub agarrado: bool,
    /// Si lo queremos coger en cuanto se pueda. Esc lo suelta.
    quiere_raton: bool,
    /// Opción de arranque: no cogerlo nunca y mirar arrastrando.
    pub raton_libre: bool,
    /// La ventana tiene el foco.
    pub foco: bool,
    crudo: Vec2,
    /// Posición sin valor que queda al soltarlo, hasta que se mueva.
    congelado: Option<Vec2>,
    /// Lo que ha girado la vista desde el último vuelo.
    movido: f32,
    /// Hasta cuándo no hacer caso a los clics.
    sordo: f32,
    por_clic: bool,
    explicado: bool,
    pub vista: Option<Vista>,
    pub t_sel: f32,
    /// Ciudad ya leída, esperando a que acabe el túnel.
    llegada: Option<Result<Foto, (PathBuf, String)>>,
    /// Ruta a la que el piloto va saltando de ciudad en ciudad.
    pub objetivo: Option<PathBuf>,
    /// Torre que hay que reelegir al subir o refrescar.
    volver_a: Option<PathBuf>,
    /// Conservar la cámara (refrescos).
    quieto: bool,
    pub busqueda: Option<Busqueda>,
    pub indice: Vec<Hallazgo>,
    pub indice_listo: bool,
    indice_de: Option<(PathBuf, bool)>,
    pub ocultos: bool,
    pub tema: usize,
    pub crt: bool,
    pub ayuda: bool,
    pub aviso: Option<Aviso>,
    pub tiempo: f32,
    interferencia: f32,
    fogonazo: f32,
    completa: bool,
    /// En modo guion no se abre nada de verdad.
    pub simulado: bool,
    pub salir: bool,
    /// Cuándo se abrió algo por última vez.
    abierto: Option<Instant>,
    repeticion: Option<(KeyCode, f32)>,
    /// Foto o vídeo que se está viendo.
    pub cine: Option<Proyeccion>,
    /// Acabado de la pantalla: índice de `cine::ESTILOS`.
    pub estilo: usize,
    /// Qué dibuja la pantalla con las canciones: índice de `visor::VISUALES`.
    pub visual: usize,
    pub sonido: Sonido,
    /// La pista de vídeo que tiene ahora el hilo de audio.
    enchufada: Option<Arc<Pista>>,
    pub con_musica: bool,
    /// Todo en silencio.
    pub mudo: bool,
    pub volumen: f32,
    /// Para cambiar de pieza sin cambiar de sitio.
    tanda: u32,
    /// Botón de la interfaz bajo el ratón.
    pub sobre: Option<Boton>,
    /// Cuándo y dónde. None: con la mirilla.
    ultimo_clic: Option<(Instant, Option<Vec2>)>,
}

impl App {
    pub fn nueva(ruta: PathBuf, intro: bool) -> App {
        let a = App {
            esc: Escaner::nuevo(),
            ciudad: None,
            obra: Obra::Nada,
            fase: Fase::Tunel { t: 0.0, minimo: if intro { DUR_INTRO } else { 0.3 } },
            intro,
            pose: Pose { pos: vec3(0., 20., 80.), yaw: 0., pitch: 0. },
            vel: Vec3::ZERO,
            alabeo: 0.0,
            fov: 62.0,
            vuelo: None,
            al_llegar: AlLlegar::Nada,
            salto: None,
            transito: None,
            nace: 0.0,
            sel: Sel::Nada,
            encima: Sel::Nada,
            en_hoyo: false,
            raton: Vec2::ZERO,
            arrastre: None,
            agarrado: false,
            quiere_raton: true,
            raton_libre: false,
            foco: true,
            crudo: Vec2::ZERO,
            congelado: None,
            movido: 0.0,
            sordo: 0.0,
            por_clic: false,
            explicado: false,
            vista: None,
            t_sel: 0.0,
            llegada: None,
            objetivo: None,
            volver_a: None,
            quieto: false,
            busqueda: None,
            indice: vec![],
            indice_listo: false,
            indice_de: None,
            ocultos: false,
            tema: 0,
            crt: true,
            ayuda: false,
            aviso: None,
            tiempo: 0.0,
            interferencia: 0.0,
            fogonazo: 0.0,
            completa: false,
            simulado: false,
            salir: false,
            abierto: None,
            repeticion: None,
            cine: None,
            estilo: 0,
            visual: 0,
            sonido: Sonido::default(),
            enchufada: None,
            con_musica: true,
            mudo: false,
            volumen: 0.5,
            tanda: 0,
            sobre: None,
            ultimo_clic: None,
        };
        a.esc.pedir_foto(ruta, a.ocultos);
        a
    }

    pub fn avisar(&mut self, texto: impl Into<String>, alarma: bool) {
        self.aviso = Some(Aviso { texto: texto.into(), t: 0.0, alarma });
        if alarma {
            self.interferencia = self.interferencia.max(0.55);
            self.sonido.mandar(Orden::Efecto(Efecto::Error));
        }
    }

    /// Nada en marcha: ni vuelo, ni salto, ni índice a medias.
    pub fn en_reposo(&self) -> bool {
        matches!(self.fase, Fase::Ciudad)
            && self.vuelo.is_none()
            && self.salto.is_none()
            && self.transito.is_none()
            && self.cine.as_ref().is_none_or(|p| !p.cargando() && !p.cerrando)
            && self.nace > DUR_NACER
            && self.objetivo.is_none()
            && self.busqueda.as_ref().is_none_or(|b| self.indice_listo && !b.sucia)
    }

    pub fn volando(&self) -> bool {
        self.vuelo.is_some()
    }

    /// Un pelín de vaivén, como si flotáramos.
    fn flotar(&self, ojo: Ojo) -> Ojo {
        let t = self.tiempo;
        let vaiven = ojo.pose.derecha() * ((t * 0.6).sin() * 0.035) + Vec3::Y * ((t * 0.83).sin() * 0.03);
        Ojo { pose: Pose { pos: ojo.pose.pos + vaiven, ..ojo.pose }, ..ojo }
    }

    pub fn ojo(&self) -> Ojo {
        self.flotar(Ojo { pose: self.pose, alabeo: self.alabeo, fov: self.fov.to_radians() })
    }

    pub fn efectos(&self) -> Efectos {
        Efectos {
            tiempo: self.tiempo,
            interferencia: self.interferencia,
            fogonazo: self.fogonazo,
            crt: self.crt,
        }
    }

    /// Paleta de la dimensión en la que estamos.
    pub fn paleta(&self) -> Tema {
        TEMAS[self.tema].en(self.ciudad.as_ref().map_or(0, |c| c.dim))
    }

    /// Cuánto ha absorbido ya el agujero negro (0..1).
    pub fn tragado(&self) -> f32 {
        match &self.salto {
            Some(s) if s.modo == Modo::Tragar => (s.t / DUR_TRAGAR).min(1.0),
            _ => 0.0,
        }
    }

    pub fn plato(&self) -> Plato<'_> {
        Plato {
            ciudad: self.ciudad.as_ref(),
            ojo: self.ojo(),
            sel: self.sel,
            encima: self.encima,
            en_hoyo: self.en_hoyo,
            tema: self.paleta(),
            tunel: !matches!(self.fase, Fase::Ciudad),
            tragado: self.tragado(),
            nace: (self.nace / DUR_NACER).min(1.0),
            cine: self.cine.as_ref().map(|p| (p, self.estilo)),
        }
    }

    /// Si estamos cambiando de ciudad: cómo, y la que se queda atrás.
    pub fn costura(&self, aspecto: f32) -> Option<(Costura, Option<Plato<'_>>)> {
        let k = self.tragado();
        if k > 0.0 {
            let h = self.ciudad.as_ref()?.hoyo.as_ref()?;
            let ojo = self.ojo();
            // Aún a la espalda: nada que deformar.
            let (centro, z) = ojo.proyectar(h.pos, aspecto)?;
            let r0 = h.radio * (1.0 + k * 1.2) / (z * 2.0 * (ojo.fov * 0.5).tan());
            return Some((Costura { modo: Modo::Tragar, centro, radio: r0 + 3.0 * k.powi(5), avance: k }, None));
        }
        let t = self.transito.as_ref()?;
        let k = (t.t / t.dur).min(1.0);
        let ojo = self.flotar(t.ojo);
        let (centro, radio) = match t.modo {
            Modo::Portal => {
                let (c, z) = ojo.proyectar(t.meta, aspecto).unwrap_or((vec2(0.5, 0.5), 1.0));
                // Nace del tamaño de una ventana y acaba cubriéndolo todo.
                let r0 = (0.5 / (z * 2.0 * (ojo.fov * 0.5).tan())).min(0.4);
                (c.clamp(Vec2::splat(0.1), Vec2::splat(0.9)), r0 * (k * 6.0).min(1.0) + 2.3 * k.powf(2.4))
            }
            _ => (vec2(0.5, 0.5), 1.4 * k * k * (3.0 - 2.0 * k)),
        };
        let vieja = t.ciudad.as_ref().or(self.ciudad.as_ref());
        let plato = (t.modo == Modo::Portal).then(|| Plato {
            ciudad: vieja,
            ojo,
            sel: Sel::Nada,
            encima: Sel::Nada,
            en_hoyo: false,
            tema: TEMAS[self.tema].en(vieja.map_or(0, |c| c.dim)),
            tunel: false,
            tragado: 0.0,
            nace: 1.0,
            cine: None,
        });
        Some((Costura { modo: t.modo, centro, radio, avance: k }, plato))
    }

    // ------------------------------------------------------------ acciones --

    /// Elige algo y vuela hasta ello.
    pub fn elegir(&mut self, s: Sel) {
        self.cine = None;
        let Some(c) = &self.ciudad else { return };
        let fin = c.mirador(s, self.pose.pos);
        self.vuelo = Some(match (self.sel, s) {
            // Ventana de al lado en la misma fachada: saltito directo.
            (Sel::Ventana(t, a), Sel::Ventana(u, b))
                if t == u && c.torres[t].geo.situar(a).0 == c.torres[t].geo.situar(b).0 =>
            {
                let d = self.pose.pos.distance(fin.pos);
                let cerca = d < c.torres[t].geo.ancho + 8.0
                    && (self.pose.pos - c.torres[t].geo.ventana(b).0)
                        .dot(c.torres[t].geo.ventana(b).1)
                        > 1.0;
                if cerca {
                    Vuelo::recto(self.pose, fin, (0.22 + d * 0.03).min(1.0))
                } else {
                    Vuelo::por_calles(&c.plano, self.pose, fin)
                }
            }
            _ => Vuelo::por_calles(&c.plano, self.pose, fin),
        });
        self.al_llegar = AlLlegar::Nada;
        self.vel = Vec3::ZERO;
        self.movido = 0.0;
        self.marcar(s);
    }

    fn marcar(&mut self, s: Sel) {
        if self.sel != s {
            self.vista = None;
            self.t_sel = 0.0;
        }
        self.sel = s;
        if let (Sel::Ventana(..), Some(r)) = (s, self.ciudad.as_ref().and_then(|c| c.ruta_de(s))) {
            self.esc.pedir_vista(r);
        }
    }

    pub fn general(&mut self) {
        self.objetivo = None;
        self.elegir(Sel::Nada);
    }

    /// Entrar en un directorio o abrir un archivo.
    pub fn activar(&mut self) {
        let Some(c) = &self.ciudad else { return };
        let Some(ruta) = c.ruta_de(self.sel) else { return };
        if self.vuelo.is_some() {
            if !matches!(self.al_llegar, AlLlegar::Saltar) {
                self.al_llegar = AlLlegar::Activar;
            }
            return;
        }
        match self.sel {
            Sel::Nada => {}
            Sel::Torre(0) => self.avisar(tr("aviso.ya_dentro"), false),
            Sel::Torre(t) if c.torres[t].estado == Estado::Bloqueada => {
                self.avisar(tr("aviso.palabra_magica"), true)
            }
            Sel::Torre(_) => self.entrar(ruta),
            Sel::Ventana(t, i) => match c.torres[t].entradas[i].clase {
                Clase::Carpeta => self.entrar(ruta),
                Clase::Roto => self.avisar(tr("aviso.enlace_roto"), true),
                Clase::Especial => self.avisar(tr("aviso.especial"), true),
                Clase::Enlace if ruta.is_dir() => self.entrar(ruta),
                k => match proyectable(&ruta, k) {
                    Some(k) => self.proyectar(t, i, ruta, k),
                    None => {
                        self.abrir(&ruta);
                    }
                },
            },
        }
    }

    // ---------------------------------------------------------------- cine --

    /// Despliega la pantalla gigante delante de la ventana `i` de la torre `t`.
    fn proyectar(&mut self, t: usize, i: usize, ruta: PathBuf, clase: Clase) {
        let Some(c) = &self.ciudad else { return };
        let p = Proyeccion::nueva(ruta, clase, &c.torres[t].geo, i, self.ventana(), self.sonido.ritmo);
        let fin = p.butaca();
        let v = self.pose.pos - p.centro;
        self.vuelo = Some(if v.length() < 9.0 && v.dot(p.normal) > 0.5 {
            Vuelo::recto(self.pose, fin, 0.55)
        } else {
            Vuelo::por_calles(&c.plano, self.pose, fin)
        });
        self.al_llegar = AlLlegar::Nada;
        self.vel = Vec3::ZERO;
        self.cine = Some(p);
        self.sonido.mandar(Orden::Efecto(Efecto::Tele));
    }

    /// Proporción de la ventana. En las pruebas no hay ventana que valga.
    fn ventana(&self) -> f32 {
        if cfg!(test) { 16.0 / 9.0 } else { screen_width() / screen_height() }
    }

    /// Apaga la pantalla. La cámara vuelve a la ventana cuando se cierre del todo.
    pub fn apagar(&mut self) {
        if let Some(p) = self.cine.as_mut().filter(|p| !p.cerrando) {
            p.cerrar();
            self.sonido.mandar(Orden::Efecto(Efecto::Tele));
        }
    }

    /// Siguiente foto o vídeo del mismo edificio.
    pub fn otro(&mut self, sentido: i32) {
        let (Some(c), Sel::Ventana(t, i)) = (&self.ciudad, self.sel) else { return };
        let v = &c.torres[t].entradas;
        let n = v.len() as i32;
        let hallado = (1..n).map(|k| (i as i32 + sentido * k).rem_euclid(n) as usize).find_map(|j| {
            let r = c.torres[t].ruta.join(&v[j].nombre);
            proyectable(&r, v[j].clase).map(|k| (j, r, k))
        });
        match hallado {
            Some((j, r, k)) => {
                self.marcar(Sel::Ventana(t, j));
                self.proyectar(t, j, r, k);
            }
            None => self.avisar(tr("aviso.no_mas_cintas"), false),
        }
    }

    /// Lo que se está viendo, con el programa de siempre.
    pub fn sacar_fuera(&mut self) {
        if let Some(p) = &mut self.cine {
            p.poner_pausa(true);
            let r = p.ruta.clone();
            self.abrir(&r);
        }
    }

    /// Botón «volver»: apaga la pantalla o, si no hay, sube de directorio.
    pub fn volver(&mut self) {
        if self.cine.is_some() {
            self.apagar();
        } else {
            self.subir();
        }
    }

    pub fn cambiar_estilo(&mut self) {
        if self.cine.as_ref().is_some_and(|p| p.visor.is_some()) {
            self.visual = (self.visual + 1) % VISUALES.len();
        } else {
            self.estilo = (self.estilo + 1) % ESTILOS.len();
        }
    }

    pub fn pulsar(&mut self, b: Boton) {
        match (b, &mut self.cine) {
            (Boton::Volver, _) => self.volver(),
            (Boton::Pausa, Some(p)) => p.alternar_pausa(),
            (Boton::Barra(k), Some(p)) => {
                if let Some(d) = p.dur() {
                    p.ir_a(d * k);
                }
            }
            (Boton::Estilo, _) => self.cambiar_estilo(),
            (Boton::Sonido, _) => self.alternar_sonido(),
            (Boton::Fuera, _) => self.sacar_fuera(),
            (Boton::Anterior, _) => self.otro(-1),
            (Boton::Siguiente, _) => self.otro(1),
            _ => {}
        }
    }

    /// Calla o devuelve todo: música, efectos y vídeos.
    pub fn alternar_sonido(&mut self) {
        self.mudo = !self.mudo;
        self.sonido.mandar(Orden::Mudo(self.mudo));
        self.avisar(tr(if self.mudo { "aviso.sonido_no" } else { "aviso.sonido_si" }), false);
    }

    /// Solo la banda sonora.
    fn alternar_musica(&mut self) {
        self.con_musica = !self.con_musica;
        self.sonido.mandar(Orden::ConMusica(self.con_musica));
        self.avisar(tr(if self.con_musica { "aviso.musica_si" } else { "aviso.musica_no" }), false);
    }

    pub fn cambiar_volumen(&mut self, d: f32) {
        self.volumen = ((self.volumen + d) * 10.0).round().clamp(0.0, 10.0) / 10.0;
        self.sonido.mandar(Orden::Volumen(self.volumen));
        self.mudo = false;
        self.sonido.mandar(Orden::Mudo(false));
        self.avisar(con("aviso.volumen", &[("barras", &"|".repeat((self.volumen * 10.0).round() as usize))]), false);
    }

    /// La pieza de esta ciudad.
    fn ambientar(&self) {
        if let Some(c) = &self.ciudad {
            let semilla = huella(c.ruta.as_os_str().as_encoded_bytes()).wrapping_add(self.tanda);
            self.sonido.mandar(Orden::Musica(c.dim, semilla));
        }
    }

    fn mover_cine(&mut self, dt: f32) {
        let ventana = self.ventana();
        let t = self.paleta();
        if let Some(p) = &mut self.cine {
            match p.avanzar(dt, ventana, self.simulado, self.visual, [t.neon1, t.neon2]) {
                Err(e) => {
                    let r = p.ruta.clone();
                    self.elegir(self.sel);
                    if self.abrir(&r) {
                        self.avisar(con("aviso.abro_fuera", &[("motivo", &e)]), false);
                    }
                }
                Ok(()) if p.cerrando && p.abre <= 0.0 => {
                    // Solo si seguimos en la butaca: puede haberse ido volando.
                    let cerca = self.pose.pos.distance(p.butaca().pos) < 4.0;
                    self.cine = None;
                    if cerca && self.vuelo.is_none() {
                        self.elegir(self.sel);
                    }
                }
                Ok(()) => {}
            }
        }
        let quiere = self.cine.as_ref().and_then(|p| p.pista());
        if quiere.map(Arc::as_ptr) != self.enchufada.as_ref().map(Arc::as_ptr) {
            self.enchufada = quiere.cloned();
            self.sonido.mandar(Orden::Pista(self.enchufada.clone()));
        }
    }

    /// La foto de la ciudad puede estar desactualizada. Comprobamos también
    /// el destino de los enlaces antes de pasárselo a otra aplicación.
    fn abrir(&mut self, ruta: &Path) -> bool {
        let aviso = match ruta.metadata() {
            Ok(m) if m.is_file() => return self.lanzar(ruta),
            Ok(m) if !m.is_dir() => tr("aviso.especial"),
            Err(_) if ruta.is_symlink() => tr("aviso.enlace_roto"),
            _ => tr("aviso.ya_no_esta"),
        };
        self.avisar(aviso, true);
        false
    }

    fn lanzar(&mut self, ruta: &Path) -> bool {
        // Que un doble clic nervioso no lo abra dos veces.
        if self.abierto.is_some_and(|t| t.elapsed().as_secs_f32() < 0.8) {
            return false;
        }
        self.abierto = Some(Instant::now());
        let nombre = crate::ciudad::nombre_de(ruta);
        if self.simulado {
            println!("ABRIR {}", disfrazar(&ruta.to_string_lossy()));
        } else if let Err(e) = open::that_detached(ruta) {
            self.avisar(con("aviso.no_se_pudo", &[("motivo", &e)]), true);
            return false;
        }
        self.fogonazo = 0.25;
        self.avisar(con("aviso.descargando", &[("nombre", &nombre)]), false);
        true
    }

    /// Abre el directorio en el explorador aburrido de toda la vida.
    fn abrir_fuera(&mut self) {
        let Some(c) = &self.ciudad else { return };
        let ruta = match self.sel {
            Sel::Torre(t) => c.torres[t].ruta.clone(),
            Sel::Ventana(t, _) => c.torres[t].ruta.clone(),
            Sel::Nada => c.ruta.clone(),
        };
        if ruta.is_dir() {
            self.lanzar(&ruta);
        } else {
            self.avisar(tr("aviso.ya_no_esta"), true);
        }
    }

    /// Zambullida contra la fachada y salto a la ciudad de dentro.
    fn entrar(&mut self, ruta: PathBuf) {
        let Some(c) = &self.ciudad else { return };
        let meta = match self.sel {
            Sel::Ventana(t, i) => c.torres[t].geo.ventana(i).0,
            Sel::Torre(t) => {
                let g = &c.torres[t].geo;
                g.centro3((g.alto - 2.0).min(self.pose.pos.y))
            }
            Sel::Nada => self.pose.pos + self.pose.frente() * 10.0,
        };
        let d = (meta - self.pose.pos).normalize_or_zero();
        let fin = Pose::mirando(meta - d * 0.4, meta + d);
        self.vuelo = Some(Vuelo::recto(self.pose, fin, 0.95));
        self.saltar_a(ruta, None, Modo::Portal, meta);
    }

    pub fn subir(&mut self) {
        let Some(c) = &self.ciudad else { return };
        if !matches!(self.fase, Fase::Ciudad) || matches!(self.al_llegar, AlLlegar::Saltar) {
            return;
        }
        let Some(p) = padre(&c.ruta) else {
            self.avisar(tr("aviso.es_la_raiz"), true);
            return;
        };
        let aqui = c.ruta.clone();
        // Nos encaramos con el agujero y dejamos que venga él: así no hay que
        // esquivar edificios, que además ya no están.
        let hoyo = c.hoyo.as_ref().map_or(self.pose.pos + self.pose.frente() * 100.0, |h| h.pos);
        let pos = self.pose.pos + vec3(0.0, 9.0, 0.0) + (hoyo - self.pose.pos).normalize_or_zero() * 11.0;
        self.vuelo = Some(Vuelo::recto(self.pose, Pose::mirando(pos, hoyo), DUR_TRAGAR * 0.62).encarado());
        self.objetivo = None;
        self.saltar_a(p, Some(aqui), Modo::Tragar, hoyo);
    }

    /// Pide el directorio ya; el salto se dará cuando toque (ver `cruzar`).
    fn saltar_a(&mut self, ruta: PathBuf, volver_a: Option<PathBuf>, modo: Modo, meta: Vec3) {
        self.al_llegar = AlLlegar::Saltar;
        self.cine = None;
        if modo == Modo::Portal {
            self.sonido.mandar(Orden::Efecto(Efecto::Portal));
        }
        self.salto = Some(Salto { modo, t: 0.0, meta });
        self.encima = Sel::Nada;
        self.en_hoyo = false;
        self.llegada = None;
        self.volver_a = volver_a;
        self.quieto = false;
        self.busqueda = None;
        self.olvidar_indice_a_medias();
        self.esc.pedir_foto(ruta, self.ocultos);
    }

    /// Se abre la boca del portal, o salimos por el fondo del agujero. Si la
    /// ciudad nueva no está leída todavía, al otro lado se ve el túnel.
    fn cruzar(&mut self) {
        let Some(s) = self.salto.take() else { return };
        let portal = s.modo == Modo::Portal;
        if !portal {
            self.sonido.mandar(Orden::Efecto(Efecto::Estampido));
        }
        self.transito = Some(Transito {
            modo: if portal { Modo::Portal } else { Modo::Salir },
            ciudad: None,
            ojo: Ojo { pose: self.pose, alabeo: self.alabeo, fov: self.fov.to_radians() },
            vuelo: self.vuelo.take(),
            meta: s.meta,
            t: 0.0,
            // Con el piloto cruzando varias ciudades, sin ceremonias.
            dur: if self.objetivo.is_some() { 0.6 } else if portal { 0.95 } else { 0.8 },
        });
        self.al_llegar = AlLlegar::Nada;
        self.fase = Fase::Tunel { t: 0.0, minimo: 0.0 };
    }

    /// Pedir otra foto para el rastreo en curso. Un índice cortado no vale:
    /// si volvemos a esta ciudad hay que rastrearla de nuevo.
    fn olvidar_indice_a_medias(&mut self) {
        if !self.indice_listo {
            self.indice_de = None;
        }
    }

    pub fn refrescar(&mut self) {
        let Some(c) = &self.ciudad else { return };
        if !matches!(self.fase, Fase::Ciudad) {
            return;
        }
        self.volver_a = c.ruta_de(self.sel);
        self.quieto = true;
        self.cine = None;
        self.transito = None;
        self.llegada = None;
        self.vuelo = None;
        self.al_llegar = AlLlegar::Nada;
        self.busqueda = None;
        self.indice_de = None;
        self.esc.pedir_foto(c.ruta.clone(), self.ocultos);
        self.fase = Fase::Tunel { t: 0.0, minimo: 0.15 };
    }

    fn llegar(&mut self, r: Result<Foto, (PathBuf, String)>) {
        self.fase = Fase::Ciudad;
        self.intro = false;
        let foto = match r {
            Ok(f) => f,
            Err((ruta, e)) => {
                self.objetivo = None;
                self.transito = None;
                self.avisar(con("aviso.denegado", &[("nombre", &crate::ciudad::nombre_de(&ruta)), ("motivo", &e)]), true);
                if let Some(c) = &self.ciudad {
                    // Rebotamos contra la fachada en la que nos habíamos metido.
                    self.pose.pos = c.expulsar(self.pose.pos);
                    self.sel = Sel::Nada;
                    self.elegir(Sel::Nada);
                    return;
                }
                // Al arrancar no hay ciudad a la que volver: probamos más arriba.
                if let Some(p) = padre(&ruta) {
                    self.fase = Fase::Tunel { t: 0.0, minimo: 0.3 };
                    self.esc.pedir_foto(p, self.ocultos);
                    return;
                }
                Foto { ruta, archivos: vec![], dirs: vec![], recortado: false }
            }
        };
        let c = Ciudad::nueva(foto);
        if c.recortada {
            self.avisar(tr("aviso.megalopolis"), false);
        }
        let quieto = std::mem::take(&mut self.quieto);
        if !quieto {
            self.pose = c.llegada();
            self.nace = 0.0;
            // El fogonazo es para cuando no hay portal que mirar.
            self.fogonazo = if self.transito.is_some() { 0.12 } else { 0.8 };
        }
        self.sel = Sel::Nada;
        self.encima = Sel::Nada;
        self.vista = None;
        self.vel = Vec3::ZERO;
        let volver = self.volver_a.take().map(|r| c.localizar(&r)).unwrap_or(Sel::Nada);
        self.pose.pos = c.expulsar(self.pose.pos);
        let vieja = self.ciudad.replace(c);
        self.ambientar();
        self.obra = Obra::Nueva;
        if let Some(t) = self.transito.as_mut().filter(|t| t.modo == Modo::Portal) {
            t.ciudad = vieja;
            self.obra = Obra::Relevo;
        }
        if self.objetivo.is_some() {
            self.seguir_objetivo();
        } else if quieto {
            self.marcar(volver);
        } else if let Sel::Torre(t) = volver {
            // Al subir aparecemos sobre la torre de la que salimos.
            let c = self.ciudad.as_ref().unwrap();
            let g = &c.torres[t].geo;
            self.pose = Pose::mirando(
                g.centro3(c.plano.alto_max + 45.0) + vec3(0.0, 0.0, 30.0),
                g.centro3(g.alto),
            );
            self.elegir(volver);
        } else {
            self.elegir(Sel::Nada);
        }
    }

    /// Pone rumbo a una ruta, aunque haya que cruzar varias ciudades.
    pub fn volar_a(&mut self, ruta: PathBuf) {
        self.busqueda = None;
        self.objetivo = Some(ruta);
        self.seguir_objetivo();
    }

    fn seguir_objetivo(&mut self) {
        let (Some(c), Some(o)) = (&self.ciudad, &self.objetivo) else { return };
        let s = c.localizar(o);
        if s != Sel::Nada {
            self.objetivo = None;
            self.elegir(s);
        } else if let Some(t) = c.puerta_hacia(o) {
            self.elegir(Sel::Torre(t));
            self.al_llegar = AlLlegar::Activar;
        } else {
            self.objetivo = None;
            self.elegir(Sel::Nada);
            self.avisar(tr("aviso.ya_no_esta"), true);
        }
    }

    // ------------------------------------------------------------ búsqueda --

    pub fn abrir_busqueda(&mut self) {
        let Some(c) = &self.ciudad else { return };
        if !matches!(self.fase, Fase::Ciudad) || matches!(self.al_llegar, AlLlegar::Saltar) {
            return;
        }
        let clave = (c.ruta.clone(), self.ocultos);
        self.cine = None;
        if self.indice_de.as_ref() != Some(&clave) {
            self.indice.clear();
            self.indice_listo = false;
            self.esc.pedir_indice(clave.0.clone(), clave.1);
            self.indice_de = Some(clave);
        }
        self.busqueda = Some(Busqueda::default());
    }

    pub fn teclear(&mut self, ch: char) {
        if let Some(b) = &mut self.busqueda {
            if !ch.is_control() && b.texto.chars().count() < 60 {
                b.texto.push(ch);
                b.sucia = true;
            }
        }
    }

    fn filtrar(&mut self, dt: f32) {
        let Some(b) = &mut self.busqueda else { return };
        b.refresco -= dt;
        if !(b.sucia && b.refresco <= 0.0) {
            return;
        }
        b.sucia = false;
        // Con el índice a medias no hace falta filtrar en cada fotograma.
        b.refresco = if self.indice_listo { 0.0 } else { 0.2 };
        let q = plegar(b.texto.trim());
        b.resultados.clear();
        b.total = 0;
        b.cursor = 0;
        if q.is_empty() {
            return;
        }
        let mut v: Vec<(u32, usize)> = vec![];
        for (n, h) in self.indice.iter().enumerate() {
            let Some(p) = h.plano.find(&q) else { continue };
            let clase = match (p, h.plano.len() == q.len()) {
                (0, true) => 0,
                (0, false) => 1,
                _ => 2,
            };
            v.push((clase * 1_000_000 + h.hondo as u32 * 1000 + h.plano.len().min(999) as u32, n));
        }
        b.total = v.len();
        // A igual puntuación, por orden alfabético. Puede haber cientos de miles
        // de coincidencias: apartamos las que se ven y solo ordenamos esas.
        let nombre = |n: usize| &self.indice[n].plano;
        let orden = |a: &(u32, usize), b: &(u32, usize)| {
            a.0.cmp(&b.0).then_with(|| nombre(a.1).cmp(nombre(b.1))).then(a.1.cmp(&b.1))
        };
        if v.len() > RESULTADOS {
            v.select_nth_unstable_by(RESULTADOS, orden);
            v.truncate(RESULTADOS);
        }
        v.sort_unstable_by(orden);
        b.resultados.extend(v.iter().map(|x| x.1));
    }

    pub fn confirmar_busqueda(&mut self) {
        // Enter puede llegar antes que el refresco de la lista: la ponemos al
        // día, o volaríamos al resultado de lo que había escrito antes.
        if let Some(b) = &mut self.busqueda {
            b.refresco = 0.0;
        }
        self.filtrar(0.0);
        let Some(b) = &self.busqueda else { return };
        match b.resultados.get(b.cursor) {
            Some(&i) => {
                let r = self.indice[i].ruta.clone();
                self.avisar(con("aviso.localizado", &[("nombre", &crate::ciudad::nombre_de(&r))]), false);
                self.volar_a(r);
            }
            None if !self.indice_listo => self.avisar(tr("aviso.aun_rastreando"), false),
            None => self.avisar(tr("aviso.sin_senal"), true),
        }
    }

    // ------------------------------------------------------------- entrada --

    fn repite(&mut self, k: KeyCode) -> bool {
        if is_key_pressed(k) {
            self.repeticion = Some((k, 0.32));
            return true;
        }
        if let Some((r, t)) = &mut self.repeticion {
            if *r == k {
                if !is_key_down(k) {
                    self.repeticion = None;
                } else if *t <= 0.0 {
                    *t = 0.07;
                    return true;
                }
            }
        }
        false
    }

    /// ¿Toca tener cogido el ratón? Con la pantalla encendida hay botones y
    /// barra de tiempo, así que ahí va suelto. Y sin foco no es nuestro.
    fn toca_agarrar(&self) -> bool {
        let cine = self.cine.as_ref().is_some_and(|p| !p.cerrando);
        self.quiere_raton && !self.raton_libre && self.foco && !cine && self.ciudad.is_some()
    }

    fn agarrar(&mut self) {
        let toca = self.toca_agarrar();
        if toca == self.agarrado {
            return;
        }
        self.agarrado = toca;
        set_cursor_grab(toca);
        show_mouse(!toca);
        self.arrastre = None;
        self.congelado = (!toca).then_some(self.crudo);
        // El clic que cierra la pantalla o devuelve el foco no era para la ciudad.
        if toca && !std::mem::take(&mut self.por_clic) {
            self.sordo = self.tiempo + 0.45;
        }
        if toca && self.aviso.as_ref().is_some_and(|a| a.texto == tr("aviso.raton_suelto")) {
            self.aviso = None; // ya no es verdad
        }
        if toca && !std::mem::replace(&mut self.explicado, true) {
            self.avisar(tr("aviso.raton_cogido"), false);
        }
    }

    pub fn entrada(&mut self, dt: f32) {
        if let Some((_, t)) = &mut self.repeticion {
            *t -= dt;
        }
        let tam = vec2(screen_width(), screen_height());
        let crudo = Vec2::from(mouse_position());
        let d = (crudo - std::mem::replace(&mut self.crudo, crudo)).clamp_length_max(400.0);
        self.agarrar();
        self.congelado = self.congelado.filter(|c| *c == crudo);
        let en_medio = self.agarrado || self.congelado.is_some();
        self.raton = if en_medio { tam * 0.5 } else { curvar(crudo / tam, self.crt) * tam };
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper);

        if ctrl && is_key_pressed(KeyCode::Q) {
            self.salir = true;
        }
        if is_key_pressed(KeyCode::F11) {
            self.completa = !self.completa;
            set_fullscreen(self.completa);
        }
        if is_key_pressed(KeyCode::F1) {
            self.ayuda = !self.ayuda;
        }
        if self.intro && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Space)) {
            if let Fase::Tunel { minimo, .. } = &mut self.fase {
                *minimo = 0.0;
            }
        }

        let suelto = !self.agarrado && self.arrastre.is_none();
        self.sobre = if suelto { crate::hud::boton_en(self, self.raton / crate::hud::escala()) } else { None };
        if let Some(b) = self.sobre.filter(|_| is_mouse_button_pressed(MouseButton::Left)) {
            self.pulsar(b);
            return;
        }

        // Con el buscador abierto el teclado es suyo.
        if self.busqueda.is_some() {
            self.entrada_busqueda();
            return;
        }
        while let Some(ch) = get_char_pressed() {
            // Por carácter: cada teclado tiene el + y el - en un sitio.
            match ch {
                '+' => self.cambiar_volumen(0.1),
                '-' => self.cambiar_volumen(-0.1),
                _ => {}
            }
        }
        if is_key_pressed(KeyCode::Tab) || (ctrl && is_key_pressed(KeyCode::F)) {
            self.abrir_busqueda();
            return;
        }
        // En cualquier momento, también en el arranque.
        if !ctrl && is_key_pressed(KeyCode::M) {
            if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                self.alternar_musica();
            } else {
                self.alternar_sonido();
            }
        }
        if ctrl || !matches!(self.fase, Fase::Ciudad) || matches!(self.al_llegar, AlLlegar::Saltar) {
            return;
        }

        if is_key_pressed(KeyCode::T) {
            self.cambiar_tema(self.tema + 1);
        }
        if is_key_pressed(KeyCode::C) {
            self.crt = !self.crt;
        }
        if is_key_pressed(KeyCode::N) {
            self.tanda = self.tanda.wrapping_add(1);
            self.ambientar();
            self.avisar(tr("aviso.otra_pieza"), false);
        }
        if self.cine.as_ref().is_some_and(|p| !p.cerrando) {
            self.entrada_cine();
            self.mirar(crudo, tam);
            self.volar_a_mano(dt);
            return;
        }

        if is_key_pressed(KeyCode::Escape) {
            if self.ayuda {
                self.ayuda = false;
            } else if self.agarrado {
                self.quiere_raton = false;
                self.avisar(tr("aviso.raton_suelto"), false);
            } else if self.vuelo.is_some() {
                self.frenar();
            } else {
                self.marcar(Sel::Nada);
            }
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.activar();
        }
        if is_key_pressed(KeyCode::Backspace) {
            self.subir();
            return;
        }
        if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Home) {
            self.general();
        }
        if is_key_pressed(KeyCode::F5) {
            self.refrescar();
            return;
        }
        if is_key_pressed(KeyCode::H) {
            self.ocultos = !self.ocultos;
            self.avisar(tr(if self.ocultos { "aviso.ocultos_si" } else { "aviso.ocultos_no" }), false);
            self.refrescar();
            return;
        }
        if is_key_pressed(KeyCode::O) {
            self.abrir_fuera();
        }

        self.flechas();
        if self.agarrado {
            let pulsa = |b| is_mouse_button_pressed(b);
            self.mirilla(d, pulsa(MouseButton::Left), pulsa(MouseButton::Right));
        } else {
            self.mirar(crudo, tam);
        }
        self.volar_a_mano(dt);
    }

    /// Teclas con la pantalla encendida.
    fn entrada_cine(&mut self) {
        if is_key_pressed(KeyCode::Escape) && self.ayuda {
            self.ayuda = false;
        } else if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Backspace) {
            self.apagar();
            return;
        }
        if is_key_pressed(KeyCode::V) {
            self.cambiar_estilo();
        }
        if is_key_pressed(KeyCode::O) {
            self.sacar_fuera();
        }
        if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Home) {
            self.general();
            return;
        }
        let largo = if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) { 60.0 } else { 10.0 };
        let lado = self.repite(KeyCode::Right) as i32 - self.repite(KeyCode::Left) as i32;
        let otro = is_key_pressed(KeyCode::Down) as i32 - is_key_pressed(KeyCode::Up) as i32;
        let Some(p) = &mut self.cine else { return };
        if [KeyCode::Space, KeyCode::Enter, KeyCode::KpEnter].iter().any(|&k| is_key_pressed(k)) {
            p.alternar_pausa();
        }
        if otro != 0 {
            self.otro(otro);
        } else if lado != 0 && p.corre {
            p.saltar(lado as f32 * largo);
        } else if lado != 0 {
            self.otro(lado);
        }
    }

    pub fn cambiar_tema(&mut self, n: usize) {
        self.tema = n % TEMAS.len();
        self.obra = Obra::Nueva;
        self.avisar(con("aviso.paleta", &[("nombre", &tr(TEMAS[self.tema].nombre))]), false);
    }

    fn entrada_busqueda(&mut self) {
        while let Some(ch) = get_char_pressed() {
            // El carácter de la propia combinación que abrió el buscador.
            if !is_key_down(KeyCode::LeftControl) && !is_key_down(KeyCode::RightControl) {
                self.teclear(ch);
            }
        }
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Tab) {
            self.busqueda = None;
            return;
        }
        let borrar = self.repite(KeyCode::Backspace);
        let baja = self.repite(KeyCode::Down) as usize;
        let sube = self.repite(KeyCode::Up) as usize;
        let Some(b) = &mut self.busqueda else { return };
        if borrar {
            b.texto.pop();
            b.sucia = true;
        }
        if !b.resultados.is_empty() {
            let n = b.resultados.len();
            b.cursor = (b.cursor + baja + n - sube) % n;
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
            self.confirmar_busqueda();
        }
    }

    /// Con algo elegido, las flechas pasan a la ventana o torre de al lado.
    fn flechas(&mut self) {
        let (mut dx, mut dy) = (0i32, 0i32);
        for (k, x, y) in [
            (KeyCode::Left, -1, 0),
            (KeyCode::Right, 1, 0),
            (KeyCode::Up, 0, -1),
            (KeyCode::Down, 0, 1),
        ] {
            if self.repite(k) {
                dx += x;
                dy += y;
            }
        }
        if (dx, dy) == (0, 0) {
            return;
        }
        let Some(c) = &self.ciudad else { return };
        let s = vecina(c, self.sel, dx, dy);
        if s != self.sel {
            self.objetivo = None;
            self.elegir(s);
        }
    }

    fn frenar(&mut self) {
        self.vuelo = None;
        self.objetivo = None;
        self.al_llegar = AlLlegar::Nada;
    }

    /// Recién llegados a algo, un clic es para ello aunque la mirilla no caiga
    /// justo encima. Se pierde en cuanto se mira a otro lado.
    pub fn fijada(&self) -> bool {
        self.sel != Sel::Nada && (self.vuelo.is_some() || self.movido < 25.0)
    }

    /// Con el ratón cogido: `d` es lo que se ha movido, y pulsar es para lo que
    /// haya en el centro.
    fn mirilla(&mut self, d: Vec2, pulsa: bool, vuelve: bool) {
        const GIRO: f32 = 0.0016;
        if self.vuelo.is_none() && d != Vec2::ZERO {
            self.pose.yaw += d.x * GIRO;
            self.pose.pitch = (self.pose.pitch - d.y * GIRO).clamp(-1.5, 1.5);
            self.movido += d.length();
        }
        let (pos, rayo) = (self.pose.pos, self.pose.frente());
        let fijada = self.fijada();
        (self.encima, self.en_hoyo) = match &self.ciudad {
            _ if fijada => (self.sel, false),
            Some(c) => (c.apuntar(pos, rayo), c.apunta_al_hoyo(pos, rayo)),
            None => (Sel::Nada, false),
        };
        if self.tiempo < self.sordo {
            return;
        }
        if vuelve {
            return self.volver();
        }
        if !pulsa || self.es_doble(None) && self.doble_clic() {
            return;
        }
        if fijada {
            self.activar();
        } else if self.en_hoyo {
            self.subir();
        } else {
            self.pinchar(self.encima);
        }
    }

    /// Apunta un clic y dice si es el segundo de un doble.
    fn es_doble(&mut self, donde: Option<Vec2>) -> bool {
        let previo = self.ultimo_clic.replace((Instant::now(), donde));
        previo.is_some_and(|(t, p)| {
            t.elapsed().as_secs_f32() < 0.4 && p.zip(donde).is_none_or(|(p, q)| p.distance(q) < 8.0)
        })
    }

    /// Con el ratón suelto: puntero de siempre, y arrastrar es mirar.
    fn mirar(&mut self, crudo: Vec2, tam: Vec2) {
        let ojo = self.ojo();
        let rayo = ojo.rayo(self.raton / tam, tam.x / tam.y);
        if self.sobre.is_some() {
            (self.encima, self.en_hoyo) = (Sel::Nada, false);
            return;
        }
        let cine = self.cine.as_ref().map(|p| p.apunta(ojo.pose.pos, rayo));
        (self.encima, self.en_hoyo) = match (&self.ciudad, self.arrastre) {
            (Some(c), None) if cine.is_none() => {
                (c.apuntar(ojo.pose.pos, rayo), c.apunta_al_hoyo(ojo.pose.pos, rayo))
            }
            _ => (Sel::Nada, false),
        };
        let botones = [MouseButton::Left, MouseButton::Right];
        if botones.iter().any(|&b| is_mouse_button_pressed(b)) {
            self.arrastre = Some((crudo, 0.0));
        }
        let Some((antes, hecho)) = self.arrastre else { return };
        let d = crudo - antes;
        let hecho = hecho + d.length();
        self.arrastre = Some((crudo, hecho));
        if hecho > 6.0 && d != Vec2::ZERO {
            if self.vuelo.is_some() {
                self.frenar();
            }
            // Arrastrar es girar la cabeza.
            let k = self.fov.to_radians() / tam.y * 1.5;
            self.pose.yaw += d.x * k;
            self.pose.pitch = (self.pose.pitch - d.y * k).clamp(-1.5, 1.5);
        }
        if !botones.iter().any(|&b| is_mouse_button_down(b)) {
            self.arrastre = None;
            if hecho <= 6.0 && is_mouse_button_released(MouseButton::Right) {
                self.ultimo_clic = None;
                return self.volver();
            }
            if hecho <= 6.0 && is_mouse_button_released(MouseButton::Left) {
                // Fuera de la pantalla es apagarla, aunque pinche dos veces: que
                // un clic nervioso no acabe abriendo el archivo fuera.
                // Salvo que el primero fuera el que la encendió, con la mirilla.
                let de_mirilla = matches!(self.ultimo_clic, Some((_, None)));
                let doble = self.es_doble(Some(crudo));
                let fuera = cine == Some(false) || self.cine.as_ref().is_some_and(|p| p.cerrando);
                if fuera && !(doble && de_mirilla) {
                    self.ultimo_clic = None;
                    return self.apagar();
                }
                if doble && self.doble_clic() {
                    return;
                }
                if cine == Some(true) {
                    return self.sacar_fuera();
                }
                // Un clic en la ciudad vuelve a coger el ratón.
                (self.quiere_raton, self.por_clic) = (true, !self.raton_libre);
                if let Some(c) = &self.ciudad {
                    if c.apunta_al_hoyo(ojo.pose.pos, rayo) {
                        self.subir();
                    } else {
                        let s = c.apuntar(ojo.pose.pos, rayo);
                        self.pinchar(s);
                    }
                }
            }
        }
    }

    /// Doble clic en un archivo: fuera del programa, sea lo que sea. El primero
    /// de los dos clics puede haber echado a volar o encendido la pantalla.
    pub fn doble_clic(&mut self) -> bool {
        let Some(c) = &self.ciudad else { return false };
        let (Some(e), Some(ruta)) = (c.entrada(self.sel), c.ruta_de(self.sel)) else { return false };
        if matches!(e.clase, Clase::Carpeta | Clase::Roto | Clase::Especial) || !ruta.is_file() {
            return false;
        }
        self.apagar();
        self.abrir(&ruta);
        true
    }

    /// Primer clic: volar hasta allí. Segundo: entrar o abrir.
    pub fn pinchar(&mut self, s: Sel) {
        self.objetivo = None;
        if s == Sel::Nada {
            self.marcar(Sel::Nada);
        } else if s == self.sel {
            self.activar();
        } else {
            self.sonido.mandar(Orden::Efecto(Efecto::Toque));
            self.elegir(s);
        }
    }

    fn volar_a_mano(&mut self, dt: f32) {
        let eje = |a: &[KeyCode], b: &[KeyCode]| {
            a.iter().any(|&k| is_key_down(k)) as i32 as f32 - b.iter().any(|&k| is_key_down(k)) as i32 as f32
        };
        let adelante = eje(&[KeyCode::W], &[KeyCode::S]);
        let lado = eje(&[KeyCode::D], &[KeyCode::A]);
        // Con la pantalla encendida, el espacio es la pausa.
        let sube: &[KeyCode] = if self.cine.is_some() { &[KeyCode::E] } else { &[KeyCode::E, KeyCode::Space] };
        let alto = eje(sube, &[KeyCode::Q]);
        let rueda = mouse_wheel().1;
        let quiere = self.pose.frente() * adelante + self.pose.derecha() * lado + Vec3::Y * alto;
        if quiere != Vec3::ZERO || rueda != 0.0 {
            self.movido = f32::INFINITY;
            if self.vuelo.is_some() {
                self.frenar();
            }
            self.vel += self.pose.frente() * (rueda.clamp(-3.0, 3.0) * 14.0);
        }
        let turbo = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let v = if turbo { 85.0 } else { 26.0 };
        let meta = quiere.normalize_or_zero() * v;
        self.vel += (meta - self.vel) * (1.0 - (-dt * 5.0).exp());
        if self.vuelo.is_none() && self.vel.length() > 0.02 {
            self.pose.pos += self.vel * dt;
            if let Some(c) = &self.ciudad {
                let lim = (c.plano.r as f32 + 2.0) * crate::plano::PASO + 250.0;
                self.pose.pos = self.pose.pos.clamp(vec3(-lim, 0.0, -lim), vec3(lim, 320.0, lim));
                self.pose.pos = c.expulsar(self.pose.pos);
            }
        }
    }

    // ---------------------------------------------------------------- reloj --

    pub fn avanzar(&mut self, dt: f32) {
        self.tiempo += dt;
        self.t_sel += dt;
        let meta = match &self.salto {
            Some(s) if s.modo == Modo::Tragar => 0.35 * self.tragado(),
            Some(_) => 0.3,
            None => 0.0,
        };
        self.interferencia += (meta - self.interferencia) * (1.0 - (-dt * 4.0).exp());
        self.fogonazo *= (-dt * 3.5).exp();
        if let Some(a) = &mut self.aviso {
            a.t += dt;
            if a.t > 4.5 {
                self.aviso = None;
            }
        }
        self.escuchar();
        self.filtrar(dt);
        self.mover_cine(dt);

        // Vuelo automático.
        let antes = self.pose;
        if let Some(v) = &mut self.vuelo {
            let (p, fin) = v.avanzar(dt);
            self.pose = p;
            if fin {
                self.vuelo = None;
                if matches!(self.al_llegar, AlLlegar::Activar) {
                    self.al_llegar = AlLlegar::Nada;
                    self.activar();
                }
            }
        }
        // Saltos entre ciudades.
        self.nace += dt;
        if let Some(s) = &mut self.salto {
            s.t += dt;
            let espera = match s.modo {
                Modo::Portal => 0.34,
                _ => DUR_TRAGAR,
            };
            if s.t >= espera {
                self.cruzar();
            }
        }
        if let Some(t) = &mut self.transito {
            t.t += dt;
            if let Some(v) = &mut t.vuelo {
                t.ojo.pose = v.avanzar(dt).0;
            }
            if t.t >= t.dur {
                self.transito = None;
            }
        }
        // Alabeo en las curvas y campo de visión según la velocidad.
        let vel = (self.pose.pos - antes.pos).length() / dt.max(1e-4);
        let vg = giro(antes.yaw, self.pose.yaw) / dt.max(1e-4);
        let k = 1.0 - (-dt * 4.0).exp();
        let banqueo = if self.volando() { (vg * 0.14).clamp(-0.26, 0.26) } else { 0.0 };
        self.alabeo += (banqueo - self.alabeo) * k;
        self.fov += (62.0 + (vel * 0.16).min(20.0) - self.fov) * k;
        self.sonido.mandar(Orden::Ambiente((vel / 60.0).min(1.0), self.tragado()));

        if let Fase::Tunel { t, minimo } = &mut self.fase {
            *t += dt;
            if *t >= *minimo {
                if let Some(r) = self.llegada.take() {
                    self.llegar(r);
                }
            }
        }
    }

    fn escuchar(&mut self) {
        while let Ok(m) = self.esc.rx.try_recv() {
            match m {
                Mensaje::Foto(g, r) if g == self.esc.gen_foto.load(Ordering::Relaxed) => {
                    self.llegada = Some(r);
                }
                Mensaje::Indice(g, lote, fin) if g == self.esc.gen_indice.load(Ordering::Relaxed) => {
                    self.indice.extend(lote);
                    self.indice_listo = fin;
                    if let Some(b) = &mut self.busqueda {
                        // No movemos la lista si ya está eligiendo en ella.
                        b.sucia |= b.cursor == 0;
                    }
                }
                Mensaje::Vista(g, mut v) if g == self.esc.gen_vista.load(Ordering::Relaxed) => {
                    v.lineas.iter_mut().for_each(|l| *l = mostrable(l));
                    self.vista = Some(v);
                    self.t_sel = 0.0;
                }
                _ => {} // llegó tarde
            }
        }
    }
}

fn vecina(c: &Ciudad, sel: Sel, dx: i32, dy: i32) -> Sel {
    match sel {
        Sel::Nada => {
            if c.torres.len() > 1 { Sel::Torre(1) } else { Sel::Torre(0) }
        }
        Sel::Torre(t) if dy != 0 => {
            // Abajo/arriba desde el cartel: bajar a la primera ventana.
            if dy > 0 && !c.torres[t].entradas.is_empty() { Sel::Ventana(t, 0) } else { sel }
        }
        Sel::Torre(t) => {
            Sel::Torre((t as i32 + dx).rem_euclid(c.torres.len() as i32) as usize)
        }
        Sel::Ventana(t, i) => {
            let planta = c.torres[t].geo.cols * 4;
            let n = c.torres[t].entradas.len();
            let fila = i as i32 / planta as i32 + dy;
            if fila < 0 {
                return Sel::Torre(t);
            }
            let mut col = i as i32 % planta as i32 + dx;
            // La última planta puede estar a medias: damos la vuelta en lo que haya.
            let ancho = (n as i32 - fila * planta as i32).min(planta as i32);
            if ancho <= 0 {
                return sel;
            }
            col = if dx != 0 { col.rem_euclid(ancho) } else { col.min(ancho - 1) };
            Sel::Ventana(t, (fila * planta as i32 + col) as usize)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::escaner::Entrada;

    #[test]
    fn las_flechas_nunca_salen_de_la_lista() {
        for n in [1usize, 3, 16, 17, 40, 130] {
            let e = |i: usize| Entrada { nombre: format!("{i}").into(), clase: Clase::Otro, mtime: None };
            let c = Ciudad::nueva(Foto {
                ruta: "/x".into(),
                archivos: (0..n).map(e).collect(),
                dirs: vec![],
                recortado: false,
            });
            for i in 0..n {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Sel::Ventana(_, j) = vecina(&c, Sel::Ventana(0, i), dx, dy) {
                        assert!(j < n);
                    }
                }
            }
        }
    }

    fn con_ciudad(n: usize) -> App {
        let e = |i: usize| Entrada { nombre: format!("{i}").into(), clase: Clase::Especial, mtime: None };
        let foto = Foto { ruta: "/no/existe".into(), archivos: (0..n).map(e).collect(), dirs: vec![], recortado: false };
        let mut a = App::nueva("/no/existe".into(), false);
        (a.ciudad, a.fase, a.simulado) = (Some(Ciudad::nueva(foto)), Fase::Ciudad, true);
        a
    }

    #[test]
    fn la_mirilla_sigue_en_lo_elegido_hasta_mirar_a_otro_lado() {
        let mut a = con_ciudad(16);
        let s = Sel::Ventana(0, 3);
        a.elegir(s);
        // Volando, mover el ratón no tuerce el vuelo y pulsar es entrar al llegar.
        a.mirilla(vec2(500.0, 0.0), true, false);
        assert!(a.volando() && matches!(a.al_llegar, AlLlegar::Activar));
        a.vuelo = None;
        a.pose = a.ciudad.as_ref().unwrap().mirador(s, a.pose.pos);
        a.mirilla(vec2(6.0, 4.0), false, false);
        assert!(a.fijada() && a.encima == s);
        let antes = a.pose.yaw;
        a.mirilla(vec2(900.0, 0.0), false, false);
        assert!(!a.fijada() && a.encima != s);
        assert!((a.pose.yaw - antes - 1.44).abs() < 0.01);
    }

    #[test]
    fn el_raton_se_coge_solo_cuando_toca() {
        let mut a = con_ciudad(4);
        assert!(a.toca_agarrar());
        a.foco = false;
        assert!(!a.toca_agarrar(), "sin foco se quedaría atrapado");
        (a.foco, a.raton_libre) = (true, true);
        assert!(!a.toca_agarrar());
        assert!(!App::nueva("/no/existe".into(), true).toca_agarrar(), "en el arranque hay un botón que pulsar");
    }

    #[test]
    fn los_dobles_clics() {
        let mut a = con_ciudad(1);
        assert!(!a.es_doble(Some(Vec2::ZERO)));
        assert!(!a.es_doble(Some(vec2(50.0, 0.0))));
        assert!(a.es_doble(Some(vec2(52.0, 0.0))));
        // Al coger o soltar el ratón la posición no dice nada.
        assert!(a.es_doble(None) && a.es_doble(Some(Vec2::ZERO)));
    }

    #[cfg(unix)]
    #[test]
    fn no_abrimos_dispositivos_ni_archivos_desaparecidos() {
        use std::{fs, os::unix::fs::symlink};

        let dir = std::env::temp_dir().join(format!("s84-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let foto = dir.join("foto.png");
        let enlace = dir.join("1");
        fs::write(&foto, []).unwrap();
        symlink(&foto, &enlace).unwrap();
        let mut a = con_ciudad(3);
        let torre = &mut a.ciudad.as_mut().unwrap().torres[0];
        torre.ruta = dir.clone();
        torre.entradas[1].clase = Clase::Enlace;
        torre.entradas[2] = Entrada { nombre: "foto.png".into(), clase: Clase::Imagen, mtime: None };
        assert_eq!(proyectable(&enlace, Clase::Enlace), Some(Clase::Imagen));
        a.sel = Sel::Ventana(0, 1);
        assert!(a.doble_clic() && a.abierto.take().is_some());

        // Desde que se hizo el plano, la foto ha pasado a apuntar a un dispositivo.
        fs::remove_file(&foto).unwrap();
        symlink("/dev/null", &foto).unwrap();
        for i in [1, 2] {
            a.sel = Sel::Ventana(0, i);
            assert!(!a.doble_clic());
            a.activar();
            assert!(a.abierto.is_none() && a.cine.is_none());
            assert_eq!(a.aviso.as_ref().unwrap().texto, tr("aviso.especial"));
        }
        a.sel = Sel::Ventana(0, 0);
        a.otro(1);
        assert_eq!(a.sel, Sel::Ventana(0, 0));
        assert!(a.cine.is_none());

        fs::remove_file(&foto).unwrap();
        for (i, mensaje) in [(1, tr("aviso.enlace_roto")), (2, tr("aviso.ya_no_esta"))] {
            a.sel = Sel::Ventana(0, i);
            assert!(!a.doble_clic());
            a.activar();
            assert!(a.abierto.is_none() && a.cine.is_none());
            assert_eq!(a.aviso.as_ref().unwrap().texto, mensaje);
        }
        fs::remove_file(enlace).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn el_guion_espera_al_filtro_y_al_salto_al_padre() {
        let mut a = con_ciudad(1);
        a.nace = DUR_NACER + 1.0;
        assert!(a.en_reposo());
        a.busqueda = Some(Busqueda { sucia: true, ..Default::default() });
        a.indice_listo = true;
        assert!(!a.en_reposo());
        a.filtrar(1.0);
        assert!(a.en_reposo());
        a.subir();
        a.vuelo = None; // El vuelo acaba antes de cruzar el agujero.
        assert!(!a.en_reposo());
    }

    /// Irse con el rastreo a medias y volver no puede dejarlo colgado.
    #[test]
    fn el_rastreo_cortado_se_repite_al_volver() {
        let ciudad = || {
            Ciudad::nueva(Foto { ruta: "/no/existe".into(), archivos: vec![], dirs: vec![], recortado: false })
        };
        let mut a = App::nueva("/no/existe".into(), false);
        a.ciudad = Some(ciudad());
        a.fase = Fase::Ciudad;
        a.abrir_busqueda();
        assert!(!a.indice_listo);
        a.saltar_a("/no/existe/otra".into(), None, Modo::Portal, Vec3::ZERO);
        a.salto = None;
        a.ciudad = Some(ciudad());
        a.fase = Fase::Ciudad;
        a.al_llegar = AlLlegar::Nada;
        let antes = a.esc.gen_indice.load(Ordering::Relaxed);
        a.abrir_busqueda();
        assert_eq!(a.esc.gen_indice.load(Ordering::Relaxed), antes + 1);
    }

    /// Enter en el mismo instante en que se teclea la última letra.
    #[test]
    fn confirmar_usa_lo_ultimo_tecleado() {
        let mut a = App::nueva("/no/existe".into(), false);
        a.ciudad = Some(Ciudad::nueva(Foto {
            ruta: "/x".into(),
            archivos: ["uno.txt", "dos.txt"]
                .map(|n| Entrada { nombre: n.into(), clase: Clase::Texto, mtime: None })
                .to_vec(),
            dirs: vec![],
            recortado: false,
        }));
        a.fase = Fase::Ciudad;
        a.indice = ["uno.txt", "dos.txt"]
            .map(|n| Hallazgo { ruta: Path::new("/x").join(n), plano: n.into(), hondo: 1, dir: false })
            .to_vec();
        a.busqueda = Some(Busqueda { refresco: 0.2, ..Default::default() });
        a.confirmar_busqueda();
        assert!(a.busqueda.is_some());
        assert_eq!(a.aviso.as_ref().unwrap().texto, tr("aviso.aun_rastreando"));
        "dos".chars().for_each(|c| a.teclear(c));
        a.confirmar_busqueda();
        assert_eq!(a.sel, Sel::Ventana(0, 1));
        assert!(a.busqueda.is_none());
    }
}
