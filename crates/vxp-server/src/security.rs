//! Política de seguridad HTTP compartida por la API, la PWA y Desktop.
//!
//! SvelteKit genera una meta CSP con el hash del bootstrap inline. Para no
//! contradecirla, las respuestas HTML reutilizan esa política en la cabecera
//! HTTP. Las respuestas que no son HTML usan una política base sin hashes.

use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderMap, HeaderName, HeaderValue},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    Router,
};

use crate::error::AppError;

const MAX_HTML_BYTES: usize = 8 * 1024 * 1024;
const BASE_CSP: &str = "default-src 'self'; base-uri 'self'; object-src 'none'; frame-ancestors 'none'; form-action 'self'; img-src 'self' data: blob:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; manifest-src 'self'; worker-src 'self' blob:";
const CONTENT_SECURITY_POLICY: HeaderName = HeaderName::from_static("content-security-policy");
const X_CONTENT_TYPE_OPTIONS: HeaderName = HeaderName::from_static("x-content-type-options");
const X_FRAME_OPTIONS: HeaderName = HeaderName::from_static("x-frame-options");
const REFERRER_POLICY: HeaderName = HeaderName::from_static("referrer-policy");
const PERMISSIONS_POLICY: HeaderName = HeaderName::from_static("permissions-policy");
const STRICT_TRANSPORT_SECURITY: HeaderName = HeaderName::from_static("strict-transport-security");

/// Aplica las cabeceras también al fallback de archivos estáticos.
pub fn with_security_headers(router: Router) -> Router {
    router.layer(middleware::from_fn(security_headers))
}

fn is_html(response: &Response) -> bool {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            let value = value.to_ascii_lowercase();
            value.starts_with("text/html") || value.starts_with("application/xhtml+xml")
        })
        .unwrap_or(false)
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lowercase = tag.to_ascii_lowercase();
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        if let Some(start) = lowercase.find(&needle) {
            let start = start + needle.len();
            let end = tag[start..].find(quote)? + start;
            return Some(&tag[start..end]);
        }
    }
    None
}

/// Extrae la meta CSP que SvelteKit calcula para el HTML prerenderizado.
fn html_csp(html: &str) -> Option<String> {
    let lowercase = html.to_ascii_lowercase();
    for (start, _) in lowercase.match_indices("<meta") {
        let tail = &lowercase[start..];
        let end = tail.find('>')? + start;
        let tag = &html[start..end];
        let is_csp = attribute(tag, "http-equiv")
            .map(|value| value.eq_ignore_ascii_case("content-security-policy"))
            .unwrap_or(false);
        if !is_csp {
            continue;
        }
        let mut policy = attribute(tag, "content")?.to_owned();
        if !policy.to_ascii_lowercase().contains("frame-ancestors") {
            policy.push_str("; frame-ancestors 'none'");
        }
        return Some(policy);
    }
    None
}

fn set_header(headers: &mut HeaderMap, name: HeaderName, value: &'static str) {
    headers.insert(name, HeaderValue::from_static(value));
}

fn add_security_headers(response: &mut Response, csp: &str) {
    let headers = response.headers_mut();
    set_header(headers, X_CONTENT_TYPE_OPTIONS, "nosniff");
    set_header(headers, X_FRAME_OPTIONS, "DENY");
    set_header(headers, REFERRER_POLICY, "no-referrer");
    set_header(
        headers,
        PERMISSIONS_POLICY,
        "camera=(), microphone=(), geolocation=(), payment=(), usb=()",
    );
    // Los navegadores ignoran HSTS sobre HTTP; sobre HTTPS queda activo.
    set_header(
        headers,
        STRICT_TRANSPORT_SECURITY,
        "max-age=31536000; includeSubDomains",
    );
    if let Ok(value) = HeaderValue::from_str(csp) {
        headers.insert(CONTENT_SECURITY_POLICY, value);
    } else {
        headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(BASE_CSP));
    }
}

async fn security_headers(request: Request, next: Next) -> Response {
    let response = next.run(request).await;
    if !is_html(&response) {
        let mut response = response;
        add_security_headers(&mut response, BASE_CSP);
        return response;
    }

    // Solo se bufferiza HTML, no backups, CSV, JSON o descargas grandes.
    let (parts, body) = response.into_parts();
    let bytes = match to_bytes(body, MAX_HTML_BYTES).await {
        Ok(bytes) => bytes,
        Err(_) => {
            let mut response = AppError::Internal("No se pudo leer la respuesta HTML".into())
                .into_response();
            add_security_headers(&mut response, BASE_CSP);
            return response;
        }
    };
    let csp = html_csp(&String::from_utf8_lossy(&bytes))
        .unwrap_or_else(|| BASE_CSP.to_owned());
    let mut response = Response::from_parts(parts, Body::from(bytes));
    add_security_headers(&mut response, &csp);
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{response::Html, routing::get};
    use tower::ServiceExt;

    #[test]
    fn extracts_sveltekit_hash_and_adds_frame_ancestors() {
        let html = r#"<html><head><meta http-equiv="content-security-policy" content="default-src 'self'; script-src 'self' 'sha256-abc='"></head></html>"#;
        let policy = html_csp(html).unwrap();
        assert!(policy.contains("sha256-abc="));
        assert!(policy.contains("frame-ancestors 'none'"));
        assert!(!policy.contains("unsafe-eval"));
    }

    #[tokio::test]
    async fn api_and_html_receive_security_headers() {
        let app = with_security_headers(
            Router::new()
                .route("/api/health", get(|| async { "ok" }))
                .route(
                    "/",
                    get(|| async {
                        Html(r#"<meta http-equiv="content-security-policy" content="default-src 'self'; script-src 'self' 'sha256-abc='">"#)
                    }),
                ),
        );
        let api = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(api.headers().get(X_CONTENT_TYPE_OPTIONS).unwrap(), "nosniff");
        assert_eq!(api.headers().get(X_FRAME_OPTIONS).unwrap(), "DENY");
        assert!(api.headers().contains_key(CONTENT_SECURITY_POLICY));

        let html = app
            .oneshot(
                Request::builder()
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let csp = html
            .headers()
            .get(CONTENT_SECURITY_POLICY)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(csp.contains("sha256-abc="));
        assert!(csp.contains("frame-ancestors 'none'"));
        assert!(!csp.contains("unsafe-eval"));
    }
}
