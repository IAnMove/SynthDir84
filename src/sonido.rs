//! Salida de audio. Un solo flujo hacia la tarjeta en el que se mezclan la
//! música del sintetizador y el sonido de los vídeos. El reloj de los vídeos
//! sale de aquí: son las muestras que de verdad se han oído.

use crate::idioma::{con, tr};
use crate::sinte::{Efecto, Sinte};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Muestra = [f32; 2];
/// Medio segundo largo: más que el retraso de cualquier tarjeta.
const MEMORIA: usize = 48_000;

/// Sonido de un vídeo: un hilo la llena y el flujo de audio la vacía.
pub struct Pista {
    cola: Mutex<VecDeque<Muestra>>,
    /// Lo último que ha salido, en mono, para poder dibujarlo.
    memoria: Mutex<VecDeque<f32>>,
    pub ritmo: u32,
    pub pausa: AtomicBool,
    /// No va a llegar nada más.
    pub completa: AtomicBool,
    /// Ya no interesa: quien la llena tiene que parar.
    pub cerrada: AtomicBool,
    reloj: Mutex<Reloj>,
}

#[derive(Default)]
struct Reloj {
    /// Muestras entregadas antes del último bloque, cuántas llevaba ese bloque
    /// y cuándo empieza a oírse.
    antes: u64,
    bloque: usize,
    cuando: Option<Instant>,
}

impl Pista {
    pub fn nueva(ritmo: u32) -> Arc<Pista> {
        Arc::new(Pista {
            cola: Default::default(),
            memoria: Default::default(),
            ritmo,
            pausa: AtomicBool::new(true),
            completa: false.into(),
            cerrada: false.into(),
            reloj: Default::default(),
        })
    }

    /// Entrega muestras, esperando si ya hay de sobra. false: déjalo.
    pub fn llenar(&self, m: &[Muestra]) -> bool {
        while !self.cerrada.load(Relaxed) {
            {
                let mut c = self.cola.lock().unwrap();
                if c.len() < self.ritmo as usize {
                    c.extend(m);
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        false
    }

    /// Suma sus muestras a `out`. Si se queda sin datos hay silencio, pero su
    /// reloj no avanza.
    fn mezclar(&self, out: &mut [Muestra], ganancia: f32, retraso: Duration) {
        if self.pausa.load(Relaxed) {
            return;
        }
        let mut c = self.cola.lock().unwrap();
        let n = c.len().min(out.len());
        let mut memoria = self.memoria.lock().unwrap();
        for (o, m) in out.iter_mut().zip(c.drain(..n)) {
            o[0] += m[0] * ganancia;
            o[1] += m[1] * ganancia;
            memoria.push_back((m[0] + m[1]) * 0.5);
        }
        let sobra = memoria.len().saturating_sub(MEMORIA);
        memoria.drain(..sobra);
        drop((c, memoria));
        if n > 0 {
            let mut r = self.reloj.lock().unwrap();
            r.antes += r.bloque as u64;
            r.bloque = n;
            r.cuando = Some(Instant::now() + retraso);
        }
    }

    /// Segundos oídos hasta ahora mismo. None si aún no ha sonado nada.
    pub fn posicion(&self) -> Option<f32> {
        let r = self.reloj.lock().unwrap();
        let t = r.cuando?;
        let ahora = Instant::now();
        let seg = |n: f64| n / self.ritmo as f64;
        let bloque = seg(r.bloque as f64);
        let d = if ahora >= t { (ahora - t).as_secs_f64().min(bloque) } else { -(t - ahora).as_secs_f64() };
        Some((seg(r.antes as f64) + d).max(0.0) as f32)
    }

    /// Las `n` muestras que se están oyendo ahora mismo. Lo entregado a la
    /// tarjeta va un poco por delante de lo que sale por el altavoz.
    pub fn oyendo(&self, n: usize) -> Vec<f32> {
        let r = self.reloj.lock().unwrap();
        let entregadas = r.antes + r.bloque as u64;
        drop(r);
        let oidas = (self.posicion().unwrap_or(0.0) as f64 * self.ritmo as f64) as u64;
        let m = self.memoria.lock().unwrap();
        let fin = m.len().saturating_sub(entregadas.saturating_sub(oidas) as usize);
        if fin < n { vec![] } else { m.range(fin - n..fin).copied().collect() }
    }

    /// Hace correr la pista sin tarjeta de sonido. Devuelve cuánto ha avanzado.
    pub fn correr(&self, n: usize) -> usize {
        let hay = self.cola.lock().unwrap().len().min(n);
        self.mezclar(&mut vec![[0.0; 2]; hay], 0.0, Duration::ZERO);
        hay
    }

    pub fn reserva(&self) -> usize {
        self.cola.lock().unwrap().len()
    }

    pub fn agotada(&self) -> bool {
        self.completa.load(Relaxed) && self.cola.lock().unwrap().is_empty()
    }
}

pub enum Orden {
    Pista(Option<Arc<Pista>>),
    /// (dimensión, semilla)
    Musica(usize, u32),
    ConMusica(bool),
    /// Vídeos sin voz: la pista corre igual, que de ella sale el reloj.
    Mudo(bool),
    Volumen(f32),
    /// Velocidad de vuelo y cuánto ha tragado el agujero negro, ambos 0..1.
    Ambiente(f32, f32),
    Efecto(Efecto),
}

/// Lo que suena. Vive en el hilo de audio.
pub struct Mezcla {
    rx: Receiver<Orden>,
    sinte: Sinte,
    pista: Option<Arc<Pista>>,
    con_musica: bool,
    mudo: bool,
    volumen: f32,
    // Los de abajo persiguen a su objetivo para que no haya chasquidos.
    v_musica: f32,
    v_total: f32,
}

impl Mezcla {
    pub fn nueva(ritmo: u32, rx: Receiver<Orden>) -> Mezcla {
        Mezcla {
            rx,
            sinte: Sinte::nuevo(ritmo as f32),
            pista: None,
            con_musica: true,
            mudo: false,
            volumen: 0.5,
            v_musica: 0.0,
            v_total: 0.0,
        }
    }

    pub fn llenar(&mut self, out: &mut [Muestra], retraso: Duration) {
        while let Ok(o) = self.rx.try_recv() {
            match o {
                Orden::Pista(p) => self.pista = p,
                Orden::Musica(d, s) => self.sinte.tocar(d, s),
                Orden::ConMusica(x) => self.con_musica = x,
                Orden::Mudo(x) => self.mudo = x,
                Orden::Volumen(v) => self.volumen = v,
                Orden::Ambiente(v, t) => self.sinte.ambiente(v, t),
                Orden::Efecto(e) => self.sinte.efecto(e),
            }
        }
        // Con un vídeo sonando, la música se aparta.
        let cine = self.pista.as_ref().is_some_and(|p| !p.agotada());
        let meta = if self.con_musica && !cine { 1.0 } else { 0.0 };
        for o in out.iter_mut() {
            self.v_musica += (meta - self.v_musica) * 0.00008;
            let (m, fx) = self.sinte.muestra();
            for i in 0..2 {
                o[i] = m[i] * self.v_musica + fx[i];
            }
        }
        if let Some(p) = &self.pista {
            p.mezclar(out, 0.9, retraso);
        }
        // Mudo, todo sigue corriendo por dentro: los vídeos llevan su hora de aquí.
        let volumen = if self.mudo { 0.0 } else { self.volumen };
        for o in out.iter_mut() {
            self.v_total += (volumen - self.v_total) * 0.002;
            for x in o.iter_mut() {
                // Limitador blando: transparente hasta casi el tope.
                let y = *x;
                *x = (if y.abs() < 0.7 { y } else { y.signum() * (0.7 + 0.3 * ((y.abs() - 0.7) / 0.3).tanh()) })
                    * self.v_total;
            }
        }
    }
}

/// El mando a distancia que tiene el resto del programa. Sin tarjeta de
/// sonido funciona igual, pero callado.
#[derive(Default)]
pub struct Sonido {
    tx: Option<Sender<Orden>>,
    _flujo: Option<cpal::Stream>,
    /// Muestras por segundo, si hay por dónde sonar.
    pub ritmo: Option<u32>,
}

impl Sonido {
    pub fn abrir() -> Result<Sonido, String> {
        let d = cpal::default_host().default_output_device().ok_or(tr("error.sin_salida"))?;
        let c = d.default_output_config().map_err(|e| e.to_string())?;
        use cpal::SampleFormat as F;
        match c.sample_format() {
            F::F32 => Self::con::<f32>(&d, c.into()),
            F::I16 => Self::con::<i16>(&d, c.into()),
            F::I32 => Self::con::<i32>(&d, c.into()),
            F::U16 => Self::con::<u16>(&d, c.into()),
            F::U8 => Self::con::<u8>(&d, c.into()),
            F::F64 => Self::con::<f64>(&d, c.into()),
            f => Err(con("error.formato_audio", &[("formato", &f)])),
        }
    }

    fn con<T: cpal::SizedSample + cpal::FromSample<f32>>(
        d: &cpal::Device,
        c: cpal::StreamConfig,
    ) -> Result<Sonido, String> {
        let (tx, rx) = channel();
        let (ritmo, canales) = (c.sample_rate, c.channels as usize);
        let mut mezcla = Mezcla::nueva(ritmo, rx);
        // Reservado de antemano: en el hilo de audio no conviene pedir memoria.
        let mut buf: Vec<Muestra> = Vec::with_capacity(16_384);
        let flujo = d
            .build_output_stream(
                c,
                move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                    let t = info.timestamp();
                    let retraso = t.playback.duration_since(t.callback).min(Duration::from_millis(500));
                    buf.clear();
                    buf.resize(out.len() / canales, [0.0; 2]);
                    mezcla.llenar(&mut buf, retraso);
                    for (o, m) in out.chunks_mut(canales).zip(&buf) {
                        for (i, x) in o.iter_mut().enumerate() {
                            *x = T::from_sample(match (canales, i) {
                                (1, _) => (m[0] + m[1]) * 0.5,
                                (_, 0 | 1) => m[i],
                                _ => 0.0,
                            });
                        }
                    }
                },
                |e| eprintln!("audio: {e}"),
                None,
            )
            .map_err(|e| e.to_string())?;
        flujo.play().map_err(|e| e.to_string())?;
        Ok(Sonido { tx: Some(tx), _flujo: Some(flujo), ritmo: Some(ritmo) })
    }

    pub fn mandar(&self, o: Orden) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(o);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mudo_calla_todo_y_se_puede_volver() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mezcla::nueva(48_000, rx);
        tx.send(Orden::Musica(0, 7)).unwrap();
        let mut suena = |orden| {
            tx.send(orden).unwrap();
            let mut b = vec![[0.0; 2]; 48_000];
            m.llenar(&mut b, Duration::ZERO);
            b[24_000..].iter().flatten().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        assert!(suena(Orden::Mudo(false)) > 0.01);
        assert!(suena(Orden::Mudo(true)) < 1e-4);
        assert!(suena(Orden::Mudo(false)) > 0.01);
    }

    #[test]
    fn el_reloj_cuenta_solo_lo_que_suena() {
        let p = Pista::nueva(1000);
        assert!(p.llenar(&[[0.5; 2]; 300]));
        let mut out = [[0.0; 2]; 200];
        p.mezclar(&mut out, 1.0, Duration::ZERO);
        assert_eq!((out[0], p.posicion()), ([0.0; 2], None), "en pausa no suena");
        p.pausa.store(false, Relaxed);
        p.mezclar(&mut out, 1.0, Duration::ZERO);
        assert_eq!(out[199], [0.5; 2]);
        // Solo quedan 100: el resto es silencio y el reloj no lo cuenta.
        let mut out = [[0.0; 2]; 200];
        p.mezclar(&mut out, 1.0, Duration::ZERO);
        assert_eq!((out[99], out[100]), ([0.5; 2], [0.0; 2]));
        p.mezclar(&mut out, 1.0, Duration::ZERO);
        std::thread::sleep(Duration::from_millis(150));
        assert!((p.posicion().unwrap() - 0.3).abs() < 1e-3, "{:?}", p.posicion());
        assert!(!p.agotada());
        assert_eq!(p.oyendo(100), [0.5; 100]);
        assert!(p.oyendo(301).is_empty());
        p.completa.store(true, Relaxed);
        assert!(p.agotada());
        p.cerrada.store(true, Relaxed);
        assert!(!p.llenar(&[[0.0; 2]; 1]));
    }
}
