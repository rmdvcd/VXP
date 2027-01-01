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
use vxp_web_core::model::{
    capabilities_for_legacy_permissions, legacy_permissions_for_capabilities, Capability, Permission,
    Role,
};

use crate::{
    db::Database,
    error::{AppError, AppResult},
};

/// Cuenta técnica creada únicamente al inicializar una base nueva.
/// Admin pertenece al desarrollador; Jefe es la cuenta del dueño del negocio.
pub const BOOTSTRAP_ADMIN_USERNAME: &str = "admin";
pub const BOOTSTRAP_ADMIN_PIN: &str = "910409";

/// Identidad comercial autenticada mediante una sesión de usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: String,
    pub username: String,
    pub role: Role,
    pub permissions: BTreeSet<Permission>,
    pub capabilities: BTreeSet<Capability>,
}

impl AuthUser {
    pub fn has_permission(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    pub fn has_capability(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }
}

fn override_values(raw: &str) -> AppResult<Vec<String>> {
    serde_json::from_str(raw)
        .map_err(|_| AppError::Internal("Los permisos del usuario no son válidos".into()))
}

/// Resuelve los permisos legacy efectivos. El override es JSON porque SQLite
/// no ofrece una columna booleana por módulo y así `[]` distingue "ninguno" de
/// la ausencia de override (`NULL`), que hereda el rol. Una lista con
/// capacidades nuevas se proyecta a los permisos legacy para clientes viejos.
pub fn permissions_for(role: Role, overrides: Option<&str>) -> AppResult<BTreeSet<Permission>> {
    let Some(raw) = overrides else {
        return Ok(role.permissions());
    };
    let values = override_values(raw)?;
    let mut permissions = BTreeSet::new();
    let mut capabilities = BTreeSet::new();
    for value in values {
        if let Some(permission) = Permission::parse(&value) {
            permissions.insert(permission);
        } else if let Some(capability) = Capability::parse(&value) {
            capabilities.insert(capability);
        } else {
            return Err(AppError::Internal(format!(
                "Permiso de usuario desconocido: {value}"
            )));
        }
    }
    permissions.extend(legacy_permissions_for_capabilities(&capabilities));
    if role != Role::Admin {
        // El umbrella es una proyección para la cuenta técnica Admin. Un rol
        // comercial o un dispositivo Secundaria no lo hereda ni lo recupera
        // mediante un override legacy.
        permissions.remove(&Permission::Administration);
    }
    Ok(permissions)
}

/// Convierte los valores de un override en capacidades sin aplicar el rol del
/// destino. Esta proyección se usa también para validar lo que se va a guardar:
/// filtrar sólo al autenticar permitiría que un valor reservado reapareciera al
/// promocionar después la cuenta a Admin.
fn requested_capabilities(values: &[String]) -> AppResult<BTreeSet<Capability>> {
    let mut capabilities = BTreeSet::new();
    for value in values {
        if let Some(capability) = Capability::parse(value) {
            capabilities.insert(capability);
        } else if let Some(permission) = Permission::parse(value) {
            capabilities.extend(capabilities_for_legacy_permissions(&BTreeSet::from([permission])));
        } else {
            return Err(AppError::Internal(format!(
                "Permiso de usuario desconocido: {value}"
            )));
        }
    }
    Ok(capabilities)
}

/// Resuelve las capacidades granulares. Los overrides legacy se proyectan a
/// capacidades equivalentes; una lista vacía concederá explícitamente ninguno.
pub fn capabilities_for(role: Role, overrides: Option<&str>) -> AppResult<BTreeSet<Capability>> {
    let mut capabilities = match overrides {
        Some(raw) => requested_capabilities(&override_values(raw)?)?,
        None => role.capabilities(),
    };
    if role != Role::Admin {
        // Estas dos capacidades son técnica del desarrollador, no permisos
        // comerciales heredables. El filtro también cubre overrides legados
        // ya persistidos y defaults de roles antiguos.
        capabilities.remove(&Capability::CashReopen);
        capabilities.remove(&Capability::LicenseDelete);
    }
    Ok(capabilities)
}

fn is_reserved_capability(capability: Capability) -> bool {
    matches!(capability, Capability::CashReopen | Capability::LicenseDelete)
}

/// Normaliza un override antes de persistirlo. Los permisos legacy distintos
/// de `administration` se conservan; el umbrella se expande a sus capacidades
/// seguras para que no pueda reactivar una capacidad reservada al cambiar el
/// rol. `preserve_explicit_reserved` sólo debe activarse cuando un Admin entrega
/// explícitamente el override en la misma solicitud; un override conservado se
/// normaliza siempre sin capacidades reservadas.
pub(crate) fn normalize_override_for_storage(
    raw: &str,
    preserve_explicit_reserved: bool,
) -> AppResult<String> {
    let values = override_values(raw)?;
    let mut normalized = BTreeSet::<String>::new();
    for value in values {
        if let Some(capability) = Capability::parse(&value) {
            if preserve_explicit_reserved || !is_reserved_capability(capability) {
                normalized.insert(capability.as_str().to_owned());
            }
        } else if let Some(permission) = Permission::parse(&value) {
            if permission == Permission::Administration {
                let administrative = capabilities_for_legacy_permissions(&BTreeSet::from([permission]));
                for capability in administrative {
                    // Un override heredado no debe reactivar capacidades
                    // reservadas al promocionar. Sólo un override nuevo y
                    // explícito de Admin puede conservarlas.
                    if preserve_explicit_reserved || !is_reserved_capability(capability) {
                        normalized.insert(capability.as_str().to_owned());
                    }
                }
            } else {
                normalized.insert(permission.as_str().to_owned());
            }
        } else {
            return Err(AppError::Internal(format!(
                "Permiso de usuario desconocido: {value}"
            )));
        }
    }
    serde_json::to_string(&normalized.into_iter().collect::<Vec<_>>())
        .map_err(|_| AppError::Internal("No se pudieron serializar los permisos".into()))
}

/// Valida los valores reservados en el override original antes de persistirlo.
///
/// Las capacidades administrativas granulares son delegables (por ejemplo,
/// `users_manage`, `settings_manage`, `audit_read`, `backup_create`,
/// `backup_restore` y `license_manage`). `cash_reopen` y `license_delete` son
/// exclusivas de Admin. El umbrella legacy `administration` se conserva por
/// compatibilidad, pero su proyección para no-Admin retira esas dos capacidades
/// y no devuelve `Permission::Administration` como permiso efectivo.
pub fn ensure_override_delegation(actor_role: Role, overrides: Option<&str>) -> AppResult<()> {
    if actor_role == Role::Admin {
        return Ok(());
    }
    let Some(raw) = overrides else {
        return Ok(());
    };
    for value in override_values(raw)? {
        if let Some(capability) = Capability::parse(&value) {
            if matches!(capability, Capability::CashReopen | Capability::LicenseDelete) {
                return Err(AppError::Forbidden);
            }
        } else if Permission::parse(&value).is_none() {
            return Err(AppError::Internal(format!(
                "Permiso de usuario desconocido: {value}"
            )));
        }
        // Un Permission legacy, incluido administration, se proyecta después
        // con capabilities_for; aquí sólo se rechazan valores granulares
        // reservados escritos explícitamente.
    }
    Ok(())
}

/// Comprueba que una delegación no supere las capacidades efectivas del
/// actuante. Admin técnico puede conceder expresamente las capacidades
/// reservadas; para cualquier otro actor, cada capacidad nueva debe estar ya
/// presente en su sesión y las reservadas siempre se rechazan.
///
/// El segundo conjunto es el de capacidades *nuevas* para el destino. Así una
/// edición que sólo sanea un override heredado no se bloquea por valores que el
/// propio target ya tenía, mientras que una promoción o un override nuevo sí
/// exige delegar todas las capacidades que añade.
pub fn ensure_capability_delegation(
    actor_role: Role,
    actor_capabilities: &BTreeSet<Capability>,
    capabilities: &BTreeSet<Capability>,
) -> AppResult<()> {
    if actor_role == Role::Admin {
        return Ok(());
    }
    if capabilities.iter().any(|capability| {
        is_reserved_capability(*capability) || !actor_capabilities.contains(capability)
    }) {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

/// Valida y normaliza una lista legacy recibida de la API antes de persistirla.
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

/// Valida y normaliza capacidades granulares antes de persistirlas en el mismo
/// campo JSON, admitiendo así overrides legacy y nuevos sin una migración destructiva.
pub fn encode_capabilities(values: &[String]) -> AppResult<String> {
    let mut capabilities = BTreeSet::new();
    for value in values {
        let capability = Capability::parse(value)
            .ok_or_else(|| AppError::Validation(format!("Capacidad no válida: {value}")))?;
        capabilities.insert(capability);
    }
    serde_json::to_string(
        &capabilities
            .iter()
            .map(|capability| capability.as_str())
            .collect::<Vec<_>>(),
    )
    .map_err(|_| AppError::Internal("No se pudieron serializar las capacidades".into()))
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
    let is_pin = matches!(length, 4 | 6) && password.bytes().all(|byte| byte.is_ascii_digit());
    // Se admiten PIN de 4/6 dígitos y las contraseñas legacy de 12–128
    // caracteres. La validación por rol decide cuál debe usar cada cuenta nueva.
    if !is_pin && !(12..=128).contains(&length) {
        return Err(AppError::Validation(
            "El PIN debe tener 4 o 6 dígitos numéricos; la contraseña legacy debe tener entre 12 y 128 caracteres".into(),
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
            let capabilities = capabilities_for(role, overrides.as_deref())?;
            Ok(AuthUser {
                id,
                username,
                role,
                permissions,
                capabilities,
            })
        }
        None => Err(AppError::Unauthorized),
    }
}

pub fn authenticate_admin(db: &Database, authorization: Option<&str>) -> AppResult<AuthUser> {
    let user = authenticate(db, authorization)?;
    require_capability(&user, Capability::UsersManage)?;
    Ok(user)
}

pub fn require_capability(user: &AuthUser, capability: Capability) -> AppResult<()> {
    if user.has_capability(capability) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub fn require_any_capability(user: &AuthUser, allowed: &[Capability]) -> AppResult<()> {
    if allowed
        .iter()
        .any(|capability| user.has_capability(*capability))
    {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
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
    fn developer_capabilities_cannot_be_delegated_by_jefe() {
        let technical = BTreeSet::from([Capability::CashReopen, Capability::LicenseDelete]);
        let jefe_capabilities = Role::Jefe.capabilities();
        assert!(ensure_capability_delegation(
            Role::Jefe,
            &jefe_capabilities,
            &technical,
        )
        .is_err());
        assert!(ensure_capability_delegation(
            Role::Admin,
            &BTreeSet::new(),
            &technical,
        )
        .is_ok());
        let commercial = BTreeSet::from([Capability::SalesWrite, Capability::UsersManage]);
        assert!(ensure_capability_delegation(
            Role::Jefe,
            &jefe_capabilities,
            &commercial,
        )
        .is_ok());

        // Tener users_manage no autoriza a delegar capacidades que el actor no
        // posee, aunque el destino tenga ese rol por defecto.
        let restricted_actor = BTreeSet::from([Capability::UsersManage]);
        assert!(ensure_capability_delegation(
            Role::Supervisor,
            &restricted_actor,
            &BTreeSet::from([Capability::SalesWrite]),
        )
        .is_err());
        assert!(ensure_capability_delegation(
            Role::Supervisor,
            &restricted_actor,
            &BTreeSet::from([Capability::UsersManage]),
        )
        .is_ok());
    }

    #[test]
    fn non_admin_overrides_do_not_reactivate_technical_admin_capabilities() {
        let legacy = capabilities_for(Role::Jefe, Some("[\"administration\"]")).unwrap();
        assert_eq!(
            legacy,
            BTreeSet::from([
                Capability::PanelRead,
                Capability::UsersManage,
                Capability::SettingsManage,
                Capability::AuditRead,
                Capability::BackupCreate,
                Capability::BackupRestore,
                Capability::LicenseManage,
            ])
        );
        assert!(!legacy.contains(&Capability::CashReopen));
        assert!(!legacy.contains(&Capability::LicenseDelete));
        assert!(permissions_for(Role::Jefe, Some("[\"administration\"]"))
            .unwrap()
            .is_empty());
        let granular = capabilities_for(Role::Vendedor, Some("[\"license_delete\"]")).unwrap();
        assert!(!granular.contains(&Capability::LicenseDelete));
        let admin_legacy = capabilities_for(Role::Admin, Some("[\"administration\"]")).unwrap();
        assert!(admin_legacy.contains(&Capability::LicenseDelete));
        assert!(permissions_for(Role::Admin, Some("[\"administration\"]"))
            .unwrap()
            .contains(&Permission::Administration));

        // La validación de delegación usa el override original: filtrarlo al
        // autenticar no debe permitir guardar valores reservados para Admin.
        for actor in [Role::Jefe, Role::Supervisor, Role::Vendedor] {
            for reserved in ["[\"cash_reopen\"]", "[\"license_delete\"]"] {
                assert!(matches!(
                    ensure_override_delegation(actor, Some(reserved)),
                    Err(AppError::Forbidden)
                ));
            }
            assert!(ensure_override_delegation(actor, Some("[\"administration\"]")).is_ok());
            assert!(ensure_override_delegation(
                actor,
                Some("[\"users_manage\",\"settings_manage\",\"audit_read\"]")
            )
            .is_ok());
        }
        for reserved in [
            "[\"administration\"]",
            "[\"cash_reopen\"]",
            "[\"license_delete\"]",
        ] {
            assert!(ensure_override_delegation(Role::Admin, Some(reserved)).is_ok());
        }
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
