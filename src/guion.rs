//! Guiones: manejar el programa sin manos, para pruebas y capturas.
//!
//!   synthdir84 /usr --guion "quieto; foto a.png; ir share; entrar; quieto; foto b.png"
//!
//! Con guion el tiempo avanza a paso fijo y nunca se abre ningún archivo.

use crate::app::App;
use crate::ciudad::Sel;
use crate::letras::disfrazar;
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::time::Instant;

pub struct Guion {
    ordenes: VecDeque<String>,
    espera: f32,
    paciencia: f32,
    /// Mientras se mide: fotogramas, comienzo, último fotograma y el más lento.
    medida: Option<(u32, Instant, Instant, f32)>,
}

impl Guion {
    pub fn nuevo(s: &str) -> Guion {
        let ordenes = s.split(';').map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
        Guion { ordenes, espera: 0.0, paciencia: 0.0, medida: None }
    }

    /// Solo merece la pena pintar los fotogramas que se van a fotografiar.
    pub fn quiere_foto(&self) -> bool {
        self.espera <= 0.0
            && self.ordenes.front().is_some_and(|o| o.starts_with("foto") || o.starts_with("medir"))
    }

    /// Ejecuta lo que toque. Se llama con el fotograma ya pintado.
    pub fn paso(&mut self, a: &mut App, dt: f32) {
        if self.espera > 0.0 {
            self.espera -= dt;
            return;
        }
        let Some(o) = self.ordenes.front().cloned() else {
            a.salir = true;
            return;
        };
        let (orden, arg) = o.split_once(' ').unwrap_or((&o, ""));
        if orden == "quieto" && !a.en_reposo() {
            self.paciencia += dt;
            assert!(self.paciencia < 120.0, "guion: nunca se queda quieto");
            // El disco va en tiempo real y el guion no: le damos un respiro.
            if !a.volando() {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            return;
        }
        self.paciencia = 0.0;
        if orden == "medir" {
            // medir N: pinta sin parar N segundos reales; da la media y el peor.
            let ya = Instant::now();
            let (n, t0, ultimo, peor) = self.medida.get_or_insert((0, ya, ya, 0.0));
            let s = t0.elapsed().as_secs_f32();
            *peor = peor.max((ya - *ultimo).as_secs_f32());
            *ultimo = ya;
            *n += 1;
            if s < arg.parse().expect("medir N") {
                return;
            }
            println!(
                "MEDIDA {:.2} ms/fotograma, el peor {:.1} ms, {} rastreados",
                s * 1000.0 / (*n - 1).max(1) as f32,
                *peor * 1000.0,
                a.indice.len()
            );
            self.medida = None;
        }
        match orden {
            "quieto" | "medir" => {}
            "espera" => self.espera = arg.parse().expect("espera N"),
            "foto" => {
                get_screen_data().export_png(arg);
                println!("FOTO {}", disfrazar(arg));
            }
            "volver" => a.volver(),
            "estilo" => a.cambiar_estilo(),
            "otro" => a.otro(arg.parse().unwrap_or(1)),
            "doble" => assert!(a.doble_clic(), "guion: no hay archivo elegido"),
            "pausa" => a.pulsar(crate::hud::Boton::Pausa),
            "salta" => a.cine.as_mut().expect("no hay cine").saltar(arg.parse().expect("salta N")),
            // musica DIMENSION SEMILLA SEGUNDOS ARCHIVO.wav: a un archivo, sin sonar.
            "musica" => {
                let v: Vec<&str> = arg.splitn(4, ' ').collect();
                let n = |i: usize| v[i].parse::<u32>().expect("musica D S N archivo");
                volcar_musica(n(0) as usize, n(1), n(2), v[3]);
            }
            "general" => a.general(),
            "entrar" => a.activar(),
            "arriba" => a.subir(),
            "tema" => a.cambiar_tema(arg.parse().unwrap_or(0)),
            "crt" => a.crt = !a.crt,
            "ayuda" => a.ayuda = !a.ayuda,
            "ocultos" => {
                a.ocultos = !a.ocultos;
                a.refrescar();
            }
            "buscar" => {
                a.abrir_busqueda();
                arg.chars().for_each(|c| a.teclear(c));
            }
            "confirmar" => a.confirmar_busqueda(),
            // ir NOMBRE: elegir algo que se vea desde aquí.
            "ir" => {
                let c = a.ciudad.as_ref().expect("no hay ciudad");
                let s = c.localizar(&c.ruta.join(arg));
                assert!(s != Sel::Nada, "guion: no veo {:?}", disfrazar(arg));
                a.elegir(s);
            }
            "estado" => {
                let c = a.ciudad.as_ref().expect("no hay ciudad");
                let estado = format!("{} | {:?} | {:?}", c.ruta.display(), c.ruta_de(a.sel), a.aviso.as_ref().map(|x| &x.texto));
                println!("ESTADO {}", disfrazar(&estado));
                if let Some(p) = &a.cine {
                    println!("PULSO {:.2}", p.pulso());
                    println!("CINE {:?} | {:.2} s | pausa {} | fin {} | {:?}", disfrazar(&p.ruta.to_string_lossy()), p.tiempo, p.pausa, p.fin, p.ficha);
                }
            }
            x => panic!("guion: orden desconocida {:?}", disfrazar(x)),
        }
        self.ordenes.pop_front();
    }
}

/// Pasa la mezcla de verdad por un WAV de 16 bits, para oírla o analizarla.
fn volcar_musica(dim: usize, semilla: u32, segundos: u32, archivo: &str) {
    use crate::sonido::{Mezcla, Orden};
    const RITMO: u32 = 44_100;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut m = Mezcla::nueva(RITMO, rx);
    tx.send(Orden::Volumen(1.0)).unwrap();
    tx.send(Orden::Musica(dim, semilla)).unwrap();
    let datos = segundos * RITMO * 4;
    let mut w = vec![];
    w.extend(b"RIFF");
    w.extend((36 + datos).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    w.extend(RITMO.to_le_bytes());
    w.extend((RITMO * 4).to_le_bytes());
    w.extend(b"\x04\0\x10\0data");
    w.extend(datos.to_le_bytes());
    let mut buf = [[0.0; 2]; 441];
    let t0 = Instant::now();
    for _ in 0..segundos * 100 {
        m.llenar(&mut buf, Default::default());
        w.extend(buf.iter().flatten().flat_map(|x| ((x * 32_767.0) as i16).to_le_bytes()));
    }
    println!("MUSICA {}: {:.1} veces más rápido que el tiempo real", disfrazar(archivo), segundos as f32 / t0.elapsed().as_secs_f32());
    std::fs::write(archivo, w).expect("no puedo escribir el wav");
}
