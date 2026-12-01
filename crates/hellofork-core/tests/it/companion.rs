//! Phone companion (ticket #13): the router refuses every request without the pairing token; with it, its routes
//! are the ones `src/adapters/transport/http.ts` calls (`POST /api/<method>` with a Bearer token and JSON
//! arguments, `/files/<path>?token=`); desktop-only methods answer 403; the screens come with an SPA fallback;
//! the QR code decodes back to the local URL with the token; `phone.start` / `phone.stop` run a real server.
//! Ticket #54: the address comes from the private LAN interfaces before a VPN's (the interface list is injected),
//! the person can pick another, and a companion on at close comes back at the next start with the same token.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use hellofork_core::companion::{self, Web};
use hellofork_core::types::Companion;
use hellofork_core::{Core, CoreConfig, api};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

struct Setup {
    dir: tempfile::TempDir,
    core: Arc<Core>,
    app: Router,
}

async fn setup() -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let dist = dir.path().join("dist");
    std::fs::create_dir_all(data.join("photos")).unwrap();
    std::fs::create_dir_all(dist.join("assets")).unwrap();
    std::fs::write(
        dist.join("index.html"),
        "<!doctype html><title>HelloFork</title>",
    )
    .unwrap();
    std::fs::write(dist.join("assets/app.js"), "console.log('hi')").unwrap();
    std::fs::create_dir_all(dist.join("icons")).unwrap();
    std::fs::write(dist.join("icons/icon-192.png"), b"png").unwrap();
    std::fs::write(data.join("photos/r_1.jpg"), b"jpeg bytes").unwrap();
    let core = Arc::new(Core::new(CoreConfig::new(&data)));
    core.store().await.unwrap();
    let app = companion::router(core.clone(), TOKEN.into(), Web::Dir(dist));
    Setup { dir, core, app }
}

struct Answer {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|e| {
            panic!("{e}: {}", String::from_utf8_lossy(&self.body));
        })
    }
}

async fn send(app: &Router, req: Request<Body>) -> Answer {
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
    Answer {
        status,
        headers,
        body,
    }
}

/// What the HTTP transport sends: `POST /api/<method>`, JSON body, `Authorization: Bearer <token>`.
fn api_call(method: &str, args: Value, token: Option<&str>) -> Request<Body> {
    let mut req = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/{method}"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    req.body(Body::from(args.to_string())).unwrap()
}

fn get(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

#[tokio::test]
async fn every_request_without_the_token_is_refused() {
    let s = setup().await;
    let wrong = "ffffffffffffffffffffffffffffffff";
    for req in [
        api_call("menu.getMenu", json!({"week": "2026-W49"}), None),
        api_call("menu.getMenu", json!({"week": "2026-W49"}), Some(wrong)),
        api_call(
            "menu.getMenu",
            json!({"week": "2026-W49"}),
            Some(&TOKEN[..31]),
        ),
        get("/"),
        get(&format!("/?token={wrong}")),
        get("/assets/app.js"),
        get("/files/photos/r_1.jpg"),
        get("/manifest.webmanifest"),
        Request::builder()
            .uri("/assets/app.js")
            .header(header::COOKIE, format!("hellofork_token={wrong}"))
            .body(Body::empty())
            .unwrap(),
        // The API takes the Bearer header only: not the cookie (another page on the address could send it) nor
        // the URL.
        Request::builder()
            .method(Method::POST)
            .uri("/api/settings.get")
            .header(header::CONTENT_TYPE, "text/plain")
            .header(header::COOKIE, format!("hellofork_token={TOKEN}"))
            .body(Body::from("{}"))
            .unwrap(),
        Request::builder()
            .method(Method::POST)
            .uri(format!("/api/settings.get?token={TOKEN}"))
            .body(Body::from("{}"))
            .unwrap(),
    ] {
        let uri = req.uri().clone();
        let a = send(&s.app, req).await;
        assert_eq!(a.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(a.json()["code"], "unauthorized", "{uri}");
    }
}

#[tokio::test]
async fn with_the_token_the_api_answers_like_the_core() {
    let s = setup().await;
    let args = json!({"week": "2026-W49"});
    let a = send(&s.app, api_call("menu.getMenu", args.clone(), Some(TOKEN))).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.json(), s.core.call("menu.getMenu", args).await.unwrap());

    // No arguments: an empty body, like `transport.call("settings.get")` sends `{}`.
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/settings.get")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    let a = send(&s.app, req).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(
        a.json(),
        s.core.call("settings.get", Value::Null).await.unwrap()
    );

    // Core errors cross as `{ code, message }` with a status.
    let bad = json!({"week": "nope"});
    let a = send(&s.app, api_call("menu.getMenu", bad.clone(), Some(TOKEN))).await;
    assert_eq!(a.status, StatusCode::BAD_REQUEST);
    let want = s.core.call("menu.getMenu", bad).await.unwrap_err();
    assert_eq!(a.json(), serde_json::to_value(want).unwrap());
}

#[tokio::test]
async fn the_routes_match_the_method_table() {
    let s = setup().await;
    for method in api::METHOD_NAMES {
        // An unknown argument stops every method at `Core::call`'s argument check, so nothing runs an Agent.
        let a = send(
            &s.app,
            api_call(method, json!({"notAnArg": 1}), Some(TOKEN)),
        )
        .await;
        if api::allowed_on_phone(method) {
            assert_eq!(a.status, StatusCode::BAD_REQUEST, "{method}");
            assert_eq!(a.json()["code"], "invalid_args", "{method}");
        } else {
            assert_eq!(a.status, StatusCode::FORBIDDEN, "{method} is desktop-only");
            assert_eq!(a.json()["code"], "unauthorized", "{method}");
        }
    }
    for method in [
        "order.start",
        "settings.update",
        "phone.start",
        "recipe.keepAwake",
    ] {
        assert!(!api::allowed_on_phone(method), "{method}");
    }
    for method in [
        "menu.getMenu",
        "recipe.get",
        "recipe.markCooked",
        "order.getBox",
        "order.setChecked",
    ] {
        assert!(api::allowed_on_phone(method), "{method}");
    }
    let a = send(&s.app, api_call("nope.nothing", json!({}), Some(TOKEN))).await;
    assert_eq!(a.status, StatusCode::NOT_FOUND);
    assert_eq!(a.json()["code"], "unknown_method");
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/settings.get")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::from("not json"))
        .unwrap();
    assert_eq!(send(&s.app, req).await.json()["code"], "invalid_args");
}

#[tokio::test]
async fn the_qr_url_opens_the_screens_and_sets_the_cookie() {
    let s = setup().await;
    let a = send(&s.app, get(&format!("/?token={TOKEN}"))).await;
    assert_eq!(a.status, StatusCode::OK);
    assert!(String::from_utf8_lossy(&a.body).contains("<title>HelloFork</title>"));
    let cookie = a.headers[header::SET_COOKIE].to_str().unwrap();
    assert!(
        cookie.starts_with(&format!("hellofork_token={TOKEN};")),
        "{cookie}"
    );
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));

    // The page's own files load with the cookie.
    let with_cookie = |uri: &str| {
        Request::builder()
            .uri(uri)
            .header(header::COOKIE, format!("other=1; hellofork_token={TOKEN}"))
            .body(Body::empty())
            .unwrap()
    };
    let a = send(&s.app, with_cookie("/assets/app.js")).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.body, b"console.log('hi')");
    // SPA fallback: any other path is index.html.
    let a = send(&s.app, with_cookie("/menu")).await;
    assert_eq!(a.status, StatusCode::OK);
    assert!(String::from_utf8_lossy(&a.body).contains("HelloFork"));

    // The add-to-home-screen manifest starts at the paired URL.
    let a = send(&s.app, with_cookie("/manifest.webmanifest")).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.headers[header::CONTENT_TYPE], "application/manifest+json");
    let m = a.json();
    assert_eq!(m["start_url"], format!("/?token={TOKEN}#/menu"));
    assert_eq!(m["display"], "standalone");
}

#[tokio::test]
async fn data_folder_photos_are_served_and_nothing_else() {
    let s = setup().await;
    // What `fileUrl("photos/r_1.jpg")` gives.
    let a = send(&s.app, get(&format!("/files/photos/r_1.jpg?token={TOKEN}"))).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.body, b"jpeg bytes");
    for path in [
        "/files/hellofork.db",
        "/files/photos/../hellofork.db",
        "/files/secrets/phone-token",
    ] {
        let a = send(&s.app, get(&format!("{path}?token={TOKEN}"))).await;
        assert!(
            !String::from_utf8_lossy(&a.body).contains("SQLite"),
            "{path} leaked the database"
        );
        assert_ne!(a.body, b"jpeg bytes");
    }
    assert!(s.dir.path().join("data/hellofork.db").exists());
}

/// Reads the SVG the `qrcode` crate draws (one `M{x} {y}h{w}v{h}...` rectangle per dark module) back into pixels
/// and decodes it with `rqrr`.
fn decode_qr(svg: &str) -> String {
    let size = |attr: &str| -> usize {
        let start = svg.find(&format!("{attr}=\"")).unwrap() + attr.len() + 2;
        svg[start..].split('"').next().unwrap().parse().unwrap()
    };
    let (w, h) = (size("width"), size("height"));
    let mut dark = vec![false; w * h];
    let d_start = svg.find(" d=\"").expect("one path of dark modules") + 4;
    let d = svg[d_start..].split('"').next().unwrap();
    for rect in d.split('M').filter(|r| !r.is_empty()) {
        let nums: Vec<usize> = rect
            .split(|c: char| !c.is_ascii_digit())
            .filter(|n| !n.is_empty())
            .map(|n| n.parse().unwrap())
            .collect();
        let (x, y, rw, rh) = (nums[0], nums[1], nums[2], nums[3]);
        for yy in y..y + rh {
            for xx in x..x + rw {
                dark[yy * w + xx] = true;
            }
        }
    }
    let mut img =
        rqrr::PreparedImage::prepare_from_greyscale(
            w,
            h,
            |x, y| {
                if dark[y * w + x] { 0 } else { 255 }
            },
        );
    let grids = img.detect_grids();
    assert_eq!(grids.len(), 1, "one QR code");
    grids[0].decode().unwrap().1
}

#[test]
fn the_qr_code_encodes_the_url_with_the_token() {
    let url = companion::companion_url("192.168.1.20:47321".parse().unwrap(), TOKEN);
    assert_eq!(url, format!("http://192.168.1.20:47321/?token={TOKEN}"));
    let svg = companion::qr_svg(&url).unwrap();
    assert!(svg.contains("<svg"));
    assert_eq!(decode_qr(&svg), url);
}

#[test]
fn the_pairing_token_is_random_and_kept() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let t1 = companion::pairing_token(a.path()).unwrap();
    assert_eq!(t1.len(), 32);
    assert!(t1.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(companion::pairing_token(a.path()).unwrap(), t1);
    assert_ne!(companion::pairing_token(b.path()).unwrap(), t1);
}

#[tokio::test]
async fn phone_start_serves_on_the_network_until_phone_stop() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path()));
    let status: Companion =
        serde_json::from_value(core.call("phone.status", Value::Null).await.unwrap()).unwrap();
    assert_eq!(status, companion::stopped());

    let started = match core.call("phone.start", Value::Null).await {
        Ok(v) => serde_json::from_value::<Companion>(v).unwrap(),
        // A machine with no network interface (some sandboxes) can't run the companion at all.
        Err(e) if e.message.contains("no local network address") => {
            eprintln!("skipped: {}", e.message);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(started.running);
    let url = started.url.clone().unwrap();
    let token = started.token.clone().unwrap();
    assert!(
        url.starts_with("http://") && url.ends_with(&format!("/?token={token}")),
        "{url}"
    );
    // It listens on the address it names, the best of the ones it offers.
    let address = started.address.clone().unwrap();
    assert!(url.starts_with(&format!("http://{address}:")), "{url}");
    assert_eq!(started.addresses.first(), Some(&address));
    assert_eq!(decode_qr(started.qr_svg.as_deref().unwrap()), url);
    // Starting again (or asking) gives the same companion.
    assert_eq!(
        serde_json::from_value::<Companion>(core.call("phone.start", Value::Null).await.unwrap())
            .unwrap(),
        started
    );
    assert_eq!(
        serde_json::from_value::<Companion>(core.call("phone.status", Value::Null).await.unwrap())
            .unwrap(),
        started
    );

    let base = url.split("/?").next().unwrap().to_string();
    let http = reqwest::Client::new();
    let refused = http
        .post(format!("{base}/api/settings.get"))
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 401);
    let ok = http
        .post(format!("{base}/api/settings.get"))
        .bearer_auth(&token)
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
    let settings: Value = ok.json().await.unwrap();
    assert_eq!(
        settings,
        core.call("settings.get", Value::Null).await.unwrap()
    );
    // The phone sees the same companion through its own transport.
    let on_phone: Value = http
        .post(format!("{base}/api/phone.status"))
        .bearer_auth(&token)
        .body("")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(on_phone["url"], url);

    let stopped: Companion =
        serde_json::from_value(core.call("phone.stop", Value::Null).await.unwrap()).unwrap();
    assert_eq!(stopped, companion::stopped());
    assert!(
        http.post(format!("{base}/api/settings.get"))
            .bearer_auth(&token)
            .send()
            .await
            .is_err()
    );
    // Restarted, the token is the same (a saved home-screen link keeps working).
    let again: Companion =
        serde_json::from_value(core.call("phone.start", Value::Null).await.unwrap()).unwrap();
    assert_eq!(again.token, started.token);
    core.call("phone.stop", Value::Null).await.unwrap();
}

#[tokio::test]
async fn the_home_screen_icons_load_without_the_token() {
    let s = setup().await;
    let a = send(&s.app, get("/icons/icon-192.png")).await;
    assert_eq!(a.status, StatusCode::OK);
    assert_eq!(a.body, b"png");
}

fn ifs(list: &[(&str, &str)]) -> Vec<(String, IpAddr)> {
    list.iter()
        .map(|(name, ip)| (name.to_string(), ip.parse().unwrap()))
        .collect()
}

fn ips(list: &[&str]) -> Vec<Ipv4Addr> {
    list.iter().map(|ip| ip.parse().unwrap()).collect()
}

/// B6: a Mac on Wi-Fi with Tailscale and a VPN up, listed VPN-first as macOS often does: the Wi-Fi address wins.
#[test]
fn the_wifi_address_wins_over_a_vpn() {
    let mac = ifs(&[
        ("lo0", "127.0.0.1"),
        ("utun4", "100.101.102.103"),
        ("utun5", "10.8.0.2"),
        ("en0", "192.168.1.20"),
        ("en0", "fe80::1"),
        ("awdl0", "169.254.3.4"),
    ]);
    assert_eq!(companion::lan_addresses(&mac), ips(&["192.168.1.20"]));
    // Tailscale's own name, CGNAT range, on Linux.
    let linux = ifs(&[
        ("tailscale0", "100.64.0.9"),
        ("docker0", "172.17.0.1"),
        ("wlp2s0", "10.0.0.7"),
    ]);
    assert_eq!(companion::lan_addresses(&linux), ips(&["10.0.0.7"]));
    // Windows names.
    let windows = ifs(&[
        ("vEthernet (WSL)", "172.29.16.1"),
        ("Wi-Fi", "192.168.0.12"),
    ]);
    assert_eq!(companion::lan_addresses(&windows), ips(&["192.168.0.12"]));
}

/// Wi-Fi and Ethernet both up: both fit, home ranges first (192.168, 10, 172.16), so the person can pick.
#[test]
fn several_lan_addresses_are_offered_best_first() {
    let both = ifs(&[
        ("en1", "172.16.4.2"),
        ("en0", "10.0.0.7"),
        ("en7", "192.168.1.20"),
        ("utun2", "100.70.0.1"),
    ]);
    assert_eq!(
        companion::lan_addresses(&both),
        ips(&["192.168.1.20", "10.0.0.7", "172.16.4.2"])
    );
    // The same address on two interfaces is offered once.
    let twice = ifs(&[("en0", "192.168.1.20"), ("en1", "192.168.1.20")]);
    assert_eq!(companion::lan_addresses(&twice), ips(&["192.168.1.20"]));
}

/// No private LAN address: every usable one is offered, a public LAN before a VPN's private one before CGNAT;
/// loopback and link-local never.
#[test]
fn without_a_lan_the_rest_is_offered_in_order() {
    let only = ifs(&[
        ("utun3", "100.100.1.1"),
        ("wg0", "10.66.0.2"),
        ("eth0", "203.0.113.5"),
        ("lo", "127.0.0.1"),
        ("eth1", "169.254.9.9"),
    ]);
    assert_eq!(
        companion::lan_addresses(&only),
        ips(&["203.0.113.5", "10.66.0.2", "100.100.1.1"])
    );
    assert!(companion::lan_addresses(&ifs(&[("lo0", "127.0.0.1")])).is_empty());
}

/// HK-50: the companion on at close starts again at the next launch, with the same token and address; turned
/// off by the person, it stays off.
#[tokio::test]
async fn the_companion_comes_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let first = Core::new(CoreConfig::new(dir.path()));
    let started = match first.call("phone.start", Value::Null).await {
        Ok(v) => serde_json::from_value::<Companion>(v).unwrap(),
        Err(e) if e.message.contains("no local network address") => {
            eprintln!("skipped: {}", e.message);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    assert!(companion::saved(dir.path()).is_some());
    // HelloFork closes without stopping it (the first core is simply dropped).
    drop(first);

    let second = Core::new(CoreConfig::new(dir.path()));
    second.store().await.unwrap();
    let start = Instant::now();
    let back = loop {
        let now: Companion =
            serde_json::from_value(second.call("phone.status", Value::Null).await.unwrap())
                .unwrap();
        if now.running {
            break now;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "it stayed off");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(back.token, started.token);
    assert_eq!(back.address, started.address);

    second.call("phone.stop", Value::Null).await.unwrap();
    assert_eq!(companion::saved(dir.path()), None);
    let third = Core::new(CoreConfig::new(dir.path()));
    third.store().await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let off: Companion =
        serde_json::from_value(third.call("phone.status", Value::Null).await.unwrap()).unwrap();
    assert!(!off.running);
}

/// The person picks another of the offered addresses: the server moves there; an address the computer doesn't
/// have is refused.
#[tokio::test]
async fn phone_start_moves_to_the_address_picked() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(CoreConfig::new(dir.path()));
    let started = match core.call("phone.start", Value::Null).await {
        Ok(v) => serde_json::from_value::<Companion>(v).unwrap(),
        Err(e) if e.message.contains("no local network address") => {
            eprintln!("skipped: {}", e.message);
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let err = core
        .call("phone.start", json!({ "address": "192.0.2.77" }))
        .await
        .unwrap_err();
    assert_eq!(err.code, hellofork_core::ErrorCode::Invalid);
    // Still running where it was.
    let still: Companion =
        serde_json::from_value(core.call("phone.status", Value::Null).await.unwrap()).unwrap();
    assert_eq!(still, started);
    let last = started.addresses.last().unwrap().clone();
    let moved: Companion = serde_json::from_value(
        core.call("phone.start", json!({ "address": last }))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(moved.address.as_deref(), Some(last.as_str()));
    assert!(moved.url.unwrap().starts_with(&format!("http://{last}:")));
    assert_eq!(moved.token, started.token);
    assert_eq!(
        companion::saved(dir.path()).unwrap().address.as_deref(),
        Some(last.as_str())
    );
    core.call("phone.stop", Value::Null).await.unwrap();
}
