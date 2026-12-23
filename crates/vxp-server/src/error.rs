use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use vxp_core::model::CoreError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Datos no válidos: {0}")]
    Validation(String),
    #[error("No autenticado")]
    Unauthorized,
    #[error("No tienes permisos para realizar esta acción")]
    Forbidden,
    #[error("Recurso no encontrado")]
    NotFound,
    #[error("Conflicto: {0}")]
    Conflict(String),
    #[error("Error de base de datos: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Error interno: {0}")]
    Internal(String),
    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),
}

impl From<CoreError> for AppError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::RevisionConflict { expected, actual } => Self::Conflict(format!(
                "la revisión actual es {actual}; se esperaba {expected}"
            )),
            other => Self::Validation(other.to_string()),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Database(_) | Self::Internal(_) | Self::Io(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        let message = match &self {
            Self::Database(error) => {
                tracing::error!(error = %error, "Error de base de datos");
                "Error interno del servidor".to_owned()
            }
            Self::Internal(error) => {
                tracing::error!(error = %error, "Error interno");
                "Error interno del servidor".to_owned()
            }
            Self::Io(error) => {
                tracing::error!(error = %error, "Error de entrada/salida");
                "Error interno del servidor".to_owned()
            }
            _ => self.to_string(),
        };
        let body = json!({ "error": message });
        (status, Json(body)).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn internal_errors_do_not_expose_technical_details() {
        let response = AppError::Internal("detalle privado".into()).into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(!body.contains("detalle privado"));
        assert!(body.contains("Error interno del servidor"));
    }
}
