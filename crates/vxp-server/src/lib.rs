pub mod auth;
pub mod db;
pub mod error;
pub mod handlers;

use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    http::{header, Method},
    Router,
};
use db::Database;
use error::{AppError, AppResult};
use tower_http::cors::{Any, CorsLayer};

#[cfg(feature = "tls")]
use axum_server::tls_rustls::RustlsConfig;
#[cfg(feature = "static-web")]
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    db: Arc<Mutex<Database>>,
}

impl AppState {
    pub fn new(database: Database) -> Self {
        Self {
            db: Arc::new(Mutex::new(database)),
        }
    }

    pub fn db(&self) -> AppResult<MutexGuard<'_, Database>> {
        self.db
            .lock()
            .map_err(|_| AppError::Internal("El bloqueo de SQLite está dañado".into()))
    }
}

/// Router HTTP para la API y, con `static-web`, la PWA compilada de SvelteKit.
/// Sin `static-web` solo expone la API.
pub fn app(state: AppState) -> Router {
    let application = handlers::router(state).layer(
        CorsLayer::new()
            .allow_origin(Any)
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
            ]),
    );
    #[cfg(feature = "static-web")]
    {
        let web_dist = std::env::var("VXP_WEB_DIST").unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../apps/web/build")
                .to_string_lossy()
                .into_owned()
        });
        let index = PathBuf::from(&web_dist).join("index.html");
        application
            .fallback_service(ServeDir::new(web_dist).not_found_service(ServeFile::new(index)))
    }
    #[cfg(not(feature = "static-web"))]
    {
        application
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
            return axum_server::bind_rustls(address, config)
                .serve(application.into_make_service())
                .await
                .map_err(|error| AppError::Internal(error.to_string()));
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

async fn serve_plain(address: SocketAddr, application: Router) -> AppResult<()> {
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(listener, application)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(())
}

fn env_flag(name: &str) -> bool {
    std::env::var(name)
        .map(|value| matches!(value.as_str(), "1" | "true" | "TRUE" | "yes" | "YES"))
        .unwrap_or(false)
}
