#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            configure_web_assets(app.handle())?;
            if std::env::var("VXP_DISABLE_SERVER").as_deref() != Ok("true") {
                tauri::async_runtime::spawn(async {
                    if let Err(error) = vxp_server::run_from_env().await {
                        eprintln!("No se pudo iniciar el servidor VXP: {error}");
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al ejecutar VXP");
}

fn configure_web_assets(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("VXP_WEB_DIST").is_ok() {
        return Ok(());
    }

    // En una ejecución desde el repository se usa la compilación local.
    let local = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/web/build");
    if local.exists() {
        std::env::set_var("VXP_WEB_DIST", local);
        return Ok(());
    }

    // En un paquete Tauri, los recursos se copian al directorio de recursos.
    if let Ok(resources) = app.path().resource_dir() {
        for candidate in [
            resources.join("apps/web/build"),
            resources.join("build"),
            resources.join("web"),
        ] {
            if candidate.exists() {
                std::env::set_var("VXP_WEB_DIST", candidate);
                break;
            }
        }
    }
    Ok(())
}
