#[cfg(any(windows, target_os = "linux"))]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(any(windows, target_os = "linux"))]
fn collect_assets(root: &Path, directory: &Path, assets: &mut Vec<(String, PathBuf)>) {
    let mut entries = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("No se pudo leer {}: {error}", directory.display()))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|error| panic!("No se pudo leer {}: {error}", directory.display()));
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_assets(root, &path, assets);
        } else if path.is_file() {
            let relative = path
                .strip_prefix(root)
                .expect("el asset debe estar dentro de apps/web/build")
                .to_string_lossy()
                .replace('\\', "/");
            assets.push((relative, path));
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
fn generate_web_assets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web/build");
    if !root.is_dir() {
        panic!(
            "Falta {}; ejecuta npm --prefix apps/web run build antes de compilar VXP Desktop",
            root.display()
        );
    }
    let mut assets = Vec::new();
    collect_assets(&root, &root, &mut assets);
    assets.sort_by(|left, right| left.0.cmp(&right.0));

    let mut generated = String::from(
        "// Generado por build.rs: la interfaz viaja dentro del programa.\n\
         pub static WEB_ASSETS: &[(&str, &[u8])] = &[\n",
    );
    for (relative, absolute) in assets {
        generated.push_str(&format!(
            "    ({:?}, include_bytes!({:?})),\n",
            relative,
            absolute.to_string_lossy().to_string()
        ));
    }
    generated.push_str("];\n");

    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    fs::write(output.join("web_assets.rs"), generated).expect("No se pudo generar web_assets.rs");
    println!("cargo:rerun-if-changed=../../apps/web/build");
}

#[cfg(any(windows, target_os = "linux"))]
fn main() {
    generate_web_assets();
    // El manifiesto predeterminado lee `permissions/**/*`. El permiso manual
    // de la pantalla local de Conexión se define una sola vez, sin autogenerarlo
    // sobre el mismo archivo durante cada compilación.
    tauri_build::try_build(tauri_build::Attributes::new())
        .expect("No se pudo generar la configuración de Tauri");
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {}
