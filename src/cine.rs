//! La pantalla gigante que se despliega delante de una ventana para ver una
//! foto o un vídeo, o escuchar una canción, sin salir de la ciudad.

use crate::cinta::{Cinta, Cuadro, Ficha, Suceso};
use crate::escaner::Clase;
use crate::plano::{cara, Geo};
use crate::sonido::Pista;
use crate::tema::Rgb;
use crate::visor::{Visor, TRAMO};
use crate::vuelo::{suave, Pose};
use macroquad::math::{vec2, vec3, Vec2, Vec3};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::TryRecvError;
use std::sync::Arc;
use std::time::Duration;

/// Claves de sus nombres en `lang/`.
pub const ESTILOS: [&str; 3] = ["acabado.vhs", "acabado.ocho_bits", "acabado.limpio"];

/// Separación de la fachada y distancia desde la que se mira.
const VUELO: f32 = 0.5;
const BUTACA: f32 = 5.2;
/// Lo que se ve a esa distancia con el campo de visión en reposo (62 grados).
const ALTO_VISTO: f32 = 2.0 * BUTACA * 0.600_86;
/// Mientras dure el arrastre de flechas no arrancamos ffmpeg en cada paso.
const CALMA: f32 = 0.28;

pub struct Proyeccion {
    pub ruta: PathBuf,
    /// Tiene principio y fin: vídeo o sonido. Las fotos no.
    pub corre: bool,
    /// Solo suena: en la pantalla sale el visualizador.
    pub visor: Option<Visor>,
    /// Sin tarjeta de sonido: la pista la hacemos correr nosotros.
    sin_tarjeta: bool,
    pub centro: Vec3,
    pub normal: Vec3,
    pub derecha: Vec3,
    /// Medidas (medio ancho, medio alto): la de ahora y a la que tiende.
    pub medio: Vec2,
    aspecto: f32,
    ventana: f32,
    cinta: Option<Cinta>,
    pista: Option<Arc<Pista>>,
    cola: VecDeque<Cuadro>,
    acabada: bool,
    /// Fotograma que falta por subir a la GPU.
    pub nuevo: Option<Cuadro>,
    pub hay_imagen: bool,
    pub ficha: Option<Ficha>,
    /// Segundo de la cinta por el que vamos, y en el que empezó este tramo.
    pub tiempo: f32,
    desde: f32,
    pub pausa: bool,
    pub fin: bool,
    /// Rebobinando o avanzando: destino, calma que falta y sentido.
    salto: Option<(f32, f32)>,
    pub sentido: f32,
    /// 0 apagada, 1 encendida.
    pub abre: f32,
    pub cerrando: bool,
    /// Cuánta nieve se ve (1 mientras no hay señal).
    pub nieve: f32,
    atasco: f32,
    ritmo: Option<u32>,
}

/// ¿Se puede ver dentro? Los enlaces cuentan por lo que haya al otro lado.
pub fn proyectable(ruta: &Path, clase: Clase) -> Option<Clase> {
    let c = match clase {
        Clase::Enlace => Clase::de_nombre(ruta.canonicalize().ok()?.file_name()?),
        c => c,
    };
    // También al pasar a la siguiente: una extensión no garantiza que siga
    // siendo un archivo normal. Evitamos consultar el disco para las demás clases.
    (matches!(c, Clase::Imagen | Clase::Video | Clase::Audio) && ruta.is_file()).then_some(c)
}

impl Proyeccion {
    /// `ritmo`: el de la tarjeta de sonido, o None para verlo en silencio.
    pub fn nueva(ruta: PathBuf, clase: Clase, geo: &Geo, i: usize, ventana: f32, ritmo: Option<u32>) -> Proyeccion {
        let (c, n) = geo.ventana(i);
        let corre = clase != Clase::Imagen;
        let audio = clase == Clase::Audio;
        // Aunque no haya por dónde oírla, una canción se puede ver.
        let sin_tarjeta = ritmo.is_none();
        let cinta = if corre { Cinta::video(ruta.clone(), 0.0, None, ritmo) } else { Cinta::imagen(ruta.clone()) };
        let mut p = Proyeccion {
            ruta,
            corre,
            visor: audio.then(Visor::nuevo),
            sin_tarjeta,
            centro: c + n * VUELO,
            normal: n,
            derecha: cara(geo.situar(i).0).1,
            medio: Vec2::ONE,
            aspecto: 16.0 / 9.0,
            ventana,
            cinta: Some(cinta),
            pista: None,
            cola: VecDeque::new(),
            acabada: false,
            nuevo: None,
            hay_imagen: false,
            ficha: None,
            tiempo: 0.0,
            desde: 0.0,
            pausa: false,
            fin: false,
            salto: None,
            sentido: 0.0,
            abre: 0.0,
            cerrando: false,
            nieve: 1.0,
            atasco: 0.0,
            ritmo,
        };
        p.medio = p.encaje();
        // Que no se hunda en el suelo si la ventana es de la planta baja.
        p.centro.y = p.centro.y.max(ALTO_VISTO * 0.385 + 0.55);
        p
    }

    /// Lo más grande que cabe sin tapar los mandos.
    fn encaje(&self) -> Vec2 {
        let max = vec2(ALTO_VISTO * self.ventana * 0.44, ALTO_VISTO * 0.385);
        let h = max.y.min(max.x / self.aspecto);
        vec2(h * self.aspecto, h)
    }

    /// Desde dónde se mira.
    pub fn butaca(&self) -> Pose {
        Pose::mirando(self.centro + self.normal * BUTACA, self.centro)
    }

    /// ¿Da este rayo en la pantalla?
    pub fn apunta(&self, o: Vec3, d: Vec3) -> bool {
        let baja = -d.dot(self.normal);
        if baja <= 1e-4 {
            return false;
        }
        let t = (o - self.centro).dot(self.normal) / baja;
        let v = o + d * t - self.centro;
        t > 0.0 && v.dot(self.derecha).abs() < self.medio.x && v.y.abs() < self.medio.y
    }

    /// Lo mismo, pero para dibujarla: abriéndose como un tubo que se enciende.
    pub fn apertura(&self) -> Vec2 {
        vec2(suave(0.0, 0.45, self.abre), suave(0.35, 1.0, self.abre).max(0.012))
    }

    pub fn cargando(&self) -> bool {
        !self.hay_imagen || self.salto.is_some() || self.abre < 1.0
    }

    /// Cuánto dura. Si el archivo no lo dice, no se puede saltar a ciegas.
    pub fn dur(&self) -> Option<f32> {
        self.ficha.and_then(|f| f.dur)
    }

    pub fn alternar_pausa(&mut self) {
        if !self.corre {
            return;
        }
        if self.fin {
            self.ir_a(0.0);
        } else {
            self.poner_pausa(!self.pausa);
        }
    }

    pub fn poner_pausa(&mut self, p: bool) {
        self.pausa = p && self.corre;
        self.sonar();
    }

    /// El sonido solo corre con la imagen en marcha.
    fn sonar(&self) {
        if let Some(p) = &self.pista {
            p.pausa.store(self.pausa || !self.hay_imagen || self.salto.is_some() || self.cerrando, Relaxed);
        }
    }

    pub fn saltar(&mut self, segundos: f32) {
        self.ir_a(self.salto.map_or(self.tiempo, |s| s.0) + segundos);
    }

    pub fn ir_a(&mut self, t: f32) {
        let Some(dur) = self.dur() else {
            // Sin duración conocida, al menos se puede volver a empezar.
            if t <= 0.0 && self.corre {
                self.salto = Some((0.0, 0.0));
            }
            return;
        };
        let t = t.clamp(0.0, (dur - 0.5).max(0.0));
        self.sentido = if t < self.tiempo { -1.0 } else { 1.0 };
        self.salto = Some((t, CALMA));
        self.sonar();
    }

    /// Arranca un tramo nuevo en `t`.
    fn cortar(&mut self, t: f32) {
        self.cinta = Some(Cinta::video(self.ruta.clone(), t, self.ficha, self.ritmo));
        self.pista = None;
        self.cola.clear();
        (self.acabada, self.fin, self.hay_imagen) = (false, false, false);
        (self.tiempo, self.desde, self.atasco) = (t, t, 0.0);
    }

    pub fn cerrar(&mut self) {
        self.cerrando = true;
        self.cinta = None; // y con ella, sus procesos
        self.pista = None;
        self.cola.clear();
    }

    pub fn pista(&self) -> Option<&Arc<Pista>> {
        self.pista.as_ref()
    }

    /// Un fotograma de reloj. Err: no se puede ver. `paciente`: esperar a que
    /// llegue el fotograma que toca (en los guiones el tiempo no es real).
    /// `visual` y `neon`: qué dibuja el visualizador y con qué colores.
    pub fn avanzar(&mut self, dt: f32, ventana: f32, paciente: bool, visual: usize, neon: [Rgb; 2]) -> Result<(), String> {
        let k = if self.cerrando { -dt / 0.32 } else { dt / 0.55 };
        self.abre = (self.abre + k).clamp(0.0, 1.0);
        self.ventana = ventana;
        self.medio = self.medio.lerp(self.encaje(), 1.0 - (-dt * 9.0).exp());
        let senal = self.hay_imagen && self.salto.is_none();
        self.nieve += ((if senal { 0.0 } else { 1.0 }) - self.nieve) * (1.0 - (-dt * 9.0).exp());
        if self.cerrando {
            return Ok(());
        }
        if let Some((t, calma)) = &mut self.salto {
            *calma -= dt;
            if *calma <= 0.0 {
                let t = *t;
                self.salto = None;
                if !self.ruta.is_file() {
                    return Err(crate::idioma::tr("aviso.ya_no_esta").into());
                }
                self.cortar(t);
            }
            return Ok(());
        }

        self.recibir(paciente)?;
        if self.visor.is_some() {
            self.escuchar(dt, paciente, visual, neon);
            return Ok(());
        }
        let Some(q) = self.cola.front() else {
            if self.acabada && self.hay_imagen && self.corre && !self.fin && !self.pausa {
                // Puede que quede algo de sonido por oír.
                if self.pista.as_ref().is_none_or(|p| p.agotada()) {
                    self.fin = true;
                }
            }
            return Ok(()); // sin fotogramas el reloj espera, y el sonido lleva su cuenta
        };
        if !self.hay_imagen {
            self.aspecto = q.ancho as f32 / q.alto as f32;
            self.hay_imagen = true;
            self.nuevo = self.cola.pop_front();
            self.sonar();
            return Ok(());
        }
        if self.pausa {
            return Ok(());
        }
        match &self.pista {
            Some(p) if !p.agotada() => match p.posicion() {
                Some(t) => self.tiempo = self.tiempo.max(self.desde + t),
                None => {
                    // Si la tarjeta no reacciona, seguimos sin ella.
                    self.atasco += dt;
                    if self.atasco > 2.5 {
                        self.pista = None;
                    }
                }
            },
            _ => self.tiempo += dt,
        }
        while self.cola.front().is_some_and(|q| q.t <= self.tiempo) {
            self.nuevo = self.cola.pop_front();
            // La cola es corta: si vamos con retraso, hay que rellenarla.
            if self.cola.is_empty() {
                self.recibir(false)?;
            }
        }
        Ok(())
    }

    /// Lo mismo que `avanzar`, cuando no hay más imagen que la que dibujemos.
    fn escuchar(&mut self, dt: f32, paciente: bool, visual: usize, neon: [Rgb; 2]) {
        let Some(p) = self.pista.clone() else { return };
        let toca = (dt * p.ritmo as f32) as usize;
        let lista = |n: usize| p.reserva() >= n || p.completa.load(Relaxed);
        for _ in 0..800 {
            if !paciente || lista(toca + TRAMO) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if !self.hay_imagen {
            if !lista(TRAMO) {
                return;
            }
            self.aspecto = 16.0 / 9.0;
            self.hay_imagen = true;
            self.sonar();
        }
        if !self.pausa && !self.fin {
            match p.posicion() {
                _ if self.sin_tarjeta => self.tiempo += p.correr(toca) as f32 / p.ritmo as f32,
                Some(t) => self.tiempo = self.tiempo.max(self.desde + t),
                // La tarjeta aún no ha empezado: hay altavoces que tardan en despertar.
                None => {}
            }
            self.fin = p.agotada();
        }
        let m = if self.pausa || self.fin { vec![] } else { p.oyendo(TRAMO) };
        let visor = self.visor.as_mut().unwrap();
        self.nuevo = Some(visor.dibujar(&m, p.ritmo as f32, dt, visual, neon));
    }

    /// Golpe de graves y brillo de agudos, para que lata la ciudad.
    pub fn pulso(&self) -> Vec2 {
        self.visor.as_ref().map_or(Vec2::ZERO, |v| vec2(v.graves, v.agudos) * self.abre)
    }

    fn recibir(&mut self, paciente: bool) -> Result<(), String> {
        while self.cola.len() < 4 && !self.acabada {
            let Some(c) = &self.cinta else { return Ok(()) };
            // La carátula puede tardar: la canción no la espera.
            let espera = paciente && self.cola.is_empty() && (self.visor.is_none() || self.ficha.is_none());
            let s = if espera {
                c.rx.recv_timeout(Duration::from_secs(8)).map_err(|_| TryRecvError::Empty)
            } else {
                c.rx.try_recv()
            };
            match s {
                Ok(Suceso::Cuadro(q)) => match &mut self.visor {
                    Some(v) => v.caratula = Some(q),
                    None => self.cola.push_back(q),
                },
                Ok(Suceso::Ficha(f, p)) => {
                    // Hay archivos de vídeo que solo traen sonido.
                    if !f.imagen && self.visor.is_none() {
                        self.visor = Some(Visor::nuevo());
                    }
                    // Y de audio que traen vídeo.
                    if f.imagen {
                        self.visor = None;
                    }
                    self.ficha = Some(f);
                    self.pista = p;
                    self.sonar();
                }
                Ok(Suceso::Fin) => self.acabada = true,
                // Si ya se ha visto algo, nos quedamos con ello.
                Ok(Suceso::Fallo(_)) if self.hay_imagen || !self.cola.is_empty() => self.acabada = true,
                Ok(Suceso::Fallo(e)) => return Err(e),
                Err(TryRecvError::Empty) => return Ok(()),
                Err(TryRecvError::Disconnected) => self.acabada = true,
            }
        }
        Ok(())
    }

    /// Esquinas de la malla, con sitio de sobra para el marco de neón.
    pub fn esquinas(&self) -> [(Vec3, Vec2); 4] {
        let m = self.medio + 0.5;
        [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| {
            let q = vec2(x, y) * m;
            (self.centro + self.derecha * q.x + vec3(0.0, q.y, 0.0), q)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plano::trazar;

    #[test]
    fn la_pantalla_cabe_en_la_calle_y_se_apunta_bien() {
        let plano = trazar(300, &[40, 7, 2000]);
        for g in std::iter::once(&plano.central).chain(&plano.torres) {
            for i in 0..g.huecos() {
                let p = Proyeccion::nueva("/no/existe.png".into(), Clase::Imagen, g, i, 16.0 / 9.0, None);
                let b = p.butaca();
                assert!(p.apunta(b.pos, b.frente()));
                assert!(!p.apunta(b.pos, -b.frente()));
                for (e, _) in p.esquinas() {
                    assert!(e.y > 0.0, "bajo tierra");
                }
                // Ni la pantalla ni quien mira se meten en otro edificio.
                for o in std::iter::once(&plano.central).chain(&plano.torres).filter(|o| *o != g) {
                    let m = o.ancho * 0.5 + 0.3;
                    for q in [b.pos, p.centro + p.derecha * p.medio.x, p.centro - p.derecha * p.medio.x] {
                        let d = (vec2(q.x, q.z) - o.centro).abs();
                        assert!(d.x > m || d.y > m || q.y > o.alto, "{q:?} dentro de {o:?}");
                    }
                }
            }
        }
    }

    /// Con la tarjeta de sonido de verdad, a volumen cero. A mano:
    /// VIDEO=algo.mp4 cargo test -- --ignored --nocapture sincronia
    #[test]
    #[ignore]
    fn sincronia() {
        use crate::sonido::{Orden, Sonido};
        let ruta = PathBuf::from(std::env::var("VIDEO").expect("VIDEO=archivo con sonido"));
        let s = Sonido::abrir().unwrap();
        s.mandar(Orden::Volumen(0.0));
        let plano = trazar(8, &[]);
        let clase = Clase::de_nombre(ruta.file_name().unwrap());
        let mut p = Proyeccion::nueva(ruta, clase, &plano.central, 0, 1.7, s.ritmo);
        let (t0, mut ultimo, mut enchufada) = (std::time::Instant::now(), std::time::Instant::now(), false);
        let (mut inicio, mut peor_paso, mut peor_reloj, mut vistos, mut paradas) = (None, 0f32, 0f32, 0, 0);
        while t0.elapsed().as_secs_f32() < 7.0 {
            std::thread::sleep(Duration::from_millis(16));
            let dt = ultimo.elapsed().as_secs_f32();
            ultimo = std::time::Instant::now();
            let antes = p.tiempo;
            p.avanzar(dt, 1.7, false, 0, [[1.0; 3]; 2]).unwrap();
            if let (false, Some(q)) = (enchufada, p.pista()) {
                s.mandar(Orden::Pista(Some(q.clone())));
                enchufada = true;
            }
            vistos += p.nuevo.take().is_some() as i32;
            let Some(oido) = p.pista().and_then(|q| q.posicion()) else { continue };
            let (r0, m0) = *inicio.get_or_insert((std::time::Instant::now(), oido));
            peor_paso = peor_paso.max((p.tiempo - antes - dt).abs());
            paradas += (p.tiempo == antes) as i32;
            peor_reloj = peor_reloj.max((oido - m0 - r0.elapsed().as_secs_f32()).abs());
        }
        println!(
            "arranque {:?}, {vistos} fotogramas, video {:.2} s, oido {:?}, parones {paradas}, \
             peor salto {:.0} ms, peor deriva con el reloj de pared {:.0} ms",
            inicio.map(|i| i.0 - t0), p.tiempo, p.pista().and_then(|q| q.posicion()), peor_paso * 1e3, peor_reloj * 1e3
        );
        assert!(peor_reloj < 0.15 && p.tiempo > 4.5);
    }
}
