//! Mete en el programa todos los idiomas de `lang/`, sin tener que apuntarlos.

use std::{env, fs, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=lang");
    let raiz = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut v: Vec<_> = fs::read_dir(Path::new(&raiz).join("lang")).unwrap().map(|e| e.unwrap().path()).collect();
    v.retain(|p| p.extension().is_some_and(|x| x == "txt"));
    v.sort();
    let filas: String = v.iter().map(|p| format!("({:?}, include_str!({p:?})),\n", p.file_stem().unwrap().to_str().unwrap())).collect();
    let sale = Path::new(&env::var("OUT_DIR").unwrap()).join("idiomas.rs");
    fs::write(sale, format!("&[\n{filas}]")).unwrap();
}
