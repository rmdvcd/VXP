pub mod auth;
pub mod backup;
pub mod business;
pub mod db;
pub mod error;
pub mod extended;
pub mod handlers;
pub mod inventory;
pub mod migrations;
pub mod security;

/// APIs de registros ya utilizadas por el servidor. Desktop las reutiliza para
/// observar eventos sin duplicar dependencias ni modificar el lockfile.
pub mod tracing_support {
    pub use tracing;
    pub use tracing_subscriber;
}

use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use auth::AuthRateLimiter;
use axum::{
    http::{header, HeaderValue, Method, StatusCode, Uri},
    response::IntoResponse,
    Router,
};
use db::Database;
use error::{AppError, AppResult};
use tower_http::{cors::CorsLayer, timeout::TimeoutLayer};

#[cfg(feature = "tls")]
use axum_server::tls_rustls::RustlsConfig;
#[cfg(feature = "static-web")]
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Database>>,
    auth_rate: Arc<Mutex<AuthRateLimiter>>,
}

impl AppState {
    pub fn new(database: Database) -> Self {
        Self {
            db: Arc::new(Mutex::new(database)),
            auth_rate: Arc::new(Mutex::new(AuthRateLimiter::default())),
        }
    }

    pub fn db(&self) -> AppResult<MutexGuard<'_, Database>> {
        self.db
            .lock()
            .map_err(|_| AppError::Internal("El bloqueo de SQLite está dañado".into()))
    }

    pub fn auth_rate(&self) -> AppResult<MutexGuard<'_, AuthRateLimiter>> {
        self.auth_rate
            .lock()
            .map_err(|_| AppError::Internal("El bloqueo de autenticación está dañado".into()))
    }
}

fn cors_layer() -> CorsLayer {
    let mut layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::HeaderName::from_static("idempotency-key"),
            header::HeaderName::from_static("x-branch-id"),
        ])
        .expose_headers([
            header::HeaderName::from_static("x-total-count"),
            header::HeaderName::from_static("x-limit"),
            header::HeaderName::from_static("x-offset"),
        ]);
    // Sin una lista explícita no se conceden orígenes cruzados. Esto no
    // afecta a la PWA servida por el mismo origen ni al proxy de Desktop.
    if let Ok(configured) = std::env::var("VXP_ALLOW_ORIGINS") {
        let origins = configured
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(HeaderValue::from_str)
            .collect::<Result<Vec<_>, _>>();
        match origins {
            Ok(origins) if !origins.is_empty() => layer = layer.allow_origin(origins),
            _ => tracing::warn!("VXP_ALLOW_ORIGINS no es válido; CORS permanece cerrado"),
        }
    }
    layer
}

/// Composición común para standalone y Desktop: CORS cerrado por defecto,
/// cabeceras de seguridad y un timeout total configurable por solicitud.
pub fn with_common_layers(router: Router) -> Router {
    let timeout_seconds = std::env::var("VXP_REQUEST_TIMEOUT_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(120)
        .clamp(5, 3_600);
    security::with_security_headers(router.layer(cors_layer()).layer(
        TimeoutLayer::with_status_code(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Duration::from_secs(timeout_seconds),
        ),
    ))
}

/// Router HTTP para la API y, con `static-web`, la PWA compilada de SvelteKit.
/// Sin `static-web` solo expone la API.
pub fn app(state: AppState) -> Router {
    let application = handlers::router(state);
    #[cfg(feature = "static-web")]
    {
        let web_dist = std::env::var("VXP_WEB_DIST").unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/web/build")
                .to_string_lossy()
                .into_owned()
        });
        // `spa.html` es el fallback generado por adapter-static; `index.html`
        // pertenece a la ruta raíz prerenderizada y no debe sobrescribirse.
        let spa = PathBuf::from(&web_dist).join("spa.html");
        let fallback = if spa.is_file() {
            spa
        } else {
            // Compatibilidad con directorios generados antes del fallback SPA.
            PathBuf::from(&web_dist).join("index.html")
        };
        let fallback_path = fallback.clone();
        let fallback_service =
            ServeDir::new(web_dist).fallback(axum::routing::any(move |uri: Uri| {
                let fallback = fallback_path.clone();
                async move {
                    if std::path::Path::new(uri.path()).extension().is_some() {
                        return (StatusCode::NOT_FOUND, "Recurso no encontrado").into_response();
                    }
                    match tokio::fs::read(&fallback).await {
                        Ok(bytes) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], bytes)
                            .into_response(),
                        Err(_) => (
                            StatusCode::SERVICE_UNAVAILABLE,
                            "La PWA compilada no est� disponible",
                        )
                            .into_response(),
                    }
                }
            }));
        let application = application.fallback_service(fallback_service);
        with_common_layers(application)
    }
    #[cfg(not(feature = "static-web"))]
    {
        with_common_layers(application)
    }
}

pub async fn run_from_env() -> AppResult<()> {
    let _ = tracing_subscriber::fmt().try_init();
    let database_path = std::env::var("VXP_DB_PATH").unwrap_or_else(|_| "vxp.db".into());
    let database = Database::open(&PathBuf::from(database_path))?;
    let state = AppState::new(database);
    let application = app(state);
    let bind = std::env::var("VXP_LISTEN").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let address: SocketAddr = bind.parse().map_err(|error| {
        AppError::Internal(format!("VXP_LISTEN no es una dirección válida: {error}"))
    })?;

    if !address.ip().is_loopback() && !env_flag("VXP_ALLOW_LAN") {
        return Err(AppError::Validation(
            "Para escuchar en LAN debes confirmar VXP_ALLOW_LAN=true".into(),
        ));
    }
    let certificate = std::env::var("VXP_TLS_CERT").ok();
    let key = std::env::var("VXP_TLS_KEY").ok();
    let tls_configured = certificate.is_some() && key.is_some();
    if !address.ip().is_loopback() && !tls_configured {
        tracing::warn!("API expuesta en LAN sin TLS; usa una red de confianza o configura VXP_TLS_CERT y VXP_TLS_KEY");
    }

    #[cfg(feature = "tls")]
    match (certificate, key) {
        (Some(certificate), Some(key)) => {
            let config = RustlsConfig::from_pem_file(certificate, key)
                .await
                .map_err(|error| AppError::Internal(error.to_string()))?;
            let handle = axum_server::Handle::new();
            let shutdown_handle = handle.clone();
            let shutdown_task = tokio::spawn(async move {
                shutdown_signal().await;
                shutdown_handle.graceful_shutdown(Some(SHUTDOWN_GRACE_PERIOD));
            });
            let result = axum_server::bind_rustls(address, config)
                .handle(handle)
                .serve(application.into_make_service())
                .await;
            shutdown_task.abort();
            return result.map_err(|error| AppError::Internal(error.to_string()));
        }
        (None, None) => {}
        _ => {
            return Err(AppError::Validation(
                "VXP_TLS_CERT y VXP_TLS_KEY deben configurarse juntos".into(),
            ));
        }
    }

    #[cfg(not(feature = "tls"))]
    if certificate.is_some() || key.is_some() {
        return Err(AppError::Validation(
            "Esta compilación no incluye TLS; activa la feature tls".into(),
        ));
    }

    serve_plain(address, application).await
}

const SHUTDOWN_GRACE_PERIOD: Duration = Duration::from_secs(10);

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::warn!(%error, "No se pudo registrar Ctrl+C");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "No se pudo registrar SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

async fn wait_for_shutdown(receiver: &mut tokio::sync::watch::Receiver<bool>) {
    while !*receiver.borrow() {
        if receiver.changed().await.is_err() {
            return;
        }
    }
}

async fn serve_plain(address: SocketAddr, application: Router) -> AppResult<()> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let shutdown_task = tokio::spawn(async move {
        shutdown_signal().await;
        let _ = shutdown_tx.send(true);
    });
    let server_rx = shutdown_rx.clone();
    let server = axum::serve(listener, application).with_graceful_shutdown(async move {
        let mut receiver = server_rx;
        wait_for_shutdown(&mut receiver).await;
    });
    tokio::select! {
        result = server => {
            result.map_err(|error| AppError::Internal(error.to_string()))?;
        }
        _ = async move {
            let mut receiver = shutdown_rx;
            wait_for_shutdown(&mut receiver).await;
            // El temporizador empieza solo después de la señal, no durante el
            // funcionamiento normal del servidor.
            tokio::time::sleep(SHUTDOWN_GRACE_PERIOD).await;
        } => {
            tracing::warn!("El apagado graceful supera el plazo; se cierran las conexiones restantes");
        }
    }
    shutdown_task.abort();
    Ok(())
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false)
}
