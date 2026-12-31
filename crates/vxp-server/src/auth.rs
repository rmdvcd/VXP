use std::{
    collections::{BTreeSet, HashMap},
    time::{Duration, Instant},
};

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration as ChronoDuration, Utc};
use rand::{rngs::OsRng, RngCore};
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use vxp_web_core::model::{Permission, Role};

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
    pub permissions: BTreeSet<Permission>,
}

impl AuthUser {
    pub fn has_permission(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }
}

/// Resuelve los permisos efectivos. El override es JSON porque SQLite no
/// ofrece una columna booleana por módulo y así `[]` distingue "ninguno" de
/// la ausencia de override (`NULL`), que hereda el rol.
pub fn permissions_for(role: Role, overrides: Option<&str>) -> AppResult<BTreeSet<Permission>> {
    let Some(raw) = overrides else {
        return Ok(role.permissions());
    };
    let values: Vec<String> = serde_json::from_str(raw)
        .map_err(|_| AppError::Internal("Los permisos del usuario no son válidos".into()))?;
    let mut permissions = BTreeSet::new();
    for value in values {
        let permission = Permission::parse(&value).ok_or_else(|| {
            AppError::Internal(format!("Permiso de usuario desconocido: {value}"))
        })?;
        permissions.insert(permission);
    }
    Ok(permissions)
}

/// Valida y normaliza una lista recibida de la API antes de persistirla.
pub fn encode_permissions(values: &[String]) -> AppResult<String> {
    let mut permissions = BTreeSet::new();
    for value in values {
        let permission = Permission::parse(value)
            .ok_or_else(|| AppError::Validation(format!("Permiso no válido: {value}")))?;
        permissions.insert(permission);
    }
    serde_json::to_string(
        &permissions
            .iter()
            .map(|permission| permission.as_str())
            .collect::<Vec<_>>(),
    )
    .map_err(|_| AppError::Internal("No se pudieron serializar los permisos".into()))
}

/// Hash válido con los mismos parámetros que `hash_password`. Se usa para
/// usuarios inexistentes para que el costo de verificación no revele si el
/// nombre existe. La contraseña de este hash es solo un valor de prueba.
pub const DUMMY_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$dnhwLWR1bW15LXNhbHQtMzJieXRlcyEhIQ$WHEdAwIDKDtz9gY3hdBKty2/tm20BEhMEbPiaCqWlec";

const AUTH_IDLE_RESET: Duration = Duration::from_secs(24 * 60 * 60);
const AUTH_MAX_BLOCK: Duration = Duration::from_secs(60 * 60);

#[derive(Debug)]
struct AuthAttempt {
    failures: u32,
    lockouts: u32,
    blocked_until: Option<Instant>,
    last_seen: Instant,
}

impl AuthAttempt {
    fn new(now: Instant) -> Self {
        Self {
            failures: 0,
            lockouts: 0,
            blocked_until: None,
            last_seen: now,
        }
    }
}

/// Limitador por proceso. No se confía en X-Forwarded-For: la clave es el
/// nombre normalizado y el estado se comparte entre login y setup.
#[derive(Debug)]
pub struct AuthRateLimiter {
    attempts: HashMap<String, AuthAttempt>,
    max_attempts: u32,
    block_duration: Duration,
}

impl AuthRateLimiter {
    pub fn new(max_attempts: u32, block_duration: Duration) -> Self {
        Self {
            attempts: HashMap::new(),
            max_attempts: max_attempts.max(1),
            block_duration,
        }
    }

    pub fn from_env() -> Self {
        let max_attempts = std::env::var("VXP_AUTH_MAX_ATTEMPTS")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(5)
            .clamp(1, 100);
        let block_seconds = std::env::var("VXP_AUTH_BLOCK_SECONDS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(300)
            .clamp(1, 86_400);
        Self::new(max_attempts, Duration::from_secs(block_seconds))
    }

    pub fn check(&mut self, key: &str) -> AppResult<()> {
        let now = Instant::now();
        let Some((last_seen, blocked_until)) = self
            .attempts
            .get(key)
            .map(|attempt| (attempt.last_seen, attempt.blocked_until))
        else {
            return Ok(());
        };
        if now.duration_since(last_seen) > AUTH_IDLE_RESET {
            self.attempts.remove(key);
            return Ok(());
        }
        if let Some(until) = blocked_until {
            if now < until {
                return Err(AppError::TooManyRequests {
                    retry_after: until.duration_since(now).as_secs().max(1),
                });
            }
            if let Some(attempt) = self.attempts.get_mut(key) {
                attempt.blocked_until = None;
                attempt.last_seen = now;
            }
        }
        Ok(())
    }

    /// Registra un fallo y devuelve los segundos de bloqueo cuando se alcanza
    /// el umbral. Cada bloqueo consecutivo duplica la espera, con un máximo de
    /// una hora; el contador de fallos se reinicia al bloquear.
    pub fn record_failure(&mut self, key: &str) -> Option<u64> {
        let now = Instant::now();
        let attempt = self
            .attempts
            .entry(key.to_owned())
            .or_insert_with(|| AuthAttempt::new(now));
        attempt.last_seen = now;
        attempt.failures = attempt.failures.saturating_add(1);
        if attempt.failures < self.max_attempts {
            return None;
        }
        attempt.failures = 0;
        attempt.lockouts = attempt.lockouts.saturating_add(1);
        let exponent = (attempt.lockouts - 1).min(6);
        let duration = self
            .block_duration
            .saturating_mul(1_u32 << exponent)
            .min(AUTH_MAX_BLOCK);
        attempt.blocked_until = Some(now + duration);
        Some(duration.as_secs().max(1))
    }

    pub fn reset(&mut self, key: &str) {
        self.attempts.remove(key);
    }
}

impl Default for AuthRateLimiter {
    fn default() -> Self {
        Self::from_env()
    }
}

fn argon2() -> AppResult<Argon2<'static>> {
    let params = Params::new(19_456, 2, 1, Some(32))
        .map_err(|error| AppError::Internal(format!("Parámetros Argon2 no válidos: {error}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_password(password: &str) -> AppResult<String> {
    let length = password.chars().count();
    if !(12..=128).contains(&length) {
        return Err(AppError::Validation(
            "La contraseña debe tener entre 12 y 128 caracteres".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    argon2()?
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| AppError::Internal(error.to_string()))
}

pub fn verify_password(password: &str, encoded: &str) -> bool {
    let Ok(hash) = PasswordHash::new(encoded) else {
        return false;
    };
    let Ok(argon2) = argon2() else {
        return false;
    };
    argon2.verify_password(password.as_bytes(), &hash).is_ok()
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
    let expires_at = (now + ChronoDuration::hours(12)).timestamp();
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
            "SELECT u.id, u.username, u.role, u.permission_overrides
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.expires_at > ?2 AND u.active=1",
            rusqlite::params![token_hash, now],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(AppError::from)?;

    match user {
        Some((id, username, role, overrides)) => {
            let role =
                Role::parse(&role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
            let permissions = permissions_for(role, overrides.as_deref())?;
            Ok(AuthUser {
                id,
                username,
                role,
                permissions,
            })
        }
        None => Err(AppError::Unauthorized),
    }
}

pub fn authenticate_admin(db: &Database, authorization: Option<&str>) -> AppResult<AuthUser> {
    let user = authenticate(db, authorization)?;
    require_permission(&user, Permission::Administration)?;
    Ok(user)
}

pub fn require_permission(user: &AuthUser, permission: Permission) -> AppResult<()> {
    if user.has_permission(permission) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub fn require_any_permission(user: &AuthUser, allowed: &[Permission]) -> AppResult<()> {
    if allowed
        .iter()
        .any(|permission| user.has_permission(*permission))
    {
        Ok(())
    } else {
        Err(AppError::Forbidden)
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
        assert!(verify_password(
            "dummy-password-for-vxp",
            DUMMY_PASSWORD_HASH
        ));
        assert!(!verify_password("otra-clave", DUMMY_PASSWORD_HASH));
    }

    #[test]
    fn rate_limiter_blocks_and_can_be_reset() {
        let mut limiter = AuthRateLimiter::new(2, Duration::from_millis(20));
        assert!(limiter.check("admin").is_ok());
        assert_eq!(limiter.record_failure("admin"), None);
        assert!(limiter.record_failure("admin").is_some());
        assert!(matches!(
            limiter.check("admin"),
            Err(AppError::TooManyRequests { .. })
        ));
        limiter.reset("admin");
        assert!(limiter.check("admin").is_ok());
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
    fn permission_overrides_distinguish_inherit_empty_and_invalid() {
        assert_eq!(
            permissions_for(Role::Admin, None).unwrap(),
            Permission::ALL.into_iter().collect::<BTreeSet<_>>()
        );
        assert!(permissions_for(Role::Admin, Some("[]")).unwrap().is_empty());
        assert!(permissions_for(Role::Admin, Some("not-json")).is_err());
        assert!(permissions_for(Role::Admin, Some("[\"unknown\"]")).is_err());
        assert_eq!(
            encode_permissions(&["sales".to_owned(), "sales".to_owned()]).unwrap(),
            "[\"sales\"]"
        );
        assert!(encode_permissions(&["VENTAS".to_owned()]).is_err());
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
