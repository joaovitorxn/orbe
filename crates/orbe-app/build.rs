//! Icone e informacao de versao do executavel. O manifesto vem do GPUI.

fn main() {
    println!("cargo:rerun-if-changed=assets/orbe.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let version = var("CARGO_PKG_VERSION");
    let numbers = format!(
        "{},{},{},0",
        var("CARGO_PKG_VERSION_MAJOR"),
        var("CARGO_PKG_VERSION_MINOR"),
        var("CARGO_PKG_VERSION_PATCH")
    );
    let icon = format!("{}/assets/orbe.ico", var("CARGO_MANIFEST_DIR")).replace('\\', "/");
    let script = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "Orbe"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "orbe"
      VALUE "OriginalFilename", "orbe.exe"
      VALUE "ProductName", "Orbe"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let path = std::path::PathBuf::from(var("OUT_DIR")).join("orbe.rc");
    std::fs::write(&path, script).expect("orbe.rc");
    embed_resource::compile(&path, embed_resource::NONE)
        .manifest_optional()
        .expect("recursos do executável");
}
