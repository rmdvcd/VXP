#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

#[derive(Clone, Default)]
struct AdminSession {
    gateway_url: String,
    token: Option<String>,
    user: Option<AdminUser>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AdminUser {
    id: String,
    username: String,
    role: String,
}

#[derive(Default)]
struct AdminState {
    session: Mutex<AdminSession>,
}

#[derive(Serialize)]
struct PairingResponse {
    token: String,
    url: String,
    native_url: String,
    qr_svg: String,
    expires_at: i64,
}

fn snapshot(state: &AdminState) -> Result<AdminSession, String> {
    state
        .session
        .lock()
        .map(|session| session.clone())
        .map_err(|_| "La sesión local está bloqueada".into())
}

fn save_session(state: &AdminState, session: AdminSession) -> Result<(), String> {
    let mut current = state
        .session
        .lock()
        .map_err(|_| "La sesión local está bloqueada".to_owned())?;
    *current = session;
    Ok(())
}

async fn send(
    session: &AdminSession,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Value, String> {
    if session.gateway_url.trim().is_empty() {
        return Err("Indica la dirección del gateway del móvil primario".into());
    }
    let url = format!(
        "{}{}",
        session.gateway_url.trim_end_matches('/'),
        path
    );
    let client = reqwest::Client::new();
    let mut request = client.request(method, url);
    if let Some(token) = session.token.as_deref() {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request
        .send()
        .await
        .map_err(|error| format!("No se pudo conectar con el móvil primario: {error}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|error| format!("No se pudo leer la respuesta: {error}"))?;
    let value = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    };
    if !status.is_success() {
        let message = value
            .get("error")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("El gateway respondió {status}"));
        return Err(message);
    }
    Ok(value)
}

#[tauri::command]
async fn admin_login(
    state: State<'_, AdminState>,
    gateway_url: String,
    username: String,
    password: String,
) -> Result<AdminUser, String> {
    let session = AdminSession {
        gateway_url: gateway_url.trim().to_owned(),
        ..AdminSession::default()
    };
    let status = send(
        &session,
        reqwest::Method::GET,
        "/api/auth/status",
        None,
    )
    .await?;
    let needs_setup = status
        .get("needs_setup")
        .and_then(Value::as_bool)
        .ok_or_else(|| "El gateway no devolvió el estado de instalación".to_owned())?;
    let auth_path = if needs_setup {
        "/api/auth/setup"
    } else {
        "/api/auth/login"
    };
    let response = send(
        &session,
        reqwest::Method::POST,
        auth_path,
        Some(json!({ "username": username, "password": password })),
    )
    .await?;
    let token = response
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| "El gateway no devolvió una sesión".to_owned())?
        .to_owned();
    let user: AdminUser = serde_json::from_value(
        response
            .get("user")
            .cloned()
            .ok_or_else(|| "El gateway no devolvió el usuario".to_owned())?,
    )
    .map_err(|error| format!("Usuario de respuesta no válido: {error}"))?;
    if user.role != "admin" {
        return Err("El panel requiere un usuario administrador".into());
    }
    save_session(
        &state,
        AdminSession {
            gateway_url: session.gateway_url,
            token: Some(token),
            user: Some(user.clone()),
        },
    )?;
    Ok(user)
}

#[tauri::command]
async fn admin_logout(state: State<'_, AdminState>) -> Result<(), String> {
    let session = snapshot(&state)?;
    if session.token.is_some() {
        let _ = send(&session, reqwest::Method::POST, "/api/auth/logout", None).await;
    }
    save_session(&state, AdminSession::default())
}

#[tauri::command]
async fn admin_health(state: State<'_, AdminState>) -> Result<Value, String> {
    let session = snapshot(&state)?;
    send(&session, reqwest::Method::GET, "/healthz", None).await
}

#[tauri::command]
async fn admin_list_users(state: State<'_, AdminState>) -> Result<Value, String> {
    let session = snapshot(&state)?;
    send(&session, reqwest::Method::GET, "/api/users", None).await
}

#[tauri::command]
async fn admin_create_user(
    state: State<'_, AdminState>,
    username: String,
    password: String,
    role: String,
) -> Result<Value, String> {
    let session = snapshot(&state)?;
    send(
        &session,
        reqwest::Method::POST,
        "/api/users",
        Some(json!({ "username": username, "password": password, "role": role })),
    )
    .await
}

#[tauri::command]
async fn admin_list_devices(state: State<'_, AdminState>) -> Result<Value, String> {
    let session = snapshot(&state)?;
    send(&session, reqwest::Method::GET, "/api/devices", None).await
}

#[tauri::command]
async fn admin_create_pairing(
    state: State<'_, AdminState>,
) -> Result<PairingResponse, String> {
    let session = snapshot(&state)?;
    let response = send(
        &session,
        reqwest::Method::POST,
        "/api/pairing/challenge",
        Some(json!({ "base_url": session.gateway_url })),
    )
    .await?;
    let token = response
        .get("token")
        .and_then(Value::as_str)
        .ok_or_else(|| "El gateway no devolvió un token de emparejamiento".to_owned())?
        .to_owned();
    let expires_at = response
        .get("expires_at")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let mut native_url = reqwest::Url::parse("vxp://pair")
        .map_err(|error| format!("No se pudo crear el enlace nativo: {error}"))?;
    native_url
        .query_pairs_mut()
        .append_pair("token", &token)
        .append_pair("server", session.gateway_url.trim_end_matches('/'));
    let native_url = native_url.to_string();
    let code = qrcode::QrCode::new(native_url.as_bytes())
        .map_err(|error| format!("No se pudo generar el QR: {error}"))?;
    let qr_svg = code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .max_dimensions(220, 220)
        .build();
    Ok(PairingResponse {
        token,
        url: response
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        native_url,
        qr_svg,
        expires_at,
    })
}

#[tauri::command]
async fn admin_revoke_device(state: State<'_, AdminState>, id: String) -> Result<(), String> {
    let session = snapshot(&state)?;
    send(
        &session,
        reqwest::Method::DELETE,
        &format!("/api/devices/{id}"),
        None,
    )
    .await?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(AdminState::default())
        .invoke_handler(tauri::generate_handler![
            admin_login,
            admin_logout,
            admin_health,
            admin_list_users,
            admin_create_user,
            admin_list_devices,
            admin_create_pairing,
            admin_revoke_device
        ])
        .run(tauri::generate_context!())
        .expect("error al ejecutar VXP Connections");
}
