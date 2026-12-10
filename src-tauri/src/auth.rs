use crate::state::{AppState, FetchOut};
use crate::youtube::{self, UA};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

static SIGNIN_URL: Mutex<String> = Mutex::new(String::new());
static SIGNIN_COOKIES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static ACCOUNT: Mutex<Value> = Mutex::new(Value::Null);

struct CookieCache {
    stamp: u128,
    pairs: Vec<(String, String)>,
}
static COOKIE_CACHE: Mutex<Option<CookieCache>> = Mutex::new(None);
static COOKIE_INFLIGHT: AtomicBool = AtomicBool::new(false);
static GOOGLE_SESSION: AtomicBool = AtomicBool::new(false);
static YOUTUBE_NAV: AtomicBool = AtomicBool::new(false);

const SERVICE: &str = "kovatube";
const ORIGIN: &str = "https://www.youtube.com";

pub fn sapisid_hash(sapisid: &str, origin: &str) -> String {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let raw = format!("{ts} {sapisid} {origin}");
    let mut hasher = Sha1::new();
    hasher.update(raw.as_bytes());
    let hash = hex::encode(hasher.finalize());
    // YouTube checks all three names. One hash is not enough for the
    // subscriptions page on the current site.
    format!("SAPISIDHASH {ts}_{hash} SAPISID1PHASH {ts}_{hash} SAPISID3PHASH {ts}_{hash}")
}

const WEB_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";

pub fn ensure_window(app: &AppHandle, label: &str) {
    if app.get_webview_window(label).is_some() {
        return;
    }
    let (title, url) = if label == "music" {
        ("YouTube Music", "https://music.youtube.com/")
    } else {
        ("YouTube", "https://www.youtube.com/")
    };
    let Ok(parsed) = url.parse() else { return };
    let _ = WebviewWindowBuilder::new(app, label, WebviewUrl::External(parsed))
        .title(title)
        .user_agent(WEB_UA)
        .inner_size(900.0, 700.0)
        .visible(false)
        .build();
}

pub fn note_signin_page(label: &str, url: &str) {
    if label != "signin" {
        return;
    }
    if let Ok(mut slot) = SIGNIN_URL.lock() {
        *slot = url.to_string();
    }
}

fn is_youtube_landing(url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return false };
    matches!(parsed.host_str(), Some("www.youtube.com" | "youtube.com" | "m.youtube.com" | "music.youtube.com"))
}

fn open_signin(app: &AppHandle) -> Result<(), String> {
    if let Ok(mut slot) = SIGNIN_URL.lock() {
        slot.clear();
    }
    if let Ok(mut slot) = SIGNIN_COOKIES.lock() {
        slot.clear();
    }
    COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
    GOOGLE_SESSION.store(false, Ordering::Relaxed);
    YOUTUBE_NAV.store(false, Ordering::Relaxed);
    if let Some(existing) = app.get_webview_window("signin") {
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = existing.set_always_on_top(true);
        return Ok(());
    }
    let url = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/";
    let window = WebviewWindowBuilder::new(app, "signin", WebviewUrl::External(url.parse().map_err(|e: url::ParseError| e.to_string())?))
        .title("Sign in to YouTube")
        .user_agent(WEB_UA)
        .inner_size(480.0, 720.0)
        .center()
        .focused(true)
        .always_on_top(true)
        .build()
        .map_err(|e| e.to_string())?;
    let _ = window.set_focus();
    Ok(())
}

fn signin_cookies() -> Vec<(String, String)> {
    SIGNIN_COOKIES.lock().map(|slot| slot.clone()).unwrap_or_default()
}

fn store_cookie_slot(pairs: Vec<(String, String)>) {
    if let Ok(mut current) = SIGNIN_COOKIES.lock() {
        *current = pairs;
    }
}

fn kick_signin_watch(app: &AppHandle) {
    if COOKIE_INFLIGHT.swap(true, Ordering::Relaxed) {
        return;
    }
    let app2 = app.clone();
    if app.run_on_main_thread(move || watch_signin_window(&app2)).is_err() {
        COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
    }
}

fn watch_signin_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("signin") else {
        COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
        return;
    };
    if let Ok(url) = window.url() {
        note_signin_page("signin", url.as_str());
        if GOOGLE_SESSION.load(Ordering::Relaxed)
            && !is_youtube_landing(url.as_str())
            && !YOUTUBE_NAV.swap(true, Ordering::Relaxed)
        {
            if let Ok(target) = "https://www.youtube.com/".parse() {
                let _ = window.navigate(target);
            }
        }
    }
    if request_signin_cookies(&window).is_err() {
        COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
    }
}

#[cfg(target_os = "linux")]
fn request_signin_cookies(window: &tauri::WebviewWindow) -> Result<(), ()> {
        window.with_webview(|platform| {
        use webkit2gtk::{CookieManagerExt, WebViewExt, WebsiteDataManagerExt};
        let webview = platform.inner();
        let Some(manager) = webview.website_data_manager().and_then(|data| data.cookie_manager()) else {
            COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
            return;
        };
        let pending = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(2));
        for (uri, google) in [("https://www.youtube.com/", false), ("https://accounts.google.com/", true)] {
            let pending = pending.clone();
            manager.cookies(uri, None::<&webkit2gtk::gio::Cancellable>, move |result| {
                let pairs = result.ok().into_iter().flatten().filter_map(|mut cookie| {
                    Some((cookie.name()?.to_string(), cookie.value()?.to_string()))
                }).collect::<Vec<_>>();
                if google {
                    GOOGLE_SESSION.store(pairs_have_session(&pairs), Ordering::Relaxed);
                } else {
                    store_cookie_slot(pairs);
                }
                if pending.fetch_sub(1, Ordering::Relaxed) == 1 {
                    COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
                }
            });
        }
    }).map_err(|_| ())
}

#[cfg(not(target_os = "linux"))]
fn request_signin_cookies(window: &tauri::WebviewWindow) -> Result<(), ()> {
    store_cookie_slot(cookie_map(window));
    COOKIE_INFLIGHT.store(false, Ordering::Relaxed);
    Ok(())
}

fn with_ok(mut status: Value) -> Value {
    let signed = status.get("signedIn").and_then(|v| v.as_bool()).unwrap_or(false);
    if let Some(obj) = status.as_object_mut() {
        obj.insert("ok".into(), json!(signed));
    }
    status
}

fn webkit_cookie_file() -> Option<std::path::PathBuf> {
    dirs::data_dir().map(|dir| dir.join("com.kovatube.app").join("cookies"))
}

/// WebKit writes the sign-in jar to disk. The cookie-manager callback often never
/// delivers those cookies, so the file is the source that actually has the session.
fn read_webkit_cookie_pairs() -> Vec<(String, String)> {
    let Some(path) = webkit_cookie_file() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut youtube = Vec::new();
    let mut google = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            continue;
        }
        // HttpOnly cookies are the ones YouTube actually checks. They are stored
        // as "#HttpOnly_.youtube.com" and must not be skipped with the comments.
        let raw = line.strip_prefix("#HttpOnly_").unwrap_or(line);
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = raw.split('\t').collect();
        if parts.len() < 7 {
            continue;
        }
        let expiry = parts[4].parse::<u64>().unwrap_or(0);
        if expiry != 0 && expiry < now {
            continue;
        }
        let pair = (parts[5].to_string(), parts[6].to_string());
        if parts[0].contains("youtube.com") {
            youtube.push(pair);
        } else if parts[0].contains("google.com") {
            google.push(pair);
        }
    }
    // youtube.com values win. A google.com SID with the same name is not sent to YouTube.
    merge_unique(youtube, google)
}

fn merge_unique(mut primary: Vec<(String, String)>, extra: Vec<(String, String)>) -> Vec<(String, String)> {
    for (name, value) in extra {
        if !primary.iter().any(|(existing, _)| existing == &name) {
            primary.push((name, value));
        }
    }
    primary
}

fn captured_pairs() -> Vec<(String, String)> {
    let disk = read_webkit_cookie_pairs();
    let live = signin_cookies();
    if pairs_have_session(&disk) {
        merge_unique(disk, live)
    } else if pairs_have_session(&live) {
        merge_unique(live, disk)
    } else {
        merge_unique(disk, live)
    }
}

async fn finish_sign_in(app: &AppHandle, pairs: &[(String, String)]) -> Result<Value, String> {
    persist_pairs(pairs);
    let _ = app.get_webview_window("signin").and_then(|w| w.close().ok());
    let mut status = refresh_account(app).await;
    if !status.get("signedIn").and_then(|v| v.as_bool()).unwrap_or(false) {
        status = json!({ "signedIn": true, "account": { "name": "", "handle": "" } });
    }
    let status = with_ok(status);
    let _ = app.emit("auth-updated", status.clone());
    Ok(status)
}

pub async fn sign_in(app: &AppHandle) -> Result<Value, String> {
    open_signin(app)?;
    for tick in 0..240 {
        kick_signin_watch(app);
        tokio::time::sleep(Duration::from_millis(400)).await;
        let pairs = captured_pairs();
        if pairs_have_session(&pairs) {
            return finish_sign_in(app, &pairs).await;
        }
        if tick >= 3 && app.get_webview_window("signin").is_none() {
            return Ok(json!({ "ok": false, "signedIn": false, "account": null }));
        }
    }
    let pairs = captured_pairs();
    if pairs_have_session(&pairs) {
        return finish_sign_in(app, &pairs).await;
    }
    let _ = app.get_webview_window("signin").and_then(|w| w.set_always_on_top(false).ok());
    Err("Sign-in timed out".into())
}

fn pairs_have_session(pairs: &[(String, String)]) -> bool {
    pairs.iter().any(|(name, _)| {
        matches!(name.as_str(), "SAPISID" | "__Secure-3PAPISID" | "LOGIN_INFO" | "SID" | "__Secure-1PSID" | "__Secure-3PSID")
    })
}

fn has_session(window: &tauri::WebviewWindow) -> bool {
    pairs_have_session(&cookie_map(window))
}

fn cookie_map(window: &tauri::WebviewWindow) -> Vec<(String, String)> {
    let Ok(url) = "https://www.youtube.com/".parse() else { return Vec::new() };
    let Ok(cookies) = window.cookies_for_url(url) else { return Vec::new() };
    cookies.into_iter().map(|c| (c.name().to_string(), c.value().to_string())).collect()
}

fn write_cookie_jar(payload: &str) {
    let Some(dir) = dirs::config_dir() else { return };
    let path = dir.join("Kovatube").join("cookies.jar");
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&dir));
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&path) {
        use std::io::Write;
        let _ = file.write_all(payload.as_bytes());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
    }
}

fn persist_pairs(pairs: &[(String, String)]) {
    if pairs.is_empty() {
        return;
    }
    let payload = serde_json::to_string(pairs).unwrap_or_default();
    if let Ok(entry) = keyring::Entry::new(SERVICE, "youtube-cookies") {
        let _ = entry.set_password(&payload);
    }
    write_cookie_jar(&payload);
}

fn jar_cookies() -> Vec<(String, String)> {
    let Some(dir) = dirs::config_dir() else { return Vec::new() };
    let Ok(raw) = std::fs::read_to_string(dir.join("Kovatube").join("cookies.jar")) else { return Vec::new() };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn file_stamp(path: &std::path::Path) -> u128 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|age| age.as_millis())
        .unwrap_or(0)
}

fn cache_cookies(stamp: u128, pairs: &[(String, String)]) {
    if let Ok(mut cache) = COOKIE_CACHE.lock() {
        *cache = Some(CookieCache { stamp, pairs: pairs.to_vec() });
    }
}

fn stored_cookies() -> Vec<(String, String)> {
    if let Some(path) = webkit_cookie_file() {
        let stamp = file_stamp(&path);
        if let Ok(cache) = COOKIE_CACHE.lock() {
            if let Some(hit) = cache.as_ref() {
                if hit.stamp == stamp && pairs_have_session(&hit.pairs) {
                    return hit.pairs.clone();
                }
            }
        }
        let webkit = read_webkit_cookie_pairs();
        if pairs_have_session(&webkit) {
            let payload = serde_json::to_string(&webkit).unwrap_or_default();
            let saved = dirs::config_dir()
                .and_then(|dir| std::fs::read_to_string(dir.join("Kovatube").join("cookies.jar")).ok())
                .unwrap_or_default();
            if saved != payload {
                persist_pairs(&webkit);
            }
            cache_cookies(stamp, &webkit);
            return webkit;
        }
    }
    let from_ring = keyring::Entry::new(SERVICE, "youtube-cookies")
        .ok()
        .and_then(|entry| entry.get_password().ok())
        .and_then(|raw| serde_json::from_str::<Vec<(String, String)>>(&raw).ok())
        .unwrap_or_default();
    if pairs_have_session(&from_ring) {
        return from_ring;
    }
    let from_file = jar_cookies();
    if pairs_have_session(&from_file) || !from_file.is_empty() {
        return from_file;
    }
    from_ring
}

pub fn clear_session(app: &AppHandle) {
    if let Ok(entry) = keyring::Entry::new(SERVICE, "youtube-cookies") {
        let _ = entry.delete_credential();
    }
    if let Some(dir) = dirs::config_dir() {
        let _ = std::fs::remove_file(dir.join("Kovatube").join("cookies.jar"));
    }
    if let Some(path) = webkit_cookie_file() {
        let _ = std::fs::write(&path, "");
    }
    if let Ok(mut account) = ACCOUNT.lock() {
        *account = Value::Null;
    }
    if let Ok(mut cache) = COOKIE_CACHE.lock() {
        *cache = None;
    }
    for label in ["session", "music", "signin"] {
        if let Some(window) = app.get_webview_window(label) {
            if let Ok(url) = "https://www.youtube.com/".parse() {
                if let Ok(cookies) = window.cookies_for_url(url) {
                    for cookie in cookies {
                        let _ = window.delete_cookie(cookie);
                    }
                }
            }
        }
    }
}

pub fn status_value(_app: &AppHandle) -> Value {
    let signed = pairs_have_session(&stored_cookies());
    let account = if signed {
        ACCOUNT.lock().ok().and_then(|slot| {
            if slot.is_null() { None } else { Some(slot.clone()) }
        }).unwrap_or_else(|| json!({ "name": "", "handle": "" }))
    } else {
        Value::Null
    };
    json!({ "signedIn": signed, "account": account })
}

fn account_from_menu(data: &Value) -> Value {
    let mut name = String::new();
    let mut handle = String::new();
    let mut avatar = String::new();
    youtube::walk(data, &mut |node| {
        let Some(header) = node.get("activeAccountHeaderRenderer") else { return };
        if name.is_empty() {
            name = youtube::text_of(header.get("accountName"));
        }
        if handle.is_empty() {
            handle = youtube::text_of(header.get("channelHandle"));
        }
        if avatar.is_empty() {
            avatar = header
                .pointer("/accountPhoto/thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|items| items.last())
                .and_then(|item| item.get("url"))
                .and_then(|url| url.as_str())
                .unwrap_or("")
                .to_string();
        }
    });
    json!({ "name": name, "handle": handle, "avatar": avatar })
}

pub async fn refresh_account(app: &AppHandle) -> Value {
    let signed = status_value(app).get("signedIn").and_then(|v| v.as_bool()).unwrap_or(false);
    if !signed {
        return status_value(app);
    }
    let known = ACCOUNT.lock().ok().and_then(|slot| {
        slot.get("name").and_then(|v| v.as_str()).map(|s| !s.is_empty()).or_else(|| {
            slot.get("handle").and_then(|v| v.as_str()).map(|s| !s.is_empty())
        })
    }).unwrap_or(false);
    if !known {
        let state = crate::state::AppState::global();
        let body = json!({ "context": { "client": youtube::web_client() } });
        if let Ok(data) = authed_post(app, &state, "session", "account/account_menu", &body, ORIGIN).await {
            let account = account_from_menu(&data);
            let has_name = account.get("name").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
                || account.get("handle").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
            if has_name {
                if let Ok(mut slot) = ACCOUNT.lock() {
                    *slot = account;
                }
            }
        }
    }
    status_value(app)
}

fn header_value(cookies: &[(String, String)], origin: &str) -> String {
    cookies
        .iter()
        .find(|(n, _)| n == "__Secure-3PAPISID" || n == "SAPISID" || n == "__Secure-1PAPISID")
        .map(|(_, v)| sapisid_hash(v, origin))
        .unwrap_or_default()
}

fn cookie_header(cookies: &[(String, String)]) -> String {
    cookies.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")
}

fn release_hidden(app: &AppHandle, label: &str) {
    if label == "session" || label == "music" {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.close();
        }
    }
}

fn response_has_payload(value: &Value) -> bool {
    value.get("contents").is_some()
        || value.get("actions").is_some()
        || value.get("continuationContents").is_some()
        || value.get("onResponseReceivedActions").is_some()
        || value.get("header").is_some()
}

pub async fn authed_post(app: &AppHandle, state: &AppState, window_label: &str, endpoint: &str, body: &Value, origin: &str) -> Result<Value, String> {
    let url = format!("{origin}/youtubei/v1/{endpoint}?key={}&prettyPrint=false", youtube::KEY);
    let cookies = stored_cookies();
    let auth = header_value(&cookies, origin);
    let mut req = state
        .http
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", UA)
        .header("Origin", origin)
        .header("Referer", format!("{origin}/"))
        .header("Cookie", cookie_header(&cookies))
        .json(body);
    if !auth.is_empty() {
        req = req.header("Authorization", auth.clone());
    }
    let http_result = match req.send().await {
        Ok(resp) if resp.status().is_success() => resp.json::<Value>().await.map_err(|e| e.to_string()),
        Ok(resp) => Err(format!("HTTP {}", resp.status())),
        Err(e) => Err(e.to_string()),
    };
    if let Ok(value) = &http_result {
        if response_has_payload(value) {
            release_hidden(app, window_label);
            return Ok(value.clone());
        }
    }
    ensure_window(app, window_label);
    if let Some(window) = app.get_webview_window(window_label) {
        if let Ok(value) = eval_fetch(app, state, &window, &url, &auth, body).await {
            release_hidden(app, window_label);
            if response_has_payload(&value) {
                return Ok(value);
            }
        }
    }
    release_hidden(app, window_label);
    http_result
}

async fn eval_fetch(app: &AppHandle, state: &AppState, window: &tauri::WebviewWindow, url: &str, auth: &str, body: &Value) -> Result<Value, String> {
    let id = state.next_id("fetch_");
    let (tx, rx) = tokio::sync::oneshot::channel();
    state.fetches.lock().map_err(|e| e.to_string())?.insert(id.clone(), tx);
    let js = format!(
        r#"(async () => {{
            const id = {id};
            try {{
                const headers = {{ 'Content-Type': 'application/json', 'Origin': {origin}, 'X-Origin': {origin} }};
                const auth = {auth};
                if (auth) headers.Authorization = auth;
                const response = await fetch({url}, {{ method: 'POST', credentials: 'include', headers, body: {body} }});
                const text = await response.text();
                await window.__TAURI_INTERNALS__.invoke('auth_fetch_result', {{ id, status: response.status, body: text, error: '' }});
            }} catch (error) {{
                await window.__TAURI_INTERNALS__.invoke('auth_fetch_result', {{ id, status: 0, body: '', error: String(error) }});
            }}
        }})()"#,
        id = serde_json::to_string(&id).unwrap_or_default(),
        origin = serde_json::to_string(if url.contains("music.youtube") { "https://music.youtube.com" } else { ORIGIN }).unwrap_or_default(),
        auth = serde_json::to_string(auth).unwrap_or_default(),
        url = serde_json::to_string(url).unwrap_or_default(),
        body = serde_json::to_string(&body.to_string()).unwrap_or_default(),
    );
    window.eval(&js).map_err(|e| e.to_string())?;
    let result = tokio::time::timeout(Duration::from_secs(12), rx).await.map_err(|_| "signed-in request timed out".to_string())?.map_err(|_| "signed-in request cancelled".to_string())?;
    let _ = app;
    if !result.error.is_empty() {
        return Err(result.error);
    }
    if result.status == 0 || result.status >= 400 {
        return Err(format!("HTTP {}", result.status));
    }
    serde_json::from_str(&result.body).map_err(|e| e.to_string())
}

pub fn deliver_fetch(state: &AppState, id: String, status: u16, body: String, error: String) {
    if let Ok(mut map) = state.fetches.lock() {
        if let Some(tx) = map.remove(&id) {
            let _ = tx.send(FetchOut { status, body, error });
        }
    }
}

pub fn open_signin_window(app: &AppHandle) {
    if app.get_webview_window("signin").is_some() {
        return;
    }
    let url = "https://accounts.google.com/ServiceLogin?service=youtube&continue=https://www.youtube.com/";
    let Ok(parsed) = url.parse() else { return };
    let _ = WebviewWindowBuilder::new(app, "signin", WebviewUrl::External(parsed))
        .title("Sign in to YouTube")
        .user_agent(WEB_UA)
        .inner_size(480.0, 720.0)
        .build();
}

pub async fn probe_page(app: &AppHandle) -> Value {
    let Some(window) = app.get_webview_window("session") else {
        return json!({ "opened": false });
    };
    let title = window.title().unwrap_or_default();
    let cookies = cookie_map(&window).len();
    json!({ "opened": true, "title": title, "cookieCount": cookies, "signedIn": has_session(&window) })
}
