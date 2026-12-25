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

/// Identidad comercial autenticada mediante una sesión de usuario.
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

/// Extrae el bearer estricto generado por VXP.
///
/// Los tokens de sesión usan URL_SAFE_NO_PAD: solo admite letras ASCII,
/// números, guion y guion bajo. No se aceptan delimitadores adicionales,
/// comas, espacios ni caracteres de control.
pub fn bearer_token(authorization: Option<&str>) -> Option<&str> {
    let (scheme, token) = authorization?.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer")
        || token.is_empty()
        || token.len() > 256
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return None;
    }
    Some(token)
}

pub fn create_session(db: &mut Database, user_id: &str) -> AppResult<String> {
    let token = random_token();
    let now = Utc::now();
    db.conn().execute(
        "DELETE FROM sessions WHERE expires_at <= ?1",
        rusqlite::params![now.timestamp()],
    )?;
    let expires_at = (now + Duration::hours(12)).timestamp();
    db.conn().execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        rusqlite::params![hash_token(&token), user_id, expires_at],
    )?;
    Ok(token)
}

/// Autentica una sesión de usuario para la API comercial.
pub fn authenticate(db: &Database, authorization: Option<&str>) -> AppResult<AuthUser> {
    let token = bearer_token(authorization).ok_or(AppError::Unauthorized)?;
    let token_hash = hash_token(token);
    let now = Utc::now().timestamp();

    let user = db
        .conn()
        .query_row(
            "SELECT u.id, u.username, u.role
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2",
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
            role: parse_role(&role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?,
        }),
        None => Err(AppError::Unauthorized),
    }
}

pub fn authenticate_admin(db: &Database, authorization: Option<&str>) -> AppResult<AuthUser> {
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
    fn user_session_authorizes_commercial_api() {
        let mut db = Database::in_memory().unwrap();
        let user = db
            .create_user(
                "admin",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "admin",
            )
            .unwrap();
        let session = create_session(&mut db, &user.id).unwrap();
        assert!(authenticate(&db, Some(&format!("Bearer {session}"))).is_ok());
        assert!(authenticate(&db, Some(&format!("Bearer {session}-invalido"))).is_err());
    }

    #[test]
    fn bearer_parser_rejects_ambiguous_or_non_session_tokens() {
        assert_eq!(
            bearer_token(Some("Bearer abc-DEF_123")),
            Some("abc-DEF_123")
        );
        assert_eq!(bearer_token(Some("bearer abc")), Some("abc"));
        for value in [
            "",
            "Bearer",
            "Bearer ",
            "Bearer  abc",
            "Bearer abc def",
            "Bearer abc,def",
            "Bearer abc:def",
            "Bearer\tabc",
            "Basic abc",
            "Bearer tóken",
        ] {
            assert_eq!(bearer_token(Some(value)), None, "debe rechazar {value:?}");
        }
        assert_eq!(bearer_token(None), None);
        assert_eq!(
            bearer_token(Some(&format!("Bearer {}", "a".repeat(257)))),
            None
        );
    }
}
