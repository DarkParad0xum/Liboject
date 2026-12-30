//! Bettet Symbol, Manifest und Versionsinformation in die exe ein.

fn main() {
    // Aus Cargo.toml, damit die Dateiversion nie von der Paketversion abweicht
    let (major, minor, patch) = (env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH"));
    let macros = [
        format!("PU_VER_MAJOR={major}"),
        format!("PU_VER_MINOR={minor}"),
        format!("PU_VER_PATCH={patch}"),
        format!("PU_VER_STR=\"{major}.{minor}.{patch}.0\""),
    ];
    embed_resource::compile_for("res/liboject.rc", ["liboject"], &macros).manifest_required().unwrap();
    for path in ["res", "icons"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
