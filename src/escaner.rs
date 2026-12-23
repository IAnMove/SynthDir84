//! Lectura del disco. Todo ocurre en hilos aparte: la ciudad nunca se congela
//! esperando a un disco lento. Cada petición lleva un número de generación y
//! los resultados que llegan tarde se tiran.
//!
//! Este módulo SOLO lee. El programa no borra, mueve ni renombra nada.

use crate::letras::disfrazar;
use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::SystemTime;

/// Ventanas que guardamos como mucho por cada torre vecina.
pub const MAX_VENTANAS_HIJA: usize = 2880;
/// A partir de aquí dejamos de contar y ponemos "50000+".
pub const MAX_CONTAR: usize = 50_000;
/// Tope de seguridad para el edificio central y el número de torres.
pub const MAX_VENTANAS_CENTRAL: usize = 200_000;
pub const MAX_TORRES: usize = 12_000;
/// Tope del índice de búsqueda.
pub const MAX_INDICE: usize = 400_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Clase {
    Carpeta,
    Texto,
    Codigo,
    Imagen,
    Audio,
    Video,
    Comprimido,
    Ejecutable,
    Datos,
    Otro,
    Enlace,
    Roto,
    Especial,
}

impl Clase {
    /// Identificador que viaja al shader (el 0 significa "ventana apagada").
    pub fn id(self) -> u8 {
        match self {
            Clase::Carpeta => 1,
            Clase::Texto => 2,
            Clase::Codigo => 3,
            Clase::Imagen => 4,
            Clase::Audio => 5,
            Clase::Video => 6,
            Clase::Comprimido => 7,
            Clase::Ejecutable => 8,
            Clase::Datos => 9,
            Clase::Otro => 10,
            Clase::Enlace => 11,
            Clase::Roto => 12,
            Clase::Especial => 13,
        }
    }

    pub fn color(self) -> [u8; 3] {
        match self {
            Clase::Carpeta => [190, 110, 255],
            Clase::Texto => [150, 215, 255],
            Clase::Codigo => [70, 255, 140],
            Clase::Imagen => [255, 90, 200],
            Clase::Audio => [255, 170, 50],
            Clase::Video => [255, 95, 80],
            Clase::Comprimido => [235, 225, 90],
            Clase::Ejecutable => [60, 255, 235],
            Clase::Datos => [90, 150, 255],
            Clase::Otro => [125, 145, 185],
            Clase::Enlace => [225, 225, 255],
            Clase::Roto => [255, 40, 40],
            Clase::Especial => [180, 180, 120],
        }
    }

    pub fn etiqueta(self) -> &'static str {
        crate::idioma::tr(match self {
            Clase::Carpeta => "clase.carpeta",
            Clase::Texto => "clase.texto",
            Clase::Codigo => "clase.codigo",
            Clase::Imagen => "clase.imagen",
            Clase::Audio => "clase.audio",
            Clase::Video => "clase.video",
            Clase::Comprimido => "clase.comprimido",
            Clase::Ejecutable => "clase.ejecutable",
            Clase::Datos => "clase.datos",
            Clase::Otro => "clase.otro",
            Clase::Enlace => "clase.enlace",
            Clase::Roto => "clase.roto",
            Clase::Especial => "clase.especial",
        })
    }

    pub fn de_nombre(nombre: &OsStr) -> Clase {
        let ext = Path::new(nombre)
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "txt" | "md" | "rst" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "tex" | "epub"
            | "log" | "ppt" | "pptx" | "odp" | "nfo" => Clase::Texto,
            "rs" | "c" | "h" | "cpp" | "hpp" | "cc" | "py" | "js" | "ts" | "tsx" | "jsx" | "go"
            | "java" | "kt" | "rb" | "php" | "cs" | "swift" | "lua" | "sh" | "bash" | "zsh"
            | "fish" | "ps1" | "bat" | "pl" | "html" | "htm" | "css" | "scss" | "vue" | "sql"
            | "gd" | "zig" | "asm" | "s" | "glsl" | "wgsl" | "ipynb" | "r" | "patch" | "diff" => {
                Clase::Codigo
            }
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "ico" | "tif" | "tiff"
            | "heic" | "avif" | "psd" | "xcf" | "raw" | "cr2" | "nef" | "tga" => Clase::Imagen,
            "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "opus" | "mid" | "midi" | "wma"
            | "mod" | "xm" | "it" => Clase::Audio,
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "flv" | "m4v" | "mpg" | "mpeg"
            | "ogv" => Clase::Video,
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "iso" | "img"
            | "deb" | "rpm" | "dmg" | "jar" | "apk" | "cab" | "lz4" => Clase::Comprimido,
            "exe" | "msi" | "com" | "appimage" | "so" | "dll" | "dylib" | "bin" | "run" | "sys"
            | "o" | "a" | "elf" => Clase::Ejecutable,
            "json" | "xml" | "yaml" | "yml" | "toml" | "csv" | "tsv" | "db" | "sqlite"
            | "sqlite3" | "ini" | "cfg" | "conf" | "xls" | "xlsx" | "ods" | "parquet" | "lock"
            | "dat" | "plist" | "env" | "properties" => Clase::Datos,
            _ => Clase::Otro,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entrada {
    /// Nombre real, sin tocar: es lo que usamos para construir rutas.
    pub nombre: OsString,
    pub clase: Clase,
    pub mtime: Option<SystemTime>,
}

#[derive(Clone, Debug)]
pub struct Directorio {
    pub ruta: PathBuf,
    pub nombre: OsString,
    pub entradas: Vec<Entrada>,
    pub total: usize,
    pub bloqueado: bool,
    pub enlace: bool,
}

/// Foto de un directorio y de un nivel por debajo.
#[derive(Clone, Debug)]
pub struct Foto {
    pub ruta: PathBuf,
    pub archivos: Vec<Entrada>,
    pub dirs: Vec<Directorio>,
    pub recortado: bool,
}

#[derive(Clone, Debug)]
pub struct Hallazgo {
    pub ruta: PathBuf,
    /// Nombre en minúsculas y sin acentos, para comparar.
    pub plano: String,
    pub hondo: u16,
    pub dir: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Vista {
    pub tam: Option<u64>,
    pub mtime: Option<SystemTime>,
    pub destino: Option<PathBuf>,
    pub error: Option<String>,
    pub lineas: Vec<String>,
}

pub enum Mensaje {
    Foto(u64, Result<Foto, (PathBuf, String)>),
    Indice(u64, Vec<Hallazgo>, bool),
    Vista(u64, Vista),
}

pub struct Escaner {
    tx: Sender<Mensaje>,
    pub rx: Receiver<Mensaje>,
    pub gen_foto: Arc<AtomicU64>,
    pub gen_indice: Arc<AtomicU64>,
    pub gen_vista: Arc<AtomicU64>,
    /// (hechos, total) para el "accediendo..." del túnel.
    pub progreso: Arc<(AtomicUsize, AtomicUsize)>,
}

impl Escaner {
    pub fn nuevo() -> Self {
        let (tx, rx) = channel();
        Escaner {
            tx,
            rx,
            gen_foto: Default::default(),
            gen_indice: Default::default(),
            gen_vista: Default::default(),
            progreso: Default::default(),
        }
    }

    pub fn pedir_foto(&self, ruta: PathBuf, ocultos: bool) {
        // El índice viejo ya no sirve: que se pare.
        self.parar_indice();
        let gen = self.gen_foto.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, vigente, prog) = (self.tx.clone(), self.gen_foto.clone(), self.progreso.clone());
        std::thread::spawn(move || {
            let sigue = || vigente.load(Ordering::Relaxed) == gen;
            let r = fotografiar(&ruta, ocultos, &sigue, &prog).map_err(|e| (ruta, e));
            let _ = tx.send(Mensaje::Foto(gen, r));
        });
    }

    pub fn parar_indice(&self) {
        self.gen_indice.fetch_add(1, Ordering::SeqCst);
    }

    pub fn pedir_indice(&self, ruta: PathBuf, ocultos: bool) {
        let gen = self.gen_indice.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, vigente) = (self.tx.clone(), self.gen_indice.clone());
        std::thread::spawn(move || {
            indexar(&ruta, ocultos, &mut |lote, fin| {
                vigente.load(Ordering::Relaxed) == gen
                    && tx.send(Mensaje::Indice(gen, lote, fin)).is_ok()
            });
        });
    }

    pub fn pedir_vista(&self, ruta: PathBuf) {
        let gen = self.gen_vista.fetch_add(1, Ordering::SeqCst) + 1;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Mensaje::Vista(gen, ojear(&ruta)));
        });
    }
}

/// En Windows la ruta vacía representa "Mi PC": la ciudad de las unidades.
pub fn es_raiz_unidades(ruta: &Path) -> bool {
    cfg!(windows) && ruta.as_os_str().is_empty()
}

pub fn padre(ruta: &Path) -> Option<PathBuf> {
    if es_raiz_unidades(ruta) {
        return None;
    }
    match ruta.parent() {
        Some(p) => Some(p.to_path_buf()),
        None if cfg!(windows) => Some(PathBuf::new()),
        None => None,
    }
}

fn oculto(e: &fs::DirEntry) -> bool {
    if e.file_name().as_encoded_bytes().first() == Some(&b'.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(m) = e.metadata() {
            return m.file_attributes() & 0x2 != 0; // FILE_ATTRIBUTE_HIDDEN
        }
    }
    false
}

#[cfg(unix)]
fn ejecutable(m: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o111 != 0
}
#[cfg(not(unix))]
fn ejecutable(_: &fs::Metadata) -> bool {
    false
}

fn clave_orden(n: &OsStr) -> String {
    plegar(&n.to_string_lossy())
}

pub fn fotografiar(
    ruta: &Path,
    ocultos: bool,
    sigue: &dyn Fn() -> bool,
    prog: &(AtomicUsize, AtomicUsize),
) -> Result<Foto, String> {
    prog.0.store(0, Ordering::Relaxed);
    prog.1.store(0, Ordering::Relaxed);

    let mut foto = Foto {
        ruta: ruta.to_path_buf(),
        archivos: vec![],
        dirs: vec![],
        recortado: false,
    };
    let mut pendientes: Vec<(PathBuf, OsString, bool)> = vec![];

    if es_raiz_unidades(ruta) {
        // Nos saltamos A: y B: para no despertar disqueteras fantasma.
        for l in b'C'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", l as char));
            if p.exists() {
                pendientes.push((p, format!("{}:", l as char).into(), false));
            }
        }
    } else {
        for e in fs::read_dir(ruta).map_err(|e| e.to_string())? {
            if !sigue() {
                return Err("cancelado".into());
            }
            let Ok(e) = e else { continue };
            if !ocultos && oculto(&e) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let (nombre, camino) = (e.file_name(), e.path());
            if ft.is_dir() {
                pendientes.push((camino, nombre, false));
                continue;
            }
            if foto.archivos.len() >= MAX_VENTANAS_CENTRAL {
                foto.recortado = true;
                continue;
            }
            let entrada = if ft.is_symlink() {
                match fs::metadata(&camino) {
                    Ok(m) if m.is_dir() => {
                        pendientes.push((camino, nombre, true));
                        continue;
                    }
                    Ok(m) => Entrada { nombre, clase: Clase::Enlace, mtime: m.modified().ok() },
                    Err(_) => Entrada { nombre, clase: Clase::Roto, mtime: None },
                }
            } else {
                let m = e.metadata().ok();
                let mut clase = Clase::de_nombre(&nombre);
                if !ft.is_file() {
                    clase = Clase::Especial;
                } else if clase == Clase::Otro && m.as_ref().is_some_and(ejecutable) {
                    clase = Clase::Ejecutable;
                }
                Entrada { nombre, clase, mtime: m.and_then(|m| m.modified().ok()) }
            };
            foto.archivos.push(entrada);
        }
    }

    foto.archivos.sort_by_cached_key(|e| clave_orden(&e.nombre));
    pendientes.sort_by_cached_key(|p| clave_orden(&p.1));
    if pendientes.len() > MAX_TORRES {
        pendientes.truncate(MAX_TORRES);
        foto.recortado = true;
    }
    prog.1.store(pendientes.len(), Ordering::Relaxed);
    // Con miles de torres, menos ventanas en cada una: que quepa en memoria.
    let tope = (2_000_000 / pendientes.len().max(1)).clamp(48, MAX_VENTANAS_HIJA);

    for (camino, nombre, enlace) in pendientes {
        if !sigue() {
            return Err("cancelado".into());
        }
        foto.dirs.push(asomarse(camino, nombre, enlace, ocultos, tope));
        prog.0.fetch_add(1, Ordering::Relaxed);
    }
    Ok(foto)
}

/// Mira qué hay dentro de un subdirectorio, sin bajar más.
fn asomarse(
    ruta: PathBuf,
    nombre: OsString,
    enlace: bool,
    ocultos: bool,
    tope: usize,
) -> Directorio {
    let mut d = Directorio { ruta, nombre, entradas: vec![], total: 0, bloqueado: false, enlace };
    let Ok(lista) = fs::read_dir(&d.ruta) else {
        d.bloqueado = true;
        return d;
    };
    let es_bin = matches!(d.nombre.to_str(), Some("bin" | "sbin"));
    for e in lista.flatten() {
        if !ocultos && oculto(&e) {
            continue;
        }
        d.total += 1;
        if d.total >= MAX_CONTAR {
            break;
        }
        // Leemos algunas de más para que el orden alfabético tenga sentido.
        if d.entradas.len() >= tope * 2 {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        let nombre = e.file_name();
        let clase = if ft.is_dir() {
            Clase::Carpeta
        } else if ft.is_symlink() {
            Clase::Enlace
        } else if !ft.is_file() {
            Clase::Especial
        } else {
            match Clase::de_nombre(&nombre) {
                Clase::Otro if es_bin => Clase::Ejecutable,
                c => c,
            }
        };
        d.entradas.push(Entrada { nombre, clase, mtime: None });
    }
    d.entradas
        .sort_by_cached_key(|e| (e.clase != Clase::Carpeta, clave_orden(&e.nombre)));
    d.entradas.truncate(tope);
    d
}

/// Recorre todo lo que cuelga de `ruta` por niveles, sin seguir enlaces.
/// `emitir` devuelve false cuando ya no interesa el resultado.
pub fn indexar(ruta: &Path, ocultos: bool, emitir: &mut dyn FnMut(Vec<Hallazgo>, bool) -> bool) {
    let evitar = ["/proc", "/sys", "/dev", "/run"];
    let mut cola = VecDeque::from([(ruta.to_path_buf(), 1u16)]);
    if es_raiz_unidades(ruta) {
        cola = (b'C'..=b'Z')
            .map(|l| PathBuf::from(format!("{}:\\", l as char)))
            .filter(|p| p.exists())
            .map(|p| (p, 2))
            .collect();
    }
    let mut lote = vec![];
    let mut total = 0;
    while let Some((dir, hondo)) = cola.pop_front() {
        let Ok(lista) = fs::read_dir(&dir) else { continue };
        for e in lista.flatten() {
            if !ocultos && oculto(&e) {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let camino = e.path();
            let es_dir = ft.is_dir();
            if es_dir
                && !(cfg!(unix) && evitar.iter().any(|x| camino == Path::new(x)))
            {
                cola.push_back((camino.clone(), hondo.saturating_add(1)));
            }
            lote.push(Hallazgo {
                plano: plegar(&e.file_name().to_string_lossy()),
                ruta: camino,
                hondo,
                dir: es_dir,
            });
            total += 1;
            if lote.len() >= 2000 && !emitir(std::mem::take(&mut lote), false) {
                return;
            }
            if total >= MAX_INDICE {
                emitir(lote, true);
                return;
            }
        }
    }
    emitir(lote, true);
}

/// Metadatos y primeras líneas de un archivo para el panel lateral.
pub fn ojear(ruta: &Path) -> Vista {
    let mut v = Vista::default();
    if let Ok(l) = fs::symlink_metadata(ruta) {
        if l.file_type().is_symlink() {
            v.destino = fs::read_link(ruta).ok();
        }
    }
    let m = match fs::metadata(ruta) {
        Ok(m) => m,
        Err(e) => {
            v.error = Some(e.to_string());
            return v;
        }
    };
    v.mtime = m.modified().ok();
    // Nunca abrimos tuberías ni dispositivos: leerlos podría bloquear para siempre.
    if !m.is_file() {
        return v;
    }
    v.tam = Some(m.len());
    let mut buf = vec![];
    match fs::File::open(ruta).and_then(|f| f.take(2048).read_to_end(&mut buf)) {
        Ok(_) => {
            // En modo anónimo, antes de volcar: el hexadecimal también canta.
            if let Ok(t) = std::str::from_utf8(&buf).map(disfrazar) {
                v.lineas = volcar(t.as_bytes());
            } else {
                // Un byte, un carácter: así se busca igual en un binario.
                let t: String = buf.iter().map(|&b| b as char).collect();
                v.lineas = volcar(&disfrazar(&t).chars().map(|c| c as u8).collect::<Vec<_>>());
            }
        }
        Err(e) => v.error = Some(e.to_string()),
    }
    v
}

/// Texto si parece texto; si no, volcado hexadecimal, que queda más de película.
fn volcar(buf: &[u8]) -> Vec<String> {
    let texto = match std::str::from_utf8(buf) {
        Ok(t) => Some(t),
        // Un corte a mitad de carácter en el último byte no cuenta como binario.
        Err(e) if e.valid_up_to() + 4 > buf.len() && e.valid_up_to() > 0 => {
            std::str::from_utf8(&buf[..e.valid_up_to()]).ok()
        }
        Err(_) => None,
    };
    match texto {
        Some(t) if !t.contains('\0') => {
            t.lines().take(18).map(|l| l.replace('\t', "  ")).collect()
        }
        _ => buf
            .chunks(8)
            .take(18)
            .enumerate()
            .map(|(i, c)| {
                let hex: String = c.iter().map(|b| format!("{b:02X} ")).collect();
                let asc: String = c
                    .iter()
                    .map(|&b| if (32..127).contains(&b) { b as char } else { '.' })
                    .collect();
                format!("{:04X}  {hex:<24} {asc}", i * 8)
            })
            .collect(),
    }
}

/// Minúsculas y sin acentos, para ordenar y buscar ("Árbol" == "arbol").
pub fn plegar(s: &str) -> String {
    s.chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foto(p: &Path, ocultos: bool) -> Foto {
        fotografiar(p, ocultos, &|| true, &Default::default()).unwrap()
    }

    struct Tmp(PathBuf);
    impl Tmp {
        fn nuevo(n: &str) -> Tmp {
            let p = std::env::temp_dir().join(format!("exp90-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn foto_basica_y_ocultos() {
        let t = Tmp::nuevo("basica");
        fs::create_dir_all(t.0.join("sub/nieta")).unwrap();
        fs::write(t.0.join("sub/a.mp3"), "x").unwrap();
        fs::write(t.0.join("Ñandú.txt"), "hola").unwrap();
        fs::write(t.0.join(".secreto"), "x").unwrap();
        let f = foto(&t.0, false);
        assert_eq!((f.archivos.len(), f.dirs.len()), (1, 1));
        assert_eq!(f.archivos[0].clase, Clase::Texto);
        let hijas: Vec<_> = f.dirs[0].entradas.iter().map(|e| e.clase).collect();
        assert_eq!(hijas, [Clase::Carpeta, Clase::Audio]);
        assert_eq!(foto(&t.0, true).archivos.len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn enlaces_en_bucle_y_nombres_raros() {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::symlink;
        let t = Tmp::nuevo("raros");
        symlink(&t.0, t.0.join("bucle")).unwrap();
        symlink("/no/existe", t.0.join("roto")).unwrap();
        let raro = OsStr::from_bytes(b"malo\xff\xfe.txt");
        fs::write(t.0.join(raro), "x").unwrap();
        let f = foto(&t.0, false);
        assert!(f.dirs[0].enlace);
        // El nombre no UTF-8 sobrevive intacto: la ruta sigue siendo válida.
        let e = f.archivos.iter().find(|e| e.nombre == raro).unwrap();
        assert!(t.0.join(&e.nombre).exists());
        assert!(f.archivos.iter().any(|e| e.clase == Clase::Roto));
        // El índice no se mete en el bucle.
        let mut n = 0;
        indexar(&t.0, false, &mut |l, _| {
            n += l.len();
            true
        });
        assert_eq!(n, 3);
    }

    #[test]
    fn ruta_inexistente_da_error() {
        assert!(fotografiar(Path::new("/no/existe/x"), false, &|| true, &Default::default()).is_err());
    }

    #[test]
    fn plegado_y_volcado() {
        assert_eq!(plegar("ÁRBOL Ñu"), "arbol nu");
        assert_eq!(plegar("n\u{303}"), "n");
        assert_eq!(volcar(b"uno\ndos"), ["uno", "dos"]);
        assert!(volcar(&[0, 159, 146, 150])[0].starts_with("0000  00 9F"));
        assert!(volcar(b"").is_empty());
    }
}
