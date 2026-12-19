//! Adaptador para ejecutar el backend autoritativo dentro del móvil primario.
//!
//! La interfaz UniFFI es deliberadamente pequeña: la app nativa inicia y detiene
//! el servicio; las operaciones comerciales siguen pasando por la API REST y las
//! reglas permanecen en `vxp-core`.

use std::{
    net::SocketAddr,
    path::Path,
    sync::{mpsc, Mutex, OnceLock},
    thread::{self, JoinHandle},
    time::Duration,
};

use tokio::sync::oneshot;
use vxp_server::{app, db::Database, AppState};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum MobileBackendError {
    #[error("La dirección de escucha no es válida: {0}")]
    InvalidAddress(String),
    #[error("El backend ya está ejecutándose en este dispositivo")]
    AlreadyRunning,
    #[error("No se pudo iniciar el backend: {0}")]
    StartFailed(String),
    #[error("No se pudo detener el backend: {0}")]
    StopFailed(String),
}

struct RunningBackend {
    shutdown: oneshot::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

static RUNNING: OnceLock<Mutex<Option<RunningBackend>>> = OnceLock::new();

fn running() -> &'static Mutex<Option<RunningBackend>> {
    RUNNING.get_or_init(|| Mutex::new(None))
}

/// Inicia SQLite y la API en el móvil primario. Devuelve la URL local que la
/// aplicación puede usar para comprobar `/healthz`.
#[uniffi::export]
pub fn start_mobile_backend(
    database_path: String,
    bind_address: String,
) -> Result<String, MobileBackendError> {
    let bind: SocketAddr = bind_address
        .parse()
        .map_err(|error| MobileBackendError::InvalidAddress(format!("{bind_address}: {error}")))?;
    let mut slot = running()
        .lock()
        .map_err(|_| MobileBackendError::StartFailed("estado bloqueado".into()))?;
    if slot.is_some() {
        return Err(MobileBackendError::AlreadyRunning);
    }

    let (ready_tx, ready_rx) = mpsc::channel();
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let database_path_for_thread = database_path.clone();
    let thread = thread::Builder::new()
        .name("vxp-mobile-backend".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = ready_tx.send(Err(error.to_string()));
                    return;
                }
            };
            runtime.block_on(async move {
                let prepared = async {
                    let database = Database::open(Path::new(&database_path_for_thread))
                        .map_err(|error| error.to_string())?;
                    let listener = tokio::net::TcpListener::bind(bind)
                        .await
                        .map_err(|error| error.to_string())?;
                    let local_address = listener
                        .local_addr()
                        .map_err(|error| error.to_string())?;
                    let application = app(AppState::new(database));
                    Ok::<_, String>((listener, application, format!("http://{local_address}")))
                }
                .await;

                match prepared {
                    Ok((listener, application, url)) => {
                        if ready_tx.send(Ok(url)).is_err() {
                            return;
                        }
                        if let Err(error) = axum::serve(listener, application)
                            .with_graceful_shutdown(async {
                                let _ = shutdown_rx.await;
                            })
                            .await
                        {
                            eprintln!("VXP mobile backend stopped with error: {error}");
                        }
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                    }
                }
            });
        })
        .map_err(|error| MobileBackendError::StartFailed(error.to_string()))?;

    let result = ready_rx.recv_timeout(Duration::from_secs(15));
    match result {
        Ok(Ok(url)) => {
            *slot = Some(RunningBackend {
                shutdown: shutdown_tx,
                thread: Some(thread),
            });
            Ok(url)
        }
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(MobileBackendError::StartFailed(error))
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            // Si el hilo termina después, el envío fallará porque se elimina
            // el receptor y no arrancará el servicio. No bloqueamos la app
            // esperando una base SQLite o un bind que no responde.
            drop(ready_rx);
            let _ = shutdown_tx.send(());
            Err(MobileBackendError::StartFailed(
                "el arranque del backend excedió 15 segundos".into(),
            ))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            let _ = thread.join();
            Err(MobileBackendError::StartFailed(
                "el hilo de arranque terminó sin respuesta".into(),
            ))
        }
    }
}

/// Detiene el servicio y cierra el hilo del runtime Tokio.
#[uniffi::export]
pub fn stop_mobile_backend() -> Result<(), MobileBackendError> {
    let handle = running()
        .lock()
        .map_err(|_| MobileBackendError::StopFailed("estado bloqueado".into()))?
        .take()
        .ok_or(MobileBackendError::StopFailed("no está ejecutándose".into()))?;
    let _ = handle.shutdown.send(());
    if let Some(thread) = handle.thread {
        thread
            .join()
            .map_err(|_| MobileBackendError::StopFailed("el hilo no terminó".into()))?;
    }
    Ok(())
}

#[uniffi::export]
pub fn mobile_backend_status() -> String {
    match running().lock() {
        Ok(slot) if slot.is_some() => "running".into(),
        _ => "stopped".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_listen_address() {
        assert!(matches!(
            start_mobile_backend(":memory:".into(), "not-an-address".into()),
            Err(MobileBackendError::InvalidAddress(_))
        ));
    }
}
