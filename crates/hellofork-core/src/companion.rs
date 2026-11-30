//! The Phone companion server (ticket #13): the same built screens plus the HTTP transport
//! (`src/adapters/transport/http.ts`), on this computer's local network address, behind a pairing token.
//!
//! Adapted from the earlier recipe-video project's `crates/api` router (REST under `/api`, the screens at `/` with an SPA fallback to
//! `index.html`, the constant-time token check). Instead of one route per endpoint, every core API method is
//! `POST /api/<method>` and goes through [`Core::call`], so a new method reaches the phone with no change here;
//! the desktop-only ones ([`api::DESKTOP_ONLY`]) answer 403.
//!
//! Every request carries the pairing token: `Authorization: Bearer <token>` (the transport's calls, the only way
//! into `/api`), `?token=<token>` (the QR code's URL, data-folder photos) or the `hellofork_token` cookie the
//! server sets once the token arrived in the URL (the page's scripts, styles and manifest). Anything else answers
//! 401, except the app icons under `/icons/` (no data; home screens fetch them without the cookie).

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{Path as UrlPath, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, oneshot};
use tokio::task::JoinHandle;
use tower_http::services::{ServeDir, ServeFile};

use crate::api::{self, Core};
use crate::error::{CoreError, ErrorCode, Result};
use crate::photos::{FileKeyStore, PexelsKeyStore};
use crate::types::Companion;

/// The port tried first, so a phone's saved link keeps working across restarts; any free port when it's taken.
pub const PREFERRED_PORT: u16 = 47321;
/// The cookie carrying the pairing token for the page's own files.
pub const TOKEN_COOKIE: &str = "hellofork_token";

/// The running server, if any. Lives in [`Core`].
pub(crate) type Slot = Mutex<Option<Running>>;

#[derive(Debug)]
pub(crate) struct Running {
    companion: Companion,
    shutdown: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

/// The companion when it isn't running.
pub fn stopped() -> Companion {
    Companion {
        running: false,
        url: None,
        token: None,
        qr_svg: None,
    }
}

// ---------- the core methods ----------

impl Core {
    pub(crate) async fn companion_start(&self) -> Result<Companion> {
        let mut slot = self.phone.lock().await;
        if let Some(running) = slot.as_ref() {
            return Ok(running.companion.clone());
        }
        let store = self.store().await?.clone();
        let ip = local_ip_address::local_ip().map_err(|e| {
            CoreError::new(
                ErrorCode::Invalid,
                format!(
                    "This computer has no local network address: connect it to your Wi-Fi ({e})."
                ),
            )
        })?;
        let token = pairing_token(&self.config().data_dir)?;
        let listener = bind(ip).await?;
        let addr = listener
            .local_addr()
            .map_err(|e| CoreError::internal(format!("phone server: {e}")))?;
        let url = companion_url(addr, &token);
        let companion = Companion {
            running: true,
            qr_svg: Some(qr_svg(&url)?),
            url: Some(url),
            token: Some(token.clone()),
        };
        let web = match &self.config().web_dist {
            Some(dir) => Web::Dir(dir.clone()),
            None => Web::Embedded,
        };
        let app = router(Arc::new(self.sibling(store)), token, web);
        let (shutdown, stop) = oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = stop.await;
                })
                .await;
        });
        *slot = Some(Running {
            companion: companion.clone(),
            shutdown,
            task,
        });
        Ok(companion)
    }

    pub(crate) async fn companion_stop(&self) -> Result<Companion> {
        // Taken out first, so the lock isn't held while the server winds down (`phone.status` stays answerable).
        let running = self.phone.lock().await.take();
        if let Some(Running {
            shutdown, mut task, ..
        }) = running
        {
            let _ = shutdown.send(());
            // Open phone connections get a moment to finish; then the server is dropped regardless.
            if tokio::time::timeout(Duration::from_secs(2), &mut task)
                .await
                .is_err()
            {
                task.abort();
            }
        }
        Ok(stopped())
    }

    pub(crate) async fn companion_status(&self) -> Result<Companion> {
        Ok(self
            .phone
            .lock()
            .await
            .as_ref()
            .map_or_else(stopped, |r| r.companion.clone()))
    }
}

/// The URL the QR code encodes: the server's address with the pairing token.
pub fn companion_url(addr: SocketAddr, token: &str) -> String {
    format!("http://{addr}/?token={token}")
}

/// The QR code for `text` as an SVG document.
pub fn qr_svg(text: &str) -> Result<String> {
    let code = qrcode::QrCode::new(text.as_bytes())
        .map_err(|e| CoreError::internal(format!("QR code: {e}")))?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(256, 256)
        .build())
}

/// The pairing token, made once (128 random bits, hex) and kept in `<data dir>/secrets/phone-token`, so a phone
/// that added the page to its home screen stays paired across restarts.
pub fn pairing_token(data_dir: &Path) -> Result<String> {
    let store = FileKeyStore::at(data_dir.join("secrets").join("phone-token"));
    if let Some(token) = store.load()? {
        return Ok(token);
    }
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| CoreError::internal(format!("no randomness for the pairing token: {e}")))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    store.save(Some(&token))?;
    Ok(token)
}

async fn bind(ip: IpAddr) -> Result<TcpListener> {
    match TcpListener::bind(SocketAddr::new(ip, PREFERRED_PORT)).await {
        Ok(l) => Ok(l),
        Err(_) => TcpListener::bind(SocketAddr::new(ip, 0))
            .await
            .map_err(|e| CoreError::internal(format!("phone server on {ip}: {e}"))),
    }
}

// ---------- the router ----------

/// Where the built screens come from.
#[derive(Debug, Clone)]
pub enum Web {
    /// A `dist/` folder on disk.
    Dir(PathBuf),
    /// The copy embedded at build time ([`Embedded`]).
    Embedded,
}

/// The built screens (`pnpm build` → `dist/`). Release builds embed them (the desktop build runs `pnpm build`
/// first); debug builds read the repo's `dist/` at run time. Missing: the API still works, `/` answers 404.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../dist/"]
#[allow_missing = true]
struct Embedded;

#[derive(Clone)]
struct AppState {
    core: Arc<Core>,
    token: Arc<str>,
}

/// The companion's HTTP app: `POST /api/<method>`, `/files/photos/*`, the web manifest and the screens, all
/// behind the pairing token.
pub fn router(core: Arc<Core>, token: String, web: Web) -> Router {
    // Data-folder files, photos only (never the database or secrets): `Transport.fileUrl`.
    let photos = ServeDir::new(core.config().data_dir.join("photos"));
    let state = AppState {
        core,
        token: token.into(),
    };
    let router = Router::new()
        .route("/api/{method}", post(call))
        .route("/manifest.webmanifest", get(manifest))
        .nest_service("/files/photos", photos);
    let router = match web {
        Web::Dir(dist) => router.fallback_service(
            ServeDir::new(&dist).fallback(ServeFile::new(dist.join("index.html"))),
        ),
        Web::Embedded => router.fallback(embedded),
    };
    router
        .layer(middleware::from_fn_with_state(state.clone(), require_token))
        .with_state(state)
}

/// One core API method: the JSON arguments in the body (empty for none), the JSON result back, or the core's
/// `{ code, message }` with a 4xx/5xx status (`toCoreError` in the transport reads it).
async fn call(
    State(state): State<AppState>,
    UrlPath(method): UrlPath<String>,
    body: Bytes,
) -> Response {
    if !api::METHOD_NAMES.contains(&method.as_str()) {
        return failure(CoreError::new(
            ErrorCode::UnknownMethod,
            format!("unknown method {method}"),
        ));
    }
    if !api::allowed_on_phone(&method) {
        return failure(CoreError::new(
            ErrorCode::Unauthorized,
            format!("{method} works on the computer only"),
        ));
    }
    let args = if body.iter().all(u8::is_ascii_whitespace) {
        Value::Null
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => {
                return failure(CoreError::new(
                    ErrorCode::InvalidArgs,
                    format!("{method}: the body is not JSON ({e})"),
                ));
            }
        }
    };
    match state.core.call(&method, args).await {
        Ok(v) => axum::Json(v).into_response(),
        Err(e) => failure(e),
    }
}

/// The HTTP status for a core error.
pub fn status_for(code: ErrorCode) -> StatusCode {
    match code {
        ErrorCode::NotBuiltYet => StatusCode::NOT_IMPLEMENTED,
        ErrorCode::UnknownMethod | ErrorCode::NotFound => StatusCode::NOT_FOUND,
        ErrorCode::InvalidArgs | ErrorCode::Invalid => StatusCode::BAD_REQUEST,
        ErrorCode::Unauthorized => StatusCode::FORBIDDEN,
        ErrorCode::AgentNotInstalled
        | ErrorCode::AgentNotSignedIn
        | ErrorCode::AgentFailed
        | ErrorCode::Upstream => StatusCode::BAD_GATEWAY,
        ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn failure(e: CoreError) -> Response {
    (status_for(e.code), axum::Json(e)).into_response()
}

/// The add-to-home-screen manifest. Served here rather than from `public/` so its start URL carries the token:
/// a home-screen app doesn't share the browser's cookies or tab storage.
async fn manifest(State(state): State<AppState>) -> Response {
    let body = json!({
        "name": "HelloFork",
        "short_name": "HelloFork",
        "description": "This week's Menu, recipes, cook mode and Box, from HelloFork on your computer.",
        "start_url": format!("/?token={}#/menu", state.token),
        "scope": "/",
        "display": "standalone",
        "background_color": "#FAF8F3",
        "theme_color": "#067A46",
        "icons": [
            { "src": "/icons/icon-192.png", "sizes": "192x192", "type": "image/png" },
            { "src": "/icons/icon-512.png", "sizes": "512x512", "type": "image/png" }
        ]
    });
    (
        [(header::CONTENT_TYPE, "application/manifest+json")],
        body.to_string(),
    )
        .into_response()
}

/// The embedded screens, with the SPA fallback to `index.html`.
async fn embedded(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let file = Embedded::get(if path.is_empty() { "index.html" } else { path })
        .or_else(|| Embedded::get("index.html"));
    match file {
        Some(f) => (
            [(header::CONTENT_TYPE, f.metadata.mimetype().to_string())],
            f.data,
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "HelloFork's screens are not built into this binary (run pnpm build).",
        )
            .into_response(),
    }
}

/// Refuses any request without the pairing token. A token in the URL also sets the cookie, so the page's own
/// files (scripts, styles, the manifest) load without it.
async fn require_token(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let token = state.token.as_ref();
    let path = req.uri().path();
    // The app icons carry no data, and a phone fetches the home-screen icon without the cookie.
    if path.starts_with("/icons/") {
        return next.run(req).await;
    }
    let bearer = bearer_token(req.headers()).is_some_and(|t| same(t, token));
    let in_query = query_token(req.uri()).is_some_and(|t| same(t, token));
    // API calls need the Bearer header the transport sends: a cookie alone could ride along on a request
    // another page on the same address (another port) makes.
    let ok = if path.starts_with("/api/") {
        bearer
    } else {
        bearer || in_query || cookie_token(req.headers()).is_some_and(|t| same(t, token))
    };
    if !ok {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(CoreError::new(
                ErrorCode::Unauthorized,
                "This phone is not paired: scan the QR code in HelloFork on your computer.",
            )),
        )
            .into_response();
    }
    let mut res = next.run(req).await;
    if in_query
        && let Ok(cookie) = HeaderValue::from_str(&format!(
            "{TOKEN_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000"
        ))
    {
        res.headers_mut().append(header::SET_COOKIE, cookie);
    }
    res
}

fn query_token(uri: &Uri) -> Option<&str> {
    uri.query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(TOKEN_COOKIE)?.strip_prefix('='))
}

/// Constant-time comparison (the earlier recipe-video project's `token_matches`), so the token can't be guessed byte by byte.
fn same(given: &str, want: &str) -> bool {
    let (given, want) = (given.as_bytes(), want.as_bytes());
    given.len() == want.len()
        && given
            .iter()
            .zip(want)
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}
