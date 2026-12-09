//! Embarque l'icone et les informations de version dans l'exe Windows.
//! Si l'outil de ressources manque, on continue sans : le build ne casse jamais.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/papier.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let rc_path = out_dir.join("papier.rc");
    let rc = r#"1 ICON "assets/papier.ico"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Samkartel"
      VALUE "FileDescription", "Papier - outils PDF en local"
      VALUE "FileVersion", "0.1.0"
      VALUE "InternalName", "papier"
      VALUE "LegalCopyright", "MIT - 2026 Samkartel"
      VALUE "OriginalFilename", "Papier.exe"
      VALUE "ProductName", "Papier"
      VALUE "ProductVersion", "0.1.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#;
    if std::fs::write(&rc_path, rc).is_err() {
        return;
    }

    // MinGW : windres -> objet COFF. MSVC : rc.exe -> .res.
    let compiled = out_dir.join("papier_res.o");
    let windres = Command::new("windres")
        .args([
            "-i".to_string(),
            rc_path.display().to_string(),
            "-o".to_string(),
            compiled.display().to_string(),
            "-O".to_string(),
            "coff".to_string(),
        ])
        .status();

    let produced = if matches!(windres, Ok(s) if s.success()) {
        Some(compiled)
    } else {
        let res = out_dir.join("papier_res.res");
        let rc_exe = Command::new("rc")
            .args([
                "/nologo".to_string(),
                "/fo".to_string(),
                res.display().to_string(),
                rc_path.display().to_string(),
            ])
            .status();
        match rc_exe {
            Ok(s) if s.success() => Some(res),
            _ => None,
        }
    };

    match produced {
        Some(path) => println!("cargo:rustc-link-arg={}", path.display()),
        None => println!("cargo:warning=icone non embarquee (windres/rc introuvable)"),
    }
}
