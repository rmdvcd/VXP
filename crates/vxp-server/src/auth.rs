use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration, Utc};
use rand::{rngs::OsRng, RngCore};
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use vxp_core::model::Role;

use crate::{
    db::Database,
    error::{AppError, AppResult},
};

/// Identidad comercial. Un token de dispositivo nunca produce este valor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: Role,
}

pub fn hash_password(password: &str) -> AppResult<String> {
    if password.chars().count() < 12 {
        return Err(AppError::Validation(
            "La contraseña debe tener al menos 12 caracteres".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| AppError::Internal(error.to_string()))
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let Ok(hash) = PasswordHash::new(encoded) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}

pub fn random_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

pub fn create_session(db: &mut Database, user_id: &str) -> AppResult<String> {
    create_session_inner(db, user_id, None)
}

pub fn create_device_session(
    db: &mut Database,
    user_id: &str,
    device_id: &str,
) -> AppResult<String> {
    create_session_inner(db, user_id, Some(device_id))
}

fn create_session_inner(
    db: &mut Database,
    user_id: &str,
    device_id: Option<&str>,
) -> AppResult<String> {
    let token = random_token();
    let expires_at = (Utc::now() + Duration::hours(12)).timestamp();
    db.conn().execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at, device_id) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![hash_token(&token), user_id, expires_at, device_id],
    )?;
    Ok(token)
}

/// Autentica únicamente sesiones de usuario. Los tokens de emparejamiento se
/// reservan para registrar una conexión y no conceden lectura ni ventas.
pub fn authenticate(db: &Database, authorization: Option<&str>) -> AppResult<AuthUser> {
    let token = authorization
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| !value.is_empty())
        .ok_or(AppError::Unauthorized)?;
    let token_hash = hash_token(token);
    let now = Utc::now().timestamp();

    let user = db
        .conn()
        .query_row(
            "SELECT u.id, u.username, u.role
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2
               AND (s.device_id IS NULL OR EXISTS (
                   SELECT 1 FROM devices d
                   WHERE d.id = s.device_id AND d.revoked_at IS NULL
               ))
             ",
            rusqlite::params![token_hash, now],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(AppError::from)?;

    match user {
        Some((id, username, role)) => Ok(AuthUser {
            id,
            username,
            role: parse_role(&role)
                .ok_or_else(|| AppError::Internal("Rol desconocido".into()))?,
        }),
        None => Err(AppError::Unauthorized),
    }
}

/// Las rutas de administración de conexiones exigen un usuario administrador;
/// un dispositivo emparejado no puede utilizarlas con su token de conexión.
pub fn authenticate_connection_admin(
    db: &Database,
    authorization: Option<&str>,
) -> AppResult<AuthUser> {
    let user = authenticate(db, authorization)?;
    require_role(&user, &[Role::Admin])?;
    Ok(user)
}

pub fn require_role(user: &AuthUser, allowed: &[Role]) -> AppResult<()> {
    if allowed.contains(&user.role) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn parse_role(value: &str) -> Option<Role> {
    match value {
        "admin" => Some(Role::Admin),
        "manager" => Some(Role::Manager),
        "operator" => Some(Role::Operator),
        "reader" => Some(Role::Reader),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    #[test]
    fn passwords_are_hashed_and_verified() {
        let encoded = hash_password("una-clave-segura-de-prueba").unwrap();
        assert_ne!(encoded, "una-clave-segura-de-prueba");
        assert!(verify_password("una-clave-segura-de-prueba", &encoded));
        assert!(!verify_password("incorrecta", &encoded));
        assert!(hash_password("corta").is_err());
    }

    #[test]
    fn tokens_are_random_and_hashed() {
        let first = random_token();
        let second = random_token();
        assert_ne!(first, second);
        assert_ne!(hash_token(&first), first);
    }

    #[test]
    fn device_credentials_do_not_authorize_commercial_api() {
        let mut db = Database::in_memory().unwrap();
        let user = db
            .create_user(
                "admin",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "admin",
            )
            .unwrap();
        let challenge = db
            .create_pairing_challenge("http://192.168.1.2:8787")
            .unwrap();
        let credentials = db
            .complete_pairing(&challenge.token, "Android", vxp_core::model::DeviceRole::Secondary)
            .unwrap();
        assert!(authenticate(&db, Some(&format!("Bearer {}", credentials.token))).is_err());
        let session = create_session(&mut db, &user.id).unwrap();
        assert!(authenticate(&db, Some(&format!("Bearer {session}"))).is_ok());
        let device_session = create_device_session(&mut db, &user.id, &credentials.id).unwrap();
        assert!(authenticate(&db, Some(&format!("Bearer {device_session}"))).is_ok());
        db.revoke_device(&credentials.id).unwrap();
        assert!(authenticate(&db, Some(&format!("Bearer {device_session}"))).is_err());
    }
}
