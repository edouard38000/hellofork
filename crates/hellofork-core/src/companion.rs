//! The Phone companion server (ticket #13): the same built screens plus the HTTP transport
//! (`src/adapters/transport/http.ts`), on this computer's local network address, behind a pairing token.
//!
//! Adapted from the earlier recipe-video project's `crates/api` router (REST under `/api`, the screens at `/` with an SPA fallback to
//! `index.html`, the constant-time token check). Instead of one route per endpoint, every core API method is
//! `POST /api/<method>` and goes through [`Core::call`], so a new method reaches the phone with no change here;
//! the desktop-only ones ([`api::DESKTOP_ONLY`]) answer 403.
//!
//! The address (ticket #54): the server listens on one private LAN address (Wi-Fi or Ethernet: 192.168/16, 10/8,
//! 172.16/12), never a VPN's or CGNAT's (100.64/10, utun, Tailscale, WireGuard...) while a LAN one exists
//! ([`lan_addresses`]); when several fit, the Phone screen lets the person pick (`phone.start` with `address`).
//! Turned on, it stays on across restarts: [`saved`] remembers it, and Core turns it back on at the next start,
//! with the same token and, when it is still there, the same address.
//!
//! Every request carries the pairing token: `Authorization: Bearer <token>` (the transport's calls, the only way
//! into `/api`), `?token=<token>` (the QR code's URL, data-folder files) or the `hellofork_token` cookie the
//! server sets once the token arrived in the URL (the page's scripts, styles and manifest). Anything else answers
//! 401, except the app icons under `/icons/` (no data; home screens fetch them without the cookie).

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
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
use crate::secret_file::SecretFile;
use crate::store::Store;
use crate::types::Companion;

/// The port tried first, so a phone's saved link keeps working across restarts; any free port when it's taken.
pub const PREFERRED_PORT: u16 = 47321;
/// The cookie carrying the pairing token for the page's own files.
pub const TOKEN_COOKIE: &str = "hellofork_token";
/// The file (in the data folder) saying the companion is on, and on which address: it starts again at launch.
pub const STATE_FILE: &str = "phone.json";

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
        address: None,
        addresses: Vec::new(),
    }
}

// ---------- the address ----------

/// How well an address suits the phone link; lower is better, `None` is never used.
fn rank(name: &str, ip: IpAddr) -> Option<u8> {
    let IpAddr::V4(v4) = ip else {
        // A phone reaches an IPv6 link-local address only with its zone; HelloFork serves IPv4.
        return None;
    };
    if v4.is_loopback()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_broadcast()
        || v4.is_multicast()
    {
        return None;
    }
    let [a, b, ..] = v4.octets();
    let cgnat = a == 100 && (64..128).contains(&b);
    let tunnel = is_tunnel(name);
    Some(match (v4.is_private(), tunnel, cgnat) {
        (true, false, _) => 0,
        (false, false, false) => 1,
        (true, true, _) => 2,
        _ => 3,
    })
}

/// A VPN, tunnel or virtual network (a VM's or containers' bridge): not the network the phone is on.
fn is_tunnel(name: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "utun",
        "tun",
        "tap",
        "wg",
        "ppp",
        "ipsec",
        "gif",
        "stf",
        "awdl",
        "llw",
        "anpi",
        "bridge",
        "docker",
        "br-",
        "veth",
        "virbr",
        "vboxnet",
        "vmnet",
        "zt",
        "tailscale",
    ];
    const WORDS: &[&str] = &[
        "vpn",
        "tailscale",
        "zerotier",
        "wireguard",
        "virtual",
        "vethernet",
        "hyper-v",
        "vmware",
        "loopback",
        "wsl",
        "tunnel",
    ];
    let name = name.to_ascii_lowercase();
    // Loopback: `lo`, `lo0` (not Windows' "Local Area Connection").
    let loopback = name
        .strip_prefix("lo")
        .is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()));
    loopback
        || PREFIXES.iter().any(|p| name.starts_with(p))
        || WORDS.iter().any(|w| name.contains(w))
}

/// Where a private range sits in the order: home Wi-Fi's 192.168 first, then 10, then 172.16.
fn range_order(ip: Ipv4Addr) -> u8 {
    match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    }
}

/// The addresses the phone link can listen on, best first, from the computer's network interfaces (name,
/// address): the private LAN ones (Wi-Fi, Ethernet) on a real interface when there is one, else every usable
/// one (another LAN, then a VPN's or CGNAT's). Loopback, link-local and IPv6 addresses are never used.
pub fn lan_addresses(interfaces: &[(String, IpAddr)]) -> Vec<Ipv4Addr> {
    let mut ranked: Vec<(u8, u8, Ipv4Addr)> = Vec::new();
    for (name, ip) in interfaces {
        if let (Some(r), IpAddr::V4(v4)) = (rank(name, *ip), ip)
            && !ranked.iter().any(|(_, _, seen)| seen == v4)
        {
            let order = if r == 0 { range_order(*v4) } else { 0 };
            ranked.push((r, order, *v4));
        }
    }
    // Stable: interfaces of one rank keep the OS's order.
    ranked.sort_by_key(|(r, order, _)| (*r, *order));
    let best = ranked.first().map(|(r, _, _)| *r);
    ranked
        .into_iter()
        .filter(|(r, _, _)| best != Some(0) || *r == 0)
        .map(|(_, _, ip)| ip)
        .collect()
}

/// This computer's interfaces (name, address); none when the OS won't list them.
fn interfaces() -> Vec<(String, IpAddr)> {
    local_ip_address::list_afinet_netifas().unwrap_or_default()
}

// ---------- staying on across restarts ----------

/// The companion was on when HelloFork closed.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    /// The address it listened on.
    pub address: Option<String>,
}

/// Whether the companion was on when HelloFork last closed ([`STATE_FILE`]), and where.
pub fn saved(data_dir: &Path) -> Option<Saved> {
    let text = std::fs::read_to_string(data_dir.join(STATE_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(data_dir: &Path, state: Option<&Saved>) {
    let path = data_dir.join(STATE_FILE);
    // Best effort: a companion that can't remember it was on simply stays off after the next restart.
    let _ = match state {
        Some(s) => serde_json::to_vec(s)
            .map_err(std::io::Error::other)
            .and_then(|bytes| std::fs::write(&path, bytes)),
        None => std::fs::remove_file(&path),
    };
}

// ---------- the core methods ----------

impl Core {
    /// `phone.start`: on `address` when given (one of [`lan_addresses`]), else on the best one; the running
    /// companion when it already listens there.
    pub(crate) async fn companion_start(&self, address: Option<String>) -> Result<Companion> {
        let address = match address {
            Some(a) => Some(a.trim().parse::<Ipv4Addr>().map_err(|_| {
                CoreError::new(
                    ErrorCode::InvalidArgs,
                    format!("{a} is not a network address"),
                )
            })?),
            None => None,
        };
        let store = self.store().await?.clone();
        self.companion_start_on(store, address, true).await
    }

    /// Turns the companion back on at launch ([`saved`]): on the address it had when it's still there, else on
    /// the best one. Core calls it while it opens `store`.
    pub(crate) async fn companion_resume(&self, store: Store, saved: Saved) -> Result<Companion> {
        let address = saved.address.and_then(|a| a.parse::<Ipv4Addr>().ok());
        self.companion_start_on(store, address, false).await
    }

    async fn companion_start_on(
        &self,
        store: Store,
        address: Option<Ipv4Addr>,
        strict: bool,
    ) -> Result<Companion> {
        let addresses = lan_addresses(&interfaces());
        let Some(&best) = addresses.first() else {
            return Err(CoreError::new(
                ErrorCode::Invalid,
                "This computer has no local network address: connect it to your Wi-Fi.",
            ));
        };
        let ip = match address {
            Some(a) if addresses.contains(&a) => a,
            Some(a) if strict => {
                return Err(CoreError::new(
                    ErrorCode::Invalid,
                    format!("{a} is not one of this computer's network addresses."),
                ));
            }
            _ => best,
        };
        let mut slot = self.phone.lock().await;
        if let Some(running) = slot.as_ref()
            // Already on (turned on by the person while HelloFork started, for a resume): left as it is.
            && (!strict
                || address.is_none()
                || running.companion.address.as_deref() == Some(&ip.to_string()))
        {
            return Ok(running.companion.clone());
        }
        let token = pairing_token(&self.config().data_dir)?;
        // Bound before the old server stops, so a failed move leaves the link where it was.
        let listener = bind(IpAddr::V4(ip)).await?;
        // Another address: the server moves there.
        if let Some(running) = slot.take() {
            running.shut_down().await;
        }
        let addr = listener
            .local_addr()
            .map_err(|e| CoreError::internal(format!("phone server: {e}")))?;
        let url = companion_url(addr, &token);
        let companion = Companion {
            running: true,
            qr_svg: Some(qr_svg(&url)?),
            url: Some(url),
            token: Some(token.clone()),
            address: Some(ip.to_string()),
            addresses: addresses.iter().map(ToString::to_string).collect(),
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
        save(
            &self.config().data_dir,
            Some(&Saved {
                address: Some(ip.to_string()),
            }),
        );
        Ok(companion)
    }

    pub(crate) async fn companion_stop(&self) -> Result<Companion> {
        // Taken out first, so the lock isn't held while the server winds down (`phone.status` stays answerable).
        let running = self.phone.lock().await.take();
        if let Some(running) = running {
            running.shut_down().await;
        }
        // Turned off by the person: it stays off after a restart.
        save(&self.config().data_dir, None);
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

impl Running {
    /// Stops the server: open phone connections get a moment to finish, then it is dropped regardless.
    async fn shut_down(self) {
        let Running {
            shutdown, mut task, ..
        } = self;
        let _ = shutdown.send(());
        if tokio::time::timeout(Duration::from_secs(2), &mut task)
            .await
            .is_err()
        {
            task.abort();
        }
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
    let store = SecretFile::at(data_dir.join("secrets").join("phone-token"));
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

/// The companion's HTTP app: `POST /api/<method>`, `/files/photos/*` (video frames saved before ticket #104), the web manifest and the screens, all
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
