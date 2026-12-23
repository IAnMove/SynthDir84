//! Saca fotogramas de un archivo. Las fotos y los GIF los lee el propio
//! programa; los vídeos (y los formatos raros), `ffmpeg` por tubería. Todo en
//! hilos aparte y sin escribir nada en el disco.

use crate::idioma::tr;
use crate::sonido::Pista;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

/// Lado mayor de lo que subimos a la GPU.
const MAX_FOTO: u32 = 2048;
const MAX_VIDEO: (u32, u32) = (1280, 960);
/// A más velocidad no se gana nada, y las cintas de verdad iban a 25.
const MAX_FPS: f32 = 30.0;

pub struct Cuadro {
    pub t: f32,
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ficha {
    pub dur: Option<f32>,
    pub sonido: bool,
    /// false: solo suena. La carátula de un disco no cuenta como imagen.
    pub imagen: bool,
    pub fps: f32,
}

pub enum Suceso {
    /// Solo con vídeos: qué es y, si suena, por dónde.
    Ficha(Ficha, Option<Arc<Pista>>),
    Cuadro(Cuadro),
    Fin,
    Fallo(String),
}

/// Los procesos de ffmpeg de una cinta.
#[derive(Default)]
struct Procesos {
    muerto: AtomicBool,
    hijos: Mutex<Vec<Child>>,
    pistas: Mutex<Vec<Arc<Pista>>>,
}

impl Procesos {
    /// Arranca un programa y devuelve su salida.
    fn lanzar(&self, mut c: Command) -> Result<std::process::ChildStdout, String> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut hijos = self.hijos.lock().unwrap();
        if self.muerto.load(Relaxed) {
            return Err("cancelado".into());
        }
        let mut h = c.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => tr("fallo.ffmpeg").to_string(),
            _ => e.to_string(),
        })?;
        let salida = h.stdout.take().unwrap();
        hijos.push(h);
        Ok(salida)
    }
}

pub struct Cinta {
    pub rx: Receiver<Suceso>,
    procesos: Arc<Procesos>,
}

impl Drop for Cinta {
    fn drop(&mut self) {
        self.procesos.muerto.store(true, Relaxed);
        for p in self.procesos.pistas.lock().unwrap().iter() {
            p.cerrada.store(true, Relaxed);
        }
        let mut hijos = std::mem::take(&mut *self.procesos.hijos.lock().unwrap());
        for h in &mut hijos {
            let _ = h.kill();
        }
        // Esperarlos podría tardar si el disco va lento: que no lo note nadie.
        std::thread::spawn(move || {
            for mut h in hijos {
                let _ = h.wait();
            }
        });
    }
}

impl Cinta {
    fn con(f: impl FnOnce(&SyncSender<Suceso>, &Arc<Procesos>) -> Result<(), String> + Send + 'static) -> Cinta {
        // Pocos fotogramas de reserva: cada uno pesa varios megas.
        let (tx, rx) = sync_channel(6);
        let procesos = Arc::new(Procesos::default());
        let p = procesos.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match f(&tx, &p) {
                Ok(()) => Suceso::Fin,
                Err(e) => Suceso::Fallo(e),
            });
        });
        Cinta { rx, procesos }
    }

    pub fn imagen(ruta: PathBuf) -> Cinta {
        Cinta::con(move |tx, p| match foto(&ruta, tx) {
            Ok(()) => Ok(()),
            // No volver a intentar con ffmpeg una foto que excede el límite.
            Err(image::ImageError::Limits(_)) => Err(tr("fallo.fotograma").into()),
            Err(_) => foto_rara(&ruta, MAX_FOTO, tx, p),
        })
    }

    /// `ritmo`: muestras por segundo de la tarjeta de sonido, si la hay.
    pub fn video(ruta: PathBuf, desde: f32, ficha: Option<Ficha>, ritmo: Option<u32>) -> Cinta {
        Cinta::con(move |tx, p| {
            let primera = ficha.is_none();
            let ficha = match ficha {
                Some(f) => f,
                None => examinar(&ruta, p)?,
            };
            // Sin imagen ni tarjeta de sonido, al menos que se vea la música.
            let ritmo = if ficha.imagen { ritmo } else { ritmo.or(Some(44_100)) };
            let pista = ritmo.filter(|_| ficha.sonido).map(Pista::nueva);
            if let Some(s) = &pista {
                p.pistas.lock().unwrap().push(s.clone());
                let (ruta, p, s) = (ruta.clone(), p.clone(), s.clone());
                std::thread::spawn(move || {
                    let _ = audio(&ruta, desde, &p, &s);
                    s.completa.store(true, Relaxed);
                });
            }
            tx.send(Suceso::Ficha(ficha, pista)).map_err(|e| e.to_string())?;
            if !ficha.imagen {
                // Lo único que hay que ver es la carátula, y solo hace falta una vez.
                if primera {
                    let _ = foto_rara(&ruta, crate::visor::CARA, tx, p);
                }
                return Ok(());
            }
            video(&ruta, desde, ficha.fps, tx, p)
        })
    }
}

/// ffmpeg y familia: junto al programa, en el PATH o donde los deja Homebrew,
/// que las aplicaciones de macOS lanzadas con el ratón no lo tienen en el PATH.
fn orden(nombre: &str) -> Command {
    let exe = format!("{nombre}{}", std::env::consts::EXE_SUFFIX);
    let junto = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(&exe)));
    let sitios = ["/opt/homebrew/bin", "/usr/local/bin"].map(|d| Path::new(d).join(&exe));
    let en_path = std::env::var_os("PATH")
        .and_then(|p| std::env::split_paths(&p).map(|d| d.join(&exe)).find(|f| f.is_file()));
    let f = junto.filter(|f| f.is_file()).or(en_path).or(sitios.into_iter().find(|f| f.is_file()));
    let mut c = Command::new(f.unwrap_or(exe.into()));
    // Un archivo malicioso podría apuntar a otra parte: solo disco, nada de red.
    c.args(["-v", "error", "-protocol_whitelist", "file,pipe,crypto,data"]);
    c
}

fn examinar(ruta: &Path, p: &Procesos) -> Result<Ficha, String> {
    let mut c = orden("ffprobe");
    c.args(["-of", "default=noprint_wrappers=1", "-show_entries"]);
    c.arg("stream=codec_type,avg_frame_rate:stream_disposition=attached_pic:format=duration").arg(ruta);
    let mut s = String::new();
    p.lanzar(c)?.read_to_string(&mut s).map_err(|e| e.to_string())?;
    interpretar(&s)
}

fn interpretar(s: &str) -> Result<Ficha, String> {
    let (mut tipo, mut fps, mut imagenes) = ("", None, 0);
    let mut f = Ficha { dur: None, sonido: false, imagen: false, fps: 0.0 };
    for l in s.lines() {
        match l.split_once('=') {
            Some(("codec_type", t)) => {
                tipo = t;
                imagenes += (t == "video") as i32;
                f.sonido |= t == "audio";
            }
            Some(("avg_frame_rate", r)) if tipo == "video" && fps.is_none() => {
                // "25/1"; las grabaciones de pantalla suelen decir "0/0".
                fps = r
                    .split_once('/')
                    .and_then(|(a, b)| Some(a.parse::<f32>().ok()? / b.parse::<f32>().ok()?))
                    .filter(|x| x.is_finite() && *x > 0.1);
            }
            Some(("DISPOSITION:attached_pic", "1")) if tipo == "video" => imagenes -= 1,
            Some(("duration", d)) => f.dur = d.parse().ok().filter(|x: &f32| *x > 0.0),
            _ => {}
        }
    }
    f.fps = fps.unwrap_or(MAX_FPS).min(MAX_FPS);
    f.imagen = imagenes > 0;
    if f.imagen || f.sonido { Ok(f) } else { Err(tr("fallo.no_se_lee").into()) }
}

fn video(ruta: &Path, desde: f32, fps: f32, tx: &SyncSender<Suceso>, p: &Procesos) -> Result<(), String> {
    let mut c = orden("ffmpeg");
    let (w, h) = MAX_VIDEO;
    // Píxeles cuadrados, dimensiones pares y sin agrandar nada.
    let k = format!("min(1\\,min({w}/(iw*sar)\\,{h}/ih))");
    c.args(["-nostdin", "-ss", &format!("{desde:.3}"), "-i"]).arg(ruta);
    c.args(["-an", "-sn", "-vf"]);
    c.arg(format!("fps={fps}:start_time=0,scale=w='max(2\\,trunc({k}*iw*sar/2)*2)':h='max(2\\,trunc({k}*ih/2)*2)',setsar=1"));
    c.args(["-c:v", "pam", "-pix_fmt", "rgba", "-f", "image2pipe", "-"]);
    let n = cuadros(p.lanzar(c)?, |n, mut q| {
        q.t = desde + n as f32 / fps;
        tx.send(Suceso::Cuadro(q)).is_ok()
    })?;
    // Saltar más allá del final no es un fallo; no sacar nada de nada, sí.
    if n == 0 && desde == 0.0 { Err(tr("fallo.no_se_lee").into()) } else { Ok(()) }
}

fn audio(ruta: &Path, desde: f32, p: &Procesos, s: &Pista) -> Result<(), String> {
    let mut c = orden("ffmpeg");
    c.args(["-nostdin", "-ss", &format!("{desde:.3}"), "-i"]).arg(ruta);
    c.args(["-vn", "-sn", "-af", "aresample=async=1:first_pts=0", "-ac", "2", "-ar", &s.ritmo.to_string()]);
    c.args(["-f", "f32le", "-"]);
    let mut e = p.lanzar(c)?;
    let mut buf = [0u8; 16_384];
    let mut hay = 0;
    let mut m = Vec::with_capacity(buf.len() / 8);
    loop {
        match e.read(&mut buf[hay..]) {
            Ok(0) => return Ok(()),
            Ok(n) => hay += n,
            Err(e) => return Err(e.to_string()),
        }
        let justo = hay - hay % 8;
        m.clear();
        m.extend(buf[..justo].as_chunks::<8>().0.iter().map(|b| {
            [f32::from_le_bytes([b[0], b[1], b[2], b[3]]), f32::from_le_bytes([b[4], b[5], b[6], b[7]])]
        }));
        buf.copy_within(justo..hay, 0);
        hay -= justo;
        if !s.llenar(&m) {
            return Ok(());
        }
    }
}

/// Parte un chorro de imágenes PAM. Devuelve cuántas ha habido.
fn cuadros(e: impl Read, mut cada: impl FnMut(usize, Cuadro) -> bool) -> Result<usize, String> {
    let mut e = BufReader::with_capacity(1 << 20, e);
    let mut n = 0;
    loop {
        let (mut ancho, mut alto) = (0u32, 0u32);
        loop {
            let mut l = String::new();
            if e.read_line(&mut l).map_err(|e| e.to_string())? == 0 {
                return Ok(n);
            }
            match l.trim_end().split_once(' ') {
                Some(("WIDTH", x)) => ancho = x.parse().unwrap_or(0),
                Some(("HEIGHT", x)) => alto = x.parse().unwrap_or(0),
                None if l == "ENDHDR\n" => break,
                _ => {}
            }
        }
        if !(1..=8192).contains(&ancho) || !(1..=8192).contains(&alto) {
            return Err(tr("fallo.fotograma").into());
        }
        let mut rgba = vec![0; (ancho * alto * 4) as usize];
        if e.read_exact(&mut rgba).is_err() {
            return Ok(n); // cortado a medias
        }
        if !cada(n, Cuadro { t: 0.0, ancho, alto, rgba }) {
            return Ok(n + 1);
        }
        n += 1;
    }
}

fn a_cuadro(i: DynamicImage, max: u32, t: f32) -> Cuadro {
    let i = if i.width().max(i.height()) > max { i.thumbnail(max, max) } else { i };
    let i = i.into_rgba8();
    Cuadro { t, ancho: i.width(), alto: i.height(), rgba: i.into_raw() }
}

fn limites_foto() -> image::Limits {
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(1 << 30);
    lim
}

fn limitar_foto(d: &mut impl ImageDecoder) -> image::ImageResult<()> {
    // from_decoder, a diferencia de ImageReader::decode, no descuenta los píxeles de salida.
    let mut lim = limites_foto();
    lim.reserve(d.total_bytes())?;
    d.set_limits(lim)
}

fn foto(ruta: &Path, tx: &SyncSender<Suceso>) -> image::ImageResult<()> {
    // Si la cabecera no identifica el formato (TGA), conservar la extensión.
    let mut r = ImageReader::open(ruta)?.with_guessed_format()?;
    r.limits(limites_foto());
    let formato = r.format();
    let mut d = r.into_decoder()?;
    limitar_foto(&mut d)?;
    // Los móviles guardan la foto tumbada y una nota de cómo girarla.
    let giro = d.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut i = DynamicImage::from_decoder(d)?;
    i.apply_orientation(giro);
    let _ = tx.send(Suceso::Cuadro(a_cuadro(i, MAX_FOTO, 0.0)));

    // ¿Se mueve? Los GIF y WebP animados dan vueltas hasta que cierren.
    let abrir = || File::open(ruta).map(BufReader::new);
    let mut t = 0.0;
    loop {
        let fotogramas = match formato {
            Some(image::ImageFormat::Gif) => {
                let mut g = image::codecs::gif::GifDecoder::new(abrir()?)?;
                g.set_limits(limites_foto())?; // El iterador ya descuenta los fotogramas.
                g.into_frames()
            }
            Some(image::ImageFormat::WebP) => {
                let mut w = image::codecs::webp::WebPDecoder::new(abrir()?)?;
                if !w.has_animation() {
                    return Ok(());
                }
                limitar_foto(&mut w)?;
                w.into_frames()
            }
            _ => return Ok(()),
        };
        let mut n = 0;
        for f in fotogramas {
            // Uno estropeado a mitad: nos quedamos con lo que haya.
            let Ok(f) = f else { break };
            let (a, b) = f.delay().numer_denom_ms();
            let ms = a as f32 / b.max(1) as f32;
            let c = a_cuadro(f.into_buffer().into(), MAX_VIDEO.0, t);
            if tx.send(Suceso::Cuadro(c)).is_err() {
                return Ok(());
            }
            // Los navegadores también tratan "sin prisa" como una décima.
            t += if ms <= 10.0 { 0.1 } else { ms / 1000.0 };
            n += 1;
        }
        if n < 2 {
            return Ok(());
        }
    }
}

/// SVG, AVIF, PSD, la carátula de un disco: lo que ffmpeg sepa abrir.
fn foto_rara(ruta: &Path, max: u32, tx: &SyncSender<Suceso>, p: &Procesos) -> Result<(), String> {
    let mut c = orden("ffmpeg");
    c.args(["-nostdin", "-i"]).arg(ruta).args(["-an", "-frames:v", "1", "-vf"]);
    c.arg(format!("scale=w='min({max}\\,iw)':h='min({max}\\,ih)':force_original_aspect_ratio=decrease"));
    c.args(["-c:v", "pam", "-pix_fmt", "rgba", "-f", "image2pipe", "-"]);
    match cuadros(p.lanzar(c)?, |_, q| tx.send(Suceso::Cuadro(q)).is_ok())? {
        0 => Err(tr("fallo.formato").into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // TGA sin comprimir de 1x1, con un píxel BGR.
    const TGA: [u8; 21] = [0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 24, 0, 10, 20, 30];

    #[test]
    fn tga_sin_ffmpeg() {
        use std::io::Write;
        let ruta = std::env::temp_dir().join(format!("synthdir84-{}.tga", std::process::id()));
        File::create_new(&ruta).unwrap().write_all(&TGA).unwrap();
        let (tx, rx) = sync_channel(1);
        let leida = foto(&ruta, &tx);
        std::fs::remove_file(ruta).unwrap();
        leida.unwrap();
        let Suceso::Cuadro(q) = rx.try_recv().unwrap() else { panic!("falta el píxel") };
        assert_eq!(q.rgba, [30, 20, 10, 255]);
    }

    #[test]
    fn rechaza_fotos_gigantes_antes_de_reservar_los_pixeles() {
        let mut cabecera = TGA;
        cabecera[12..16].fill(255); // 65535 x 65535
        let mut d = image::codecs::tga::TgaDecoder::new(&cabecera[..]).unwrap();
        assert!(matches!(limitar_foto(&mut d), Err(image::ImageError::Limits(_))));
    }

    #[test]
    fn ficha_de_ffprobe() {
        let f = interpretar("codec_type=video\navg_frame_rate=25/1\ncodec_type=audio\navg_frame_rate=0/0\nduration=20.5\n");
        assert_eq!(f, Ok(Ficha { dur: Some(20.5), sonido: true, imagen: true, fps: 25.0 }));
        // Las grabaciones de pantalla de GNOME.
        let f = interpretar("codec_type=video\navg_frame_rate=0/0\nduration=N/A\n");
        assert_eq!(f, Ok(Ficha { dur: None, sonido: false, imagen: true, fps: 30.0 }));
        // Un mp3 con carátula no es un vídeo.
        let f = interpretar("codec_type=audio\nDISPOSITION:attached_pic=0\ncodec_type=video\navg_frame_rate=0/0\nDISPOSITION:attached_pic=1\nduration=3\n");
        assert_eq!(f, Ok(Ficha { dur: Some(3.0), sonido: true, imagen: false, fps: 30.0 }));
        assert!(interpretar("").is_err());
    }

    #[test]
    fn chorro_de_pam() {
        let uno = |w: u32, h: u32| {
            let mut v = format!("P7\nWIDTH {w}\nHEIGHT {h}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n").into_bytes();
            v.extend(vec![b'\n'; (w * h * 4) as usize]); // píxeles que parecen saltos de línea
            v
        };
        let mut s = [uno(3, 2), uno(5, 7)].concat();
        s.extend(&uno(4, 4)[..90]); // y un tercero cortado
        let mut v = vec![];
        assert_eq!(cuadros(&s[..], |_, c| { v.push((c.ancho, c.alto, c.rgba.len())); true }), Ok(2));
        assert_eq!(v, [(3, 2, 24), (5, 7, 140)]);
        assert!(cuadros(&b"P7\nWIDTH 99999999\nHEIGHT 9\nENDHDR\n"[..], |_, _| true).is_err());
    }
}
