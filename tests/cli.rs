use std::process::Command;

fn programa() -> Command {
    Command::new(env!("CARGO_BIN_EXE_synthdir84"))
}

#[test]
fn ayuda_sin_ventana_en_los_dos_idiomas() {
    for (idioma, opcion) in [("en", "--anonymous"), ("es", "--anonimo")] {
        let salida = programa().args(["--lang", idioma, "--help"]).output().unwrap();
        assert!(salida.status.success());
        assert!(String::from_utf8_lossy(&salida.stdout).contains(opcion));
    }
}

#[test]
fn rechaza_dimensiones_y_volumen_invalidos_antes_de_abrir_ventana() {
    for args in [
        ["--window", "0x720"],
        ["--ventana", "800x-1"],
        ["--volume", "NaN"],
        ["--volumen", "inf"],
    ] {
        let salida = programa().args(args).output().unwrap();
        assert_eq!(salida.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&salida.stderr).contains(args[0]));
    }
}

#[test]
fn modo_anonimo_tambien_tapa_los_errores_de_arranque() {
    let salida = programa()
        .env("USER", "usuario_prueba_84")
        .args(["--anonymous", "usuario_prueba_84/directorio_inexistente"])
        .output()
        .unwrap();
    assert_eq!(salida.status.code(), Some(2));
    let error = String::from_utf8_lossy(&salida.stderr);
    assert!(error.contains("directorio_inexistente"));
    assert!(!error.contains("usuario_prueba_84"));
}
