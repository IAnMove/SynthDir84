// En Windows, sin consola detrás.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod cine;
mod cinta;
mod ciudad;
mod escaner;
mod guion;
mod hud;
mod idioma;
mod letras;
mod plano;
mod render;
mod sinte;
mod sonido;
mod tema;
mod visor;
mod vuelo;

use idioma::{con, tr};
use macroquad::{input::utils, prelude::*};
use std::path::PathBuf;

/// (en español, en los demás idiomas, clave de lo que hace). Valen siempre las dos.
const OPCIONES: [(&str, &str, &str); 12] = [
    ("--lang XX", "--lang XX", "uso.lang"),
    ("--tema N", "--theme N", "uso.tema"),
    ("--anonimo", "--anonymous", "uso.anonimo"),
    ("--volumen N", "--volume N", "uso.volumen"),
    ("--sin-musica", "--no-music", "uso.musica"),
    ("--sin-sonido", "--no-sound", "uso.sonido"),
    ("--raton-libre", "--free-mouse", "uso.raton"),
    ("--sin-intro", "--no-intro", "uso.intro"),
    ("--sin-crt", "--no-crt", "uso.crt"),
    ("--ventana WxH", "--window WxH", "uso.ventana"),
    ("--guion \"...\"", "--script \"...\"", "uso.guion"),
    ("-h, --help", "-h, --help", "uso.ayuda"),
];

fn uso() -> String {
    let es = idioma::codigo().starts_with("es");
    let opciones = OPCIONES.map(|(a, b, k)| format!("  {:<18}{}\n", if es { a } else { b }, con(k, &[("lista", &idioma::lista())])));
    let (titulo, forma, fin) = (tr("uso.titulo"), tr("uso.forma"), tr("uso.fin"));
    format!("SynthDir84: {titulo}\n\n  synthdir84 {forma}\n\n{}\n{fin}", opciones.concat())
}

#[derive(Clone)]
struct Args {
    ruta: Option<PathBuf>,
    tema: usize,
    intro: bool,
    crt: bool,
    anonimo: bool,
    musica: bool,
    sonido: bool,
    raton_libre: bool,
    volumen: f32,
    ventana: (i32, i32),
    guion: Option<String>,
}

/// Se leen una sola vez, para que un error lo sea siempre.
fn args() -> Result<Args, String> {
    static ARGS: std::sync::OnceLock<Result<Args, String>> = std::sync::OnceLock::new();
    ARGS.get_or_init(leer_args).clone()
}

fn leer_args() -> Result<Args, String> {
    // También se pueden ver rutas en los errores de arranque y de traducción.
    let anonimo = |v: &std::ffi::OsStr| matches!(v.to_str(), Some("--anonimo" | "--anónimo" | "--anonymous"));
    if std::env::args_os().skip(1).any(|v| anonimo(&v)) {
        letras::ponerse_disfraz();
    }
    let mut a = Args {
        ruta: None,
        tema: 0,
        intro: true,
        crt: true,
        anonimo: false,
        musica: true,
        sonido: true,
        raton_libre: false,
        volumen: 0.5,
        ventana: (1280, 720),
        guion: None,
    };
    // Lo primero, el idioma: hasta los errores tienen que salir en él.
    let l = std::env::args_os().skip_while(|x| x != "--lang").nth(1);
    if let Some(l) = l.and_then(|v| v.into_string().ok()) {
        idioma::poner(&l)?;
    }
    let mut it = std::env::args_os().skip(1);
    while let Some(x) = it.next() {
        let op = x.to_str().unwrap_or_default();
        let mal = |k| con(k, &[("opcion", &op)]);
        let mut valor = || it.next().and_then(|v| v.into_string().ok()).ok_or_else(|| mal("error.falta_valor"));
        match op {
            "-h" | "--help" => {
                println!("{}", uso());
                std::process::exit(0);
            }
            "--lang" => drop(valor()?),
            "--tema" | "--theme" => a.tema = valor()?.parse().map_err(|_| mal("error.numero"))?,
            "--sin-intro" | "--no-intro" => a.intro = false,
            "--sin-crt" | "--no-crt" => a.crt = false,
            _ if anonimo(&x) => a.anonimo = true,
            "--sin-musica" | "--sin-música" | "--no-music" => a.musica = false,
            "--sin-sonido" | "--no-sound" => a.sonido = false,
            "--raton-libre" | "--ratón-libre" | "--free-mouse" => a.raton_libre = true,
            "--volumen" | "--volume" => {
                let v = valor()?.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| mal("error.numero"))?;
                a.volumen = v.clamp(0.0, 100.0) / 100.0;
            }
            "--guion" | "--script" => a.guion = Some(valor()?),
            "--ventana" | "--window" => {
                a.ventana = valor()?
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|&(w, h)| w > 0 && h > 0)
                    .ok_or_else(|| mal("error.ventana"))?;
            }
            _ if op.starts_with("--") => return Err(mal("error.opcion")),
            _ => a.ruta = Some(x.into()),
        }
    }
    Ok(a)
}

/// Ruta absoluta de partida. Sin argumento, la carpeta personal.
fn partida(r: Option<PathBuf>) -> Result<PathBuf, String> {
    let r = r.or_else(std::env::home_dir).unwrap_or_else(|| ".".into());
    // canonicalize en Windows devuelve rutas \\?\ que otros programas no entienden.
    let abs = if cfg!(windows) { std::path::absolute(&r) } else { r.canonicalize() };
    let abs = abs.map_err(|e| format!("{}: {e}", r.display()))?;
    match abs.metadata() {
        Ok(m) if m.is_dir() => Ok(abs),
        Ok(_) => Ok(abs.parent().map(Into::into).unwrap_or(abs)),
        Err(e) => Err(format!("{}: {e}", r.display())),
    }
}

/// Opciones y directorio de partida. Si algo está mal, aquí se acaba.
fn inicio() -> (Args, PathBuf) {
    args().and_then(|a| Ok((a.clone(), partida(a.ruta)?))).unwrap_or_else(|e| {
        eprintln!("synthdir84: {}\n\n{}", letras::disfrazar(&e), uso());
        std::process::exit(2);
    })
}

fn config() -> macroquad::conf::Conf {
    let (w, h) = inicio().0.ventana;
    macroquad::conf::Conf {
        miniquad_conf: miniquad::conf::Conf {
            window_title: "SynthDir84".into(),
            window_width: w,
            window_height: h,
            platform: miniquad::conf::Platform {
                linux_wm_class: "synthdir84",
                // Los guiones van a toda pastilla, sin esperar al monitor.
                swap_interval: inicio().0.guion.map(|_| 0),
                ..Default::default()
            },
            ..Default::default()
        },
        draw_call_vertex_capacity: render::VERTICES,
        draw_call_index_capacity: render::INDICES,
        ..Default::default()
    }
}

/// Si la ventana tiene el foco. miniquad lo cuenta como minimizar y restaurar.
struct Foco(bool);

impl miniquad::EventHandler for Foco {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn window_minimized_event(&mut self) {
        self.0 = false;
    }
    fn window_restored_event(&mut self) {
        self.0 = true;
    }
}

#[macroquad::main(config)]
async fn main() {
    let (args, ruta) = inicio();
    if args.anonimo {
        println!("{}", con("uso.alias", &[("nombre", &letras::ponerse_disfraz())]));
    }
    let mut guion = args.guion.as_deref().map(guion::Guion::nuevo);
    let mut app = app::App::nueva(ruta, args.intro);
    app.tema = args.tema % tema::TEMAS.len();
    app.crt = args.crt;
    app.raton_libre = args.raton_libre;
    app.simulado = guion.is_some();
    (app.volumen, app.con_musica) = (args.volumen, args.musica);
    if args.sonido && guion.is_none() {
        match sonido::Sonido::abrir() {
            Ok(s) => app.sonido = s,
            Err(e) => eprintln!("synthdir84: {}", con("error.sin_sonido", &[("motivo", &e)])),
        }
        app.sonido.mandar(sonido::Orden::Volumen(app.volumen));
        app.sonido.mandar(sonido::Orden::ConMusica(app.con_musica));
        if args.intro {
            app.sonido.mandar(sonido::Orden::Efecto(sinte::Efecto::Modem));
        }
    }
    let mut render = render::Render::nuevo();
    let hud = hud::Hud::nuevo();

    let oyente = utils::register_input_subscriber();
    let mut foco = Foco(true);

    while !app.salir {
        let dt = if guion.is_some() { 1.0 / 60.0 } else { get_frame_time().min(0.05) };
        if guion.is_none() {
            utils::repeat_all_miniquad_input(&mut foco, oyente);
            app.foco = foco.0;
            app.entrada(dt);
        }
        app.avanzar(dt);
        let tema = app.paleta();
        if app.obra != app::Obra::Nada {
            if let Some(c) = &app.ciudad {
                render.construir(c, &tema, app.obra == app::Obra::Relevo);
            }
            app.obra = app::Obra::Nada;
        }
        if let Some(q) = app.cine.as_mut().and_then(|p| p.nuevo.take()) {
            render.fotograma(&q);
        }
        if guion.as_ref().is_none_or(|g| g.quiere_foto()) {
            let fx = app.efectos();
            let salto = app.costura(screen_width() / screen_height());
            render.pintar(&app.plato(), salto.as_ref().map(|(c, p)| (c, p.as_ref())), &fx);
            if salto.is_none() {
                render.olvidar_vieja();
            }
            hud.dibujar(&app, &tema);
            render.revelar(&tema, &fx);
        }
        if let Some(g) = &mut guion {
            g.paso(&mut app, dt);
        }
        next_frame().await
    }
}
