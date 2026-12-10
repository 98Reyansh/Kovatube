use serde_json::{json, Value};

pub const KEY: &str = "AIzaSyAO_FJ2SlqU8Q4STEHLGCilw_Y9_11qcW8";
pub const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn web_client() -> Value {
    json!({ "clientName": "WEB", "clientVersion": "2.20261116.00.00", "hl": "en", "gl": "US" })
}

pub fn music_client() -> Value {
    json!({ "clientName": "WEB_REMIX", "clientVersion": "1.20241120.01.00", "hl": "en", "gl": "US" })
}

pub fn walk(v: &Value, f: &mut dyn FnMut(&Value)) {
    f(v);
    match v {
        Value::Array(items) => {
            for item in items {
                walk(item, f);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                walk(item, f);
            }
        }
        _ => {}
    }
}

pub fn text_of(v: Option<&Value>) -> String {
    let Some(v) = v else { return String::new() };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    if let Some(runs) = v.get("runs").and_then(|x| x.as_array()) {
        return runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("");
    }
    if let Some(s) = v.pointer("/content").and_then(|x| x.as_str()) {
        return s.to_string();
    }
    String::new()
}

pub fn fmt_duration(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn extract_video_id(url: &str) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    if let Some(id) = url
        .split(['?', '&', '/'])
        .find(|part| part.len() == 11 && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    {
        if url.contains("watch") || url.contains("youtu.be") || url.contains("shorts") || url.contains("embed") || url.trim() == id {
            return Some(id.to_string());
        }
    }
    let bytes = url.as_bytes();
    let mut i = 0;
    while i + 11 <= bytes.len() {
        let slice = &url[i..i + 11];
        let ok = slice.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if ok {
            let before = url[..i].ends_with("v=") || url[..i].ends_with("be/") || url[..i].ends_with("shorts/") || url[..i].ends_with("embed/") || i == 0;
            if before && (i + 11 == url.len() || !url[i + 11..].chars().next().unwrap_or('a').is_ascii_alphanumeric()) {
                return Some(slice.to_string());
            }
        }
        i += 1;
    }
    None
}

fn pick_source(list: &[Value], target: i64) -> String {
    let mut best_url = String::new();
    let mut best_dist = i64::MAX;
    for source in list {
        let url = source.get("url").and_then(|u| u.as_str()).unwrap_or("");
        if url.is_empty() {
            continue;
        }
        let width = source.get("width").and_then(|w| w.as_i64()).unwrap_or(target);
        let dist = (width - target).abs();
        if best_url.is_empty() || dist < best_dist {
            best_dist = dist;
            best_url = url.to_string();
        }
    }
    best_url
}

fn thumb_near(v: &Value, target: i64) -> String {
    let list = v
        .pointer("/thumbnail/thumbnails")
        .or_else(|| v.pointer("/thumbnails"))
        .and_then(|t| t.as_array());
    if let Some(list) = list {
        let url = pick_source(list, target);
        if !url.is_empty() {
            return url;
        }
    }
    last_thumb(v)
}

fn last_thumb(v: &Value) -> String {
    v.pointer("/thumbnail/thumbnails")
        .or_else(|| v.pointer("/thumbnails"))
        .and_then(|t| t.as_array())
        .and_then(|a| a.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string()
}

fn larger_art(url: &str, width: i64) -> String {
    if width >= 240 {
        return url.to_string();
    }
    if let Some(idx) = url.rfind("=w") {
        return format!("{}=w544-h544-l90-rj", &url[..idx]);
    }
    url.to_string()
}

/// YouTube Music puts artwork under musicThumbnailRenderer, not thumbnail.thumbnails.
fn music_thumb(v: &Value) -> String {
    let mut best_w = -1i64;
    let mut best_url = String::new();
    walk(v, &mut |node| {
        let Some(list) = node.pointer("/musicThumbnailRenderer/thumbnail/thumbnails").and_then(|t| t.as_array()) else { return };
        for thumb in list {
            let url = thumb.get("url").and_then(|u| u.as_str()).unwrap_or("");
            if url.is_empty() {
                continue;
            }
            let width = thumb.get("width").and_then(|w| w.as_i64()).unwrap_or(0);
            if best_url.is_empty() || width > best_w {
                best_w = width;
                best_url = larger_art(url, width);
            }
        }
    });
    if best_url.is_empty() { last_thumb(v) } else { best_url }
}

fn is_short(vr: &Value) -> bool {
    vr.pointer("/thumbnailOverlays")
        .and_then(|v| v.as_array())
        .map(|items| {
            items.iter().any(|o| {
                o.pointer("/thumbnailOverlayTimeStatusRenderer/style")
                    .and_then(|s| s.as_str())
                    == Some("SHORTS")
            })
        })
        .unwrap_or(false)
}

pub fn video_card(vr: &Value) -> Option<Value> {
    let id = vr.get("videoId").and_then(|v| v.as_str()).unwrap_or("");
    if id.is_empty() {
        return None;
    }
    let owner = text_of(vr.get("ownerText"));
    let channel = if owner.is_empty() { text_of(vr.get("shortBylineText")) } else { owner };
    let views_text = text_of(vr.get("viewCountText"));
    let views = if views_text.is_empty() { text_of(vr.get("shortViewCountText")) } else { views_text };
    Some(json!({
        "id": id,
        "title": text_of(vr.get("title")),
        "channel": channel,
        "views": views,
        "duration": text_of(vr.get("lengthText")),
        "thumbnail": thumb_near(vr, 480),
        "publishedTime": text_of(vr.get("publishedTimeText")),
        "isShort": is_short(vr),
        "url": format!("https://www.youtube.com/watch?v={id}")
    }))
}

fn lockup_card(lv: &Value) -> Option<Value> {
    if lv.get("contentType").and_then(|v| v.as_str()) != Some("LOCKUP_CONTENT_TYPE_VIDEO") {
        return None;
    }
    let id = lv.get("contentId").and_then(|v| v.as_str()).unwrap_or("");
    if id.len() != 11 {
        return None;
    }
    let meta = lv.pointer("/metadata/lockupMetadataViewModel");
    let title = text_of(meta.and_then(|m| m.get("title")));
    let mut channel = String::new();
    let mut views = String::new();
    if let Some(rows) = meta.and_then(|m| m.pointer("/metadata/contentMetadataViewModel/metadataRows")).and_then(|v| v.as_array()) {
        for (i, row) in rows.iter().enumerate() {
            let text = row
                .get("metadataParts")
                .and_then(|v| v.as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| {
                            let text = text_of(part.get("text"));
                            if text.is_empty() { None } else { Some(text) }
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            if i == 0 {
                channel = text;
            } else if views.is_empty() {
                views = text;
            } else {
                views = format!("{views} · {text}");
            }
        }
    }
    let thumbnail = lv
        .pointer("/contentImage/thumbnailViewModel/image/sources")
        .and_then(|v| v.as_array())
        .map(|sources| pick_source(sources, 480))
        .unwrap_or_default();
    Some(json!({
        "id": id,
        "title": title,
        "channel": channel,
        "views": views,
        "duration": "",
        "thumbnail": thumbnail,
        "publishedTime": "",
        "isShort": false,
        "url": format!("https://www.youtube.com/watch?v={id}")
    }))
}

pub fn collect_videos(data: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    walk(data, &mut |v| {
        let card = v
            .get("videoRenderer")
            .or_else(|| v.get("gridVideoRenderer"))
            .or_else(|| v.get("reelItemRenderer"))
            .and_then(video_card)
            .or_else(|| v.get("lockupViewModel").and_then(lockup_card));
        if let Some(card) = card {
            let id = card.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if seen.insert(id) {
                out.push(card);
            }
        }
    });
    out
}

pub async fn post_json(client: &reqwest::Client, url: &str, body: &Value, extra: &[(&str, &str)]) -> Result<Value, String> {
    let mut req = client
        .post(url)
        .header("Content-Type", "application/json")
        .header("User-Agent", UA)
        .json(body);
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let resp = client.get(url).header("User-Agent", UA).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client.get(url).header("User-Agent", UA).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().await.map_err(|e| e.to_string())
}

pub async fn search(client: &reqwest::Client, query: &str, visitor: Option<&str>) -> Value {
    let q = query.trim();
    if q.is_empty() {
        return json!({ "videos": [], "shorts": [], "error": null });
    }
    let mut ctx = web_client();
    if let Some(v) = visitor {
        if !v.is_empty() {
            ctx["visitorData"] = json!(v);
        }
    }
    let url = format!("https://www.youtube.com/youtubei/v1/search?key={KEY}&prettyPrint=false");
    match post_json(client, &url, &json!({ "context": { "client": ctx }, "query": q }), &[]).await {
        Ok(data) => {
            let all = collect_videos(&data);
            let videos: Vec<_> = all.iter().filter(|v| v.get("isShort").and_then(|x| x.as_bool()) != Some(true)).cloned().collect();
            let shorts: Vec<_> = all.iter().filter(|v| v.get("isShort").and_then(|x| x.as_bool()) == Some(true)).cloned().collect();
            let visitor = data.pointer("/responseContext/visitorData").and_then(|v| v.as_str()).unwrap_or("");
            json!({ "videos": videos, "shorts": shorts, "visitorData": visitor, "error": null })
        }
        Err(e) => json!({ "videos": [], "shorts": [], "error": e }),
    }
}

pub async fn home_feed(client: &reqwest::Client) -> Value {
    let queries = ["trending music", "popular videos", "viral videos", "top gaming"];
    let mut videos = Vec::new();
    let mut shorts = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut error = None;
    for q in queries {
        let page = search(client, q, None).await;
        if error.is_none() {
            if let Some(e) = page.get("error").and_then(|v| v.as_str()) {
                if !e.is_empty() {
                    error = Some(e.to_string());
                }
            }
        }
        for key in ["videos", "shorts"] {
            if let Some(arr) = page.get(key).and_then(|v| v.as_array()) {
                for item in arr {
                    let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    if id.is_empty() || !seen.insert(id.to_string()) {
                        continue;
                    }
                    if key == "videos" { videos.push(item.clone()); } else { shorts.push(item.clone()); }
                }
            }
        }
        if videos.len() >= 12 && !shorts.is_empty() {
            break;
        }
    }
    json!({ "videos": videos, "shorts": shorts, "error": error })
}

fn find_string(v: &Value, key: &str) -> String {
    let mut found = String::new();
    walk(v, &mut |n| {
        if !found.is_empty() {
            return;
        }
        if let Some(s) = n.get(key).and_then(|x| x.as_str()) {
            if !s.is_empty() {
                found = s.to_string();
            }
        }
    });
    found
}

fn endpoint_id(r: &Value, path: &str) -> String {
    r.pointer(path).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn music_video_id(r: &Value) -> String {
    for path in ["/playlistItemData/videoId", "/navigationEndpoint/watchEndpoint/videoId"] {
        let id = endpoint_id(r, path);
        if id.len() == 11 {
            return id;
        }
    }
    let found = find_string(r, "videoId");
    if found.len() == 11 { found } else { String::new() }
}

fn music_kind(browse_id: &str, video_id: &str, page_type: &str) -> &'static str {
    if !video_id.is_empty() {
        return "song";
    }
    if page_type.contains("ARTIST") || page_type.contains("USER_CHANNEL") || browse_id.starts_with("UC") {
        return "artist";
    }
    if page_type.contains("ALBUM") || browse_id.starts_with("MPRE") {
        return "album";
    }
    "playlist"
}

fn music_list_item(r: &Value) -> Option<Value> {
    let video_id = music_video_id(r);
    let browse_id = endpoint_id(r, "/navigationEndpoint/browseEndpoint/browseId");
    let browse_id = if browse_id.is_empty() { find_string(r, "browseId") } else { browse_id };
    if video_id.is_empty() && browse_id.is_empty() {
        return None;
    }
    let title = r
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text")
        .map(|v| text_of(Some(v)))
        .unwrap_or_default();
    let subtitle = r
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text")
        .map(|v| text_of(Some(v)))
        .unwrap_or_default();
    let duration = r
        .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text")
        .map(|v| text_of(Some(v)))
        .unwrap_or_default();
    let page_type = endpoint_id(r, "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType");
    Some(json!({
        "videoId": video_id,
        "browseId": browse_id,
        "title": title,
        "subtitle": subtitle,
        "artist": subtitle,
        "duration": duration,
        "thumbnail": music_thumb(r),
        "kind": music_kind(&browse_id, &video_id, &page_type)
    }))
}

fn music_card(r: &Value) -> Option<Value> {
    let video_id = music_video_id(r);
    let browse_id = endpoint_id(r, "/navigationEndpoint/browseEndpoint/browseId");
    if video_id.is_empty() && browse_id.is_empty() {
        return None;
    }
    let page_type = endpoint_id(r, "/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType");
    Some(json!({
        "videoId": video_id,
        "browseId": browse_id,
        "title": text_of(r.get("title")),
        "subtitle": text_of(r.get("subtitle")),
        "thumbnail": music_thumb(r),
        "kind": music_kind(&browse_id, &video_id, &page_type)
    }))
}

fn direct_music_items(node: &Value) -> Vec<Value> {
    let mut items = Vec::new();
    let contents = node.get("contents").and_then(|v| v.as_array()).or_else(|| node.get("items").and_then(|v| v.as_array()));
    if let Some(arr) = contents {
        for entry in arr {
            if let Some(r) = entry.get("musicResponsiveListItemRenderer") {
                if let Some(item) = music_list_item(r) { items.push(item); }
            } else if let Some(r) = entry.get("musicTwoRowItemRenderer") {
                if let Some(item) = music_card(r) { items.push(item); }
            }
        }
    }
    items
}

pub fn music_shelves(data: &Value) -> Vec<Value> {
    let mut shelves = Vec::new();
    walk(data, &mut |v| {
        for key in ["musicCarouselShelfRenderer", "musicShelfRenderer", "gridRenderer"] {
            if let Some(node) = v.get(key) {
                let mut title = text_of(node.get("title"));
                if title.is_empty() {
                    title = text_of(node.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"));
                }
                let items = direct_music_items(node);
                if !items.is_empty() {
                    shelves.push(json!({ "title": title, "items": items }));
                }
            }
        }
    });
    shelves
}

pub fn music_tracks(data: &Value) -> Vec<Value> {
    let mut tracks = Vec::new();
    walk(data, &mut |v| {
        if let Some(r) = v.get("musicResponsiveListItemRenderer") {
            if let Some(item) = music_list_item(r) {
                if item.get("videoId").and_then(|x| x.as_str()).unwrap_or("").len() == 11 {
                    tracks.push(item);
                }
            }
        }
    });
    tracks
}

fn music_continuation(data: &Value) -> String {
    let mut token = String::new();
    walk(data, &mut |v| {
        if !token.is_empty() {
            return;
        }
        if let Some(t) = v.pointer("/continuationCommand/token").and_then(|x| x.as_str()) {
            token = t.to_string();
        }
    });
    token
}

fn named_title(browse_id: &str) -> String {
    match browse_id {
        "FEmusic_liked_videos" | "VLLM" => "Liked Music".to_string(),
        "FEmusic_liked_playlists" => "Liked playlists".to_string(),
        "FEmusic_history" => "History".to_string(),
        other => other.to_string(),
    }
}

pub fn music_page(data: &Value, browse_id: &str) -> Value {
    let mut header_node = None;
    walk(data, &mut |v| {
        if header_node.is_some() {
            return;
        }
        for key in ["musicResponsiveHeaderRenderer", "musicEditablePlaylistDetailHeaderRenderer", "musicDetailHeaderRenderer", "musicImmersiveHeaderRenderer"] {
            if let Some(header) = v.get(key) {
                header_node = Some(header.clone());
                return;
            }
        }
    });
    let (title, subtitle, artist, thumbnail) = if let Some(header) = header_node {
        let title = text_of(header.get("title"));
        let mut subtitle = text_of(header.get("subtitle"));
        let second = text_of(header.get("secondSubtitle"));
        if subtitle.is_empty() {
            subtitle = second;
        } else if !second.is_empty() {
            subtitle = format!("{subtitle} · {second}");
        }
        (title, subtitle, text_of(header.get("straplineTextOne")), music_thumb(&header))
    } else {
        (String::new(), String::new(), String::new(), String::new())
    };
    let title = if title.is_empty() { named_title(browse_id) } else { title };
    let tracks = music_tracks(data);
    json!({
        "header": { "title": title, "subtitle": subtitle, "artist": artist, "thumbnail": thumbnail },
        "shelves": music_shelves(data),
        "tracks": tracks,
        "items": tracks,
        "continuation": music_continuation(data)
    })
}

pub async fn music_browse(client: &reqwest::Client, browse_id: &str, continuation: &str, authed_body: Option<Value>) -> Result<Value, String> {
    let url = format!("https://music.youtube.com/youtubei/v1/browse?key={KEY}&prettyPrint=false");
    let body = if let Some(body) = authed_body {
        body
    } else if !continuation.is_empty() {
        json!({ "context": { "client": music_client() }, "continuation": continuation })
    } else {
        json!({ "context": { "client": music_client() }, "browseId": browse_id })
    };
    let data = post_json(
        client,
        &url,
        &body,
        &[
            ("Origin", "https://music.youtube.com"),
            ("Referer", "https://music.youtube.com/"),
            ("X-YouTube-Client-Name", "67"),
            ("X-YouTube-Client-Version", "1.20241120.01.00"),
        ],
    )
    .await?;
    Ok(music_page(&data, browse_id))
}

pub async fn music_search(client: &reqwest::Client, query: &str) -> Value {
    let url = format!("https://music.youtube.com/youtubei/v1/search?key={KEY}&prettyPrint=false");
    match post_json(
        client,
        &url,
        &json!({ "context": { "client": music_client() }, "query": query }),
        &[("Origin", "https://music.youtube.com"), ("Referer", "https://music.youtube.com/")],
    )
    .await
    {
        Ok(data) => {
            let mut items = Vec::new();
            walk(&data, &mut |v| {
                if let Some(r) = v.get("musicResponsiveListItemRenderer") {
                    if let Some(item) = music_list_item(r) { items.push(item); }
                } else if let Some(r) = v.get("musicTwoRowItemRenderer") {
                    if let Some(item) = music_card(r) { items.push(item); }
                }
            });
            json!({ "items": items, "continuation": music_continuation(&data), "error": null })
        }
        Err(e) => json!({ "items": [], "continuation": "", "error": e }),
    }
}

struct StreamClient {
    label: &'static str,
    name_num: &'static str,
    client: Value,
    ua: &'static str,
}

fn stream_clients() -> Vec<StreamClient> {
    vec![
        StreamClient {
            label: "visionos",
            name_num: "101",
            client: json!({
                "clientName": "VISIONOS",
                "clientVersion": "1.02",
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "osName": "visionOS",
                "osVersion": "26.5.23O471",
                "hl": "en",
                "gl": "US",
                "timeZone": "UTC",
                "utcOffsetMinutes": 0
            }),
            ua: "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
        },
        StreamClient {
            label: "android_vr",
            name_num: "28",
            client: json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.60.19",
                "hl": "en",
                "gl": "US",
                "timeZone": "UTC",
                "utcOffsetMinutes": 0
            }),
            ua: "com.google.android.apps.youtube.vr.oculus/1.60.19",
        },
    ]
}

pub struct MediaPair {
    pub video_url: String,
    pub audio_url: String,
    #[allow(dead_code)]
    pub height: u64,
}

fn plain_url(f: &Value) -> Option<&str> {
    if f.get("signatureCipher").is_some() || f.get("cipher").is_some() {
        return None;
    }
    f.get("url").and_then(|u| u.as_str()).filter(|u| u.starts_with("http"))
}

pub fn pick_pair(data: &Value, quality: &str) -> Option<MediaPair> {
    if data.pointer("/playabilityStatus/status").and_then(|v| v.as_str()) != Some("OK") {
        return None;
    }
    let adaptive = data.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    let cap: u64 = if quality.is_empty() || quality == "auto" {
        1080
    } else {
        quality.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1080)
    };
    let mut videos: Vec<&Value> = adaptive
        .iter()
        .filter(|f| {
            let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
            plain_url(f).is_some() && mime.starts_with("video/") && mime.contains("avc1") && mime.contains("mp4") && f.get("height").and_then(|v| v.as_u64()).unwrap_or(0) <= cap
        })
        .collect();
    videos.sort_by_key(|f| std::cmp::Reverse((f.get("height").and_then(|v| v.as_u64()).unwrap_or(0), f.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0))));
    let mut audios: Vec<&Value> = adaptive
        .iter()
        .filter(|f| {
            let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
            plain_url(f).is_some() && mime.starts_with("audio/") && mime.contains("mp4a")
        })
        .collect();
    let prefer_english = quality != "audio";
    audios.sort_by_key(|f| {
        let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let english = prefer_english && (mime.contains("en") || f.get("audioTrack").and_then(|a| a.get("id")).and_then(|v| v.as_str()).unwrap_or("").contains(".en"));
        std::cmp::Reverse((english, f.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0)))
    });
    if quality == "audio" {
        let audio = audios.first()?;
        return Some(MediaPair {
            video_url: String::new(),
            audio_url: plain_url(audio)?.to_string(),
            height: 0,
        });
    }
    let video = videos.first()?;
    let audio = audios.first()?;
    Some(MediaPair {
        video_url: plain_url(video)?.to_string(),
        audio_url: plain_url(audio)?.to_string(),
        height: video.get("height").and_then(|v| v.as_u64()).unwrap_or(0),
    })
}

pub async fn player(client: &reqwest::Client, video_id: &str, visitor: &mut Option<String>) -> Result<Value, String> {
    let url = format!("https://www.youtube.com/youtubei/v1/player?key={KEY}&prettyPrint=false");
    let mut last = None;
    for c in stream_clients() {
        let mut client_obj = c.client.clone();
        if let Some(v) = visitor.clone() {
            client_obj["visitorData"] = json!(v);
        }
        let version = c.client.get("clientVersion").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let body = json!({
            "context": { "client": client_obj },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let mut req = client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", c.ua)
            .header("Origin", "https://www.youtube.com")
            .header("X-YouTube-Client-Name", c.name_num)
            .header("X-YouTube-Client-Version", &version)
            .json(&body);
        if let Some(v) = visitor.clone() {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(_) => continue,
        };
        if !resp.status().is_success() {
            continue;
        }
        let data: Value = match resp.json().await {
            Ok(d) => d,
            Err(_) => continue,
        };
        if let Some(vd) = data.pointer("/responseContext/visitorData").and_then(|v| v.as_str()) {
            *visitor = Some(vd.to_string());
        }
        if data.pointer("/playabilityStatus/status").and_then(|v| v.as_str()) == Some("LOGIN_REQUIRED") {
            let fresh = data.pointer("/responseContext/visitorData").and_then(|v| v.as_str()).map(|s| s.to_string());
            if fresh.is_some() && fresh != *visitor {
                if let Some(vd) = fresh {
                    *visitor = Some(vd);
                    let mut retry_client = c.client.clone();
                    retry_client["visitorData"] = json!(visitor.clone().unwrap_or_default());
                    let retry_body = json!({
                        "context": { "client": retry_client },
                        "videoId": video_id,
                        "contentCheckOk": true,
                        "racyCheckOk": true
                    });
                    let retry = client
                        .post(&url)
                        .header("Content-Type", "application/json")
                        .header("User-Agent", c.ua)
                        .header("Origin", "https://www.youtube.com")
                        .header("X-YouTube-Client-Name", c.name_num)
                        .header("X-YouTube-Client-Version", &version)
                        .header("X-Goog-Visitor-Id", visitor.clone().unwrap_or_default())
                        .json(&retry_body);
                    if let Ok(resp) = retry.send().await {
                        if resp.status().is_success() {
                            if let Ok(retried) = resp.json::<Value>().await {
                                if let Some(vd) = retried.pointer("/responseContext/visitorData").and_then(|v| v.as_str()) {
                                    *visitor = Some(vd.to_string());
                                }
                                if retried.pointer("/playabilityStatus/status").and_then(|v| v.as_str()) == Some("OK") {
                                    return Ok(retried);
                                }
                                last = Some(retried);
                                continue;
                            }
                        }
                    }
                }
            }
            last = Some(data);
            continue;
        }
        let _ = c.label;
        return Ok(data);
    }
    last.ok_or_else(|| "no player response".to_string())
}

pub fn caption_tracks_from_player(data: &Value) -> Vec<Value> {
    let Some(tracks) = data.pointer("/captions/playerCaptionsTracklistRenderer/captionTracks").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    tracks
        .iter()
        .filter_map(|t| {
            let lang = t.get("languageCode").and_then(|v| v.as_str()).unwrap_or("");
            if lang.is_empty() {
                return None;
            }
            let kind = t.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            Some(json!({
                "languageCode": lang,
                "name": text_of(t.get("name")),
                "kind": kind
            }))
        })
        .collect()
}

pub fn caption_tracks_from_html(html: &str) -> Vec<Value> {
    let marker = "\"captionTracks\":";
    let Some(start) = html.find(marker) else { return Vec::new() };
    let slice = &html[start + marker.len()..];
    let Some(end) = slice.find("],") else { return Vec::new() };
    let raw = format!("{}]", &slice[..end]);
    let Ok(tracks) = serde_json::from_str::<Vec<Value>>(&raw) else { return Vec::new() };
    tracks
        .iter()
        .filter_map(|t| {
            let lang = t.get("languageCode").and_then(|v| v.as_str()).unwrap_or("");
            if lang.is_empty() { return None; }
            Some(json!({
                "languageCode": lang,
                "name": text_of(t.get("name")),
                "kind": t.get("kind").and_then(|v| v.as_str()).unwrap_or("")
            }))
        })
        .collect()
}

pub async fn video_info(client: &reqwest::Client, video_id: &str) -> Value {
    if video_id.is_empty() {
        return json!({ "info": null, "error": "No video ID" });
    }
    let watch = format!("https://www.youtube.com/watch?v={video_id}");
    let oembed_url = format!("https://www.youtube.com/oembed?url={}&format=json", urlencoding::encode(&watch));
    let (oembed, html) = tokio::join!(get_json(client, &oembed_url), get_text(client, &watch));
    if let Ok(oembed) = oembed {
        let html = html.unwrap_or_default();
        let duration = html
            .split("\"lengthSeconds\":\"").nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse::<u64>().ok())
            .map(fmt_duration)
            .unwrap_or_default();
        let views = html
            .split("\"viewCount\":\"").nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|n| format_views(n))
            .unwrap_or_default();
        let description = html
            .split("\"shortDescription\":\"").nth(1)
            .and_then(|s| s.split("\",\"").next())
            .unwrap_or("")
            .replace("\\n", "\n")
            .replace("\\\"", "\"");
        return json!({
            "info": {
                "id": video_id,
                "title": oembed.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                "channel": oembed.get("author_name").and_then(|v| v.as_str()).unwrap_or(""),
                "views": views,
                "duration": duration,
                "description": description,
                "thumbnail": oembed.get("thumbnail_url").and_then(|v| v.as_str()).unwrap_or(""),
                "captions": caption_tracks_from_html(&html)
            },
            "error": null
        });
    }
    let mut visitor = None;
    match player(client, video_id, &mut visitor).await {
        Ok(data) => {
            let vd = data.get("videoDetails").cloned().unwrap_or(json!({}));
            let secs = vd.get("lengthSeconds").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0);
            json!({
                "info": {
                    "id": video_id,
                    "title": vd.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                    "channel": vd.get("author").and_then(|v| v.as_str()).unwrap_or(""),
                    "views": vd.get("viewCount").and_then(|v| v.as_str()).and_then(|s| s.parse::<u64>().ok()).map(format_views).unwrap_or_default(),
                    "duration": if secs > 0 { fmt_duration(secs) } else { String::new() },
                    "description": vd.get("shortDescription").and_then(|v| v.as_str()).unwrap_or(""),
                    "thumbnail": last_thumb(&vd),
                    "captions": caption_tracks_from_player(&data)
                },
                "error": null
            })
        }
        Err(e) => json!({ "info": null, "error": e }),
    }
}

fn format_views(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}

pub fn parse_vtt(text: &str) -> Vec<Value> {
    let mut cues = Vec::new();
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').split('\n').collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if let Some((start, end)) = parse_stamp(line) {
            i += 1;
            let mut parts = Vec::new();
            while i < lines.len() && !lines[i].trim().is_empty() {
                parts.push(lines[i].trim().to_string());
                i += 1;
            }
            let cue_text = strip_tags(&parts.join("\n"));
            if !cue_text.is_empty() && end > start {
                cues.push(json!({ "start": start, "end": end, "text": cue_text }));
            }
        }
        i += 1;
    }
    cues
}

fn parse_stamp(line: &str) -> Option<(f64, f64)> {
    let (left, right) = line.split_once("-->")?;
    Some((stamp_seconds(left.trim())?, stamp_seconds(right.trim().split_whitespace().next()?)?))
}

fn stamp_seconds(stamp: &str) -> Option<f64> {
    let mut parts = stamp.split(':').collect::<Vec<_>>();
    if parts.len() == 2 {
        parts.insert(0, "0");
    }
    if parts.len() != 3 {
        return None;
    }
    let (sec, ms) = parts[2].split_once('.').unwrap_or((parts[2], "0"));
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = sec.parse().ok()?;
    let frac: f64 = format!("0.{ms}").parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s + frac)
}

fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        if c == '<' { inside = true; continue; }
        if c == '>' { inside = false; continue; }
        if !inside { out.push(c); }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&nbsp;", " ").trim().to_string()
}

fn legacy_comment(r: &Value) -> Option<Value> {
    let id = r.get("commentId").and_then(|v| v.as_str()).unwrap_or("");
    let text = text_of(r.get("contentText"));
    let author = text_of(r.get("authorText"));
    if id.is_empty() || (text.is_empty() && author.is_empty()) {
        return None;
    }
    Some(json!({
        "id": id,
        "text": text,
        "time": text_of(r.get("publishedTimeText")),
        "author": author,
        "avatar": r.pointer("/authorThumbnail/thumbnails").and_then(|v| v.as_array()).and_then(|a| a.last()).and_then(|t| t.get("url")).and_then(|u| u.as_str()).unwrap_or(""),
        "likes": text_of(r.get("voteCount")),
        "replies": r.get("replyCount").map(|v| v.to_string().trim_matches('"').to_string()).unwrap_or_default(),
        "creator": r.get("authorIsChannelOwner").and_then(|v| v.as_bool()).unwrap_or(false),
        "replyToken": ""
    }))
}

pub fn parse_comments(data: &Value) -> Value {
    let mut comments = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut continuation = String::new();
    let mut disabled = String::new();
    let mut create_params = String::new();
    walk(data, &mut |v| {
        if let Some(r) = v.get("commentRenderer") {
            if let Some(c) = legacy_comment(r) {
                let id = c.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if seen.insert(id) { comments.push(c); }
            }
        }
        if let Some(p) = v.get("commentEntityPayload") {
            let id = p.pointer("/properties/commentId").and_then(|x| x.as_str()).unwrap_or("");
            let text = p.pointer("/properties/content/content").and_then(|x| x.as_str()).unwrap_or("");
            let author = p.pointer("/author/displayName").and_then(|x| x.as_str()).unwrap_or("");
            if !id.is_empty() && seen.insert(id.to_string()) && (!text.is_empty() || !author.is_empty()) {
                comments.push(json!({
                    "id": id,
                    "text": text,
                    "time": p.pointer("/properties/publishedTime").and_then(|x| x.as_str()).unwrap_or(""),
                    "author": author,
                    "avatar": "",
                    "likes": "",
                    "replies": "",
                    "creator": false,
                    "replyToken": ""
                }));
            }
        }
        if continuation.is_empty() {
            if let Some(t) = v.pointer("/continuationItemRenderer/continuationEndpoint/continuationCommand/token").and_then(|x| x.as_str()) {
                continuation = t.to_string();
            }
        }
        if create_params.is_empty() {
            if let Some(p) = v.pointer("/createCommentEndpoint/createCommentParams").and_then(|x| x.as_str()) {
                create_params = p.to_string();
            }
        }
        if disabled.is_empty() {
            if let Some(msg) = v.get("messageRenderer") {
                let t = text_of(msg.get("text"));
                if t.to_ascii_lowercase().contains("comment") { disabled = t; }
            }
        }
    });
    json!({
        "comments": comments,
        "continuation": continuation,
        "disabled": disabled,
        "createParams": create_params,
        "count": "",
        "sorts": [],
        "error": null
    })
}

pub async fn comments(client: &reqwest::Client, video_id: &str, continuation: &str) -> Value {
    let url = format!("https://www.youtube.com/youtubei/v1/next?key={KEY}");
    let body = if continuation.is_empty() {
        json!({ "context": { "client": web_client() }, "videoId": video_id })
    } else {
        json!({ "context": { "client": web_client() }, "continuation": continuation })
    };
    match post_json(client, &url, &body, &[]).await {
        Ok(data) => {
            if continuation.is_empty() {
                let parsed = parse_comments(&data);
                let token = parsed.get("continuation").and_then(|v| v.as_str()).unwrap_or("");
                if parsed.get("comments").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) && !token.is_empty() {
                    return Box::pin(comments(client, video_id, token)).await;
                }
                parsed
            } else {
                parse_comments(&data)
            }
        }
        Err(e) => json!({ "comments": [], "continuation": "", "disabled": "", "createParams": "", "count": "", "sorts": [], "error": e }),
    }
}

pub fn parse_lrc(raw: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let (stamps, body) = lrc_stamps(raw_line.trim());
        if stamps.is_empty() {
            continue;
        }
        let (mut words, text) = lrc_words(&body);
        if text.is_empty() && words.is_empty() {
            continue;
        }
        if words.is_empty() {
            words = interpolate_words(&text);
        }
        for t in stamps {
            let mut line = json!({ "t": t, "text": text });
            if !words.is_empty() {
                let shifted = shift_words(&words, t);
                line["words"] = Value::Array(shifted);
            }
            lines.push(line);
        }
    }
    lines.sort_by(|a, b| {
        let at = a.get("t").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let bt = b.get("t").and_then(|v| v.as_f64()).unwrap_or(0.0);
        at.partial_cmp(&bt).unwrap_or(std::cmp::Ordering::Equal)
    });
    // Word estimates need the gap to the next line, which is only known after sorting.
    for i in 0..lines.len() {
        let has_real = lines[i].get("words").and_then(|w| w.as_array()).map(|w| w.iter().any(|word| word.get("sep").is_some())).unwrap_or(false);
        if has_real {
            continue;
        }
        let text = lines[i].get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let start = lines[i].get("t").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let next = lines.get(i + 1).and_then(|l| l.get("t").and_then(|v| v.as_f64()));
        let words = timed_words(&text, start, next);
        if !words.is_empty() {
            lines[i]["words"] = Value::Array(words);
        }
    }
    lines
}

fn lrc_stamps(line: &str) -> (Vec<f64>, String) {
    let mut stamps = Vec::new();
    let mut body = String::new();
    let mut i = 0;
    while i < line.len() {
        if line.as_bytes()[i] == b'[' {
            if let Some(rel) = line[i + 1..].find(']') {
                let inside = &line[i + 1..i + 1 + rel];
                if let Some(t) = lrc_time(inside) {
                    stamps.push(t);
                    i += rel + 2;
                    continue;
                }
            }
        }
        let ch = line[i..].chars().next().unwrap_or(' ');
        body.push(ch);
        i += ch.len_utf8();
    }
    (stamps, body)
}

fn lrc_words(body: &str) -> (Vec<Value>, String) {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < body.len() {
        if body.as_bytes()[i] == b'<' {
            if let Some(rel) = body[i + 1..].find('>') {
                let tag = &body[i + 1..i + 1 + rel];
                let after = i + 1 + rel + 1;
                if lrc_time(tag).is_some() {
                    let t = lrc_time(tag).unwrap_or(0.0);
                    let next = body[after..].find('<').map(|n| after + n).unwrap_or(body.len());
                    let raw = &body[after..next];
                    let w = raw.trim();
                    if !w.is_empty() {
                        let sep = if raw.chars().last().map(|c| c.is_whitespace()).unwrap_or(false) { " " } else { "" };
                        words.push(json!({ "t": t, "w": w, "sep": sep }));
                    }
                    text.push_str(raw);
                    i = next;
                    continue;
                }
            }
        }
        let ch = body[i..].chars().next().unwrap_or(' ');
        text.push(ch);
        i += ch.len_utf8();
    }
    (words, text.trim().to_string())
}

fn interpolate_words(text: &str) -> Vec<Value> {
    text.split_whitespace().filter(|w| !w.is_empty()).map(|w| json!({ "w": w })).collect()
}

fn shift_words(words: &[Value], _line_t: f64) -> Vec<Value> {
    words.to_vec()
}

fn timed_words(text: &str, start: f64, next: Option<f64>) -> Vec<Value> {
    let tokens: Vec<&str> = text.split_whitespace().filter(|w| !w.is_empty()).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let gap = next.map(|n| (n - start).max(0.3)).unwrap_or(4.0);
    let weights: Vec<f64> = tokens.iter().map(|w| syllables(w) as f64 + w.len() as f64 * 0.15).collect();
    let total = weights.iter().sum::<f64>().max(1.0);
    let est = total * 0.26 + 0.35;
    let dur = gap.min(est.max(0.7));
    let mut acc = 0.0;
    tokens.into_iter().zip(weights).map(|(w, weight)| {
        let t = start + (dur * acc) / total;
        acc += weight;
        let end = start + (dur * acc) / total;
        json!({ "t": t, "end": end, "w": w })
    }).collect()
}

fn syllables(word: &str) -> usize {
    let mut count = 0;
    let mut in_group = false;
    for c in word.to_ascii_lowercase().chars() {
        if "aeiouy".contains(c) {
            if !in_group {
                count += 1;
                in_group = true;
            }
        } else {
            in_group = false;
        }
    }
    count.max(1)
}

fn lrc_time(stamp: &str) -> Option<f64> {
    let (m, rest) = stamp.split_once(':')?;
    let (s, frac) = rest.split_once(['.', ':']).unwrap_or((rest, "0"));
    let m: f64 = m.parse().ok()?;
    let s: f64 = s.parse().ok()?;
    let frac: f64 = format!("0.{frac}").parse().unwrap_or(0.0);
    Some(m * 60.0 + s + frac)
}

const LYRIC_UA: &str = "Kovatube/1.2 (https://github.com/98Reyansh/Kovatube; 98reyansh@users.noreply.github.com)";

pub async fn lyrics_for(client: &reqwest::Client, title: &str, artist: &str, album: &str, duration: &str, video_id: &str) -> Value {
    let title = lyric_query_title(title);
    let artist = primary_artist(artist);
    let dur = duration_seconds(duration);
    if let Some(ttml) = better_ttml(client, &title, &artist, album, dur, video_id).await {
        return lyric_payload(ttml, "Better Lyrics", "Lyrics · Better Lyrics");
    }
    if let Some(ttml) = lrcred_ttml(client, &title, &artist, dur).await {
        return lyric_payload(ttml, "lrc.red", "Lyrics · lrc.red");
    }
    let url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        urlencoding::encode(&title),
        urlencoding::encode(&artist)
    );
    let hits = match get_json(client, &url).await {
        Ok(Value::Array(items)) => items,
        _ => return json!({ "ok": false, "reason": "No lyrics", "synced": null, "lyrics": "", "footer": "" }),
    };
    let mut best: Option<(f64, Value)> = None;
    for hit in hits {
        let name = hit.get("trackName").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let by = hit.get("artistName").and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let mut score = 0.0;
        if name == title.to_ascii_lowercase() { score += 8.0; }
        else if !title.is_empty() && (name.contains(&title.to_ascii_lowercase()) || title.to_ascii_lowercase().contains(&name)) { score += 3.0; }
        if !artist.is_empty() && (by == artist.to_ascii_lowercase() || by.contains(&artist.to_ascii_lowercase()) || artist.to_ascii_lowercase().contains(&by)) { score += 4.0; }
        if let (Some(d), Some(want)) = (hit.get("duration").and_then(|v| v.as_f64()), dur) {
            let diff = (d - want).abs();
            // A different cut of the same name (remix, extended intro) is what
            // throws the words off the recording that is actually playing.
            if diff > 12.0 { score -= 30.0; } else { score -= diff; }
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, hit));
        }
    }
    let Some((_, hit)) = best else {
        return json!({ "ok": false, "reason": "No lyrics", "synced": null, "lyrics": "", "footer": "" });
    };
    if let Some(synced) = hit.get("syncedLyrics").and_then(|v| v.as_str()) {
        let lines = parse_lrc(synced);
        if lines.len() >= 2 {
            return json!({ "ok": true, "synced": lines, "syncType": "line", "source": "LRCLIB", "lyrics": "", "footer": "Lyrics · LRCLIB" });
        }
    }
    let plain = hit.get("plainLyrics").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if plain.is_empty() {
        json!({ "ok": false, "reason": "No lyrics", "synced": null, "lyrics": "", "footer": "" })
    } else {
        json!({ "ok": true, "synced": null, "syncType": "plain", "source": "LRCLIB", "lyrics": plain, "footer": "Lyrics · LRCLIB" })
    }
}

fn lyric_payload(ttml: String, source: &str, footer: &str) -> Value {
    let lines = ttml_lines(&ttml);
    json!({
        "ok": true,
        "ttml": ttml,
        "synced": if lines.len() >= 2 { Value::Array(lines) } else { Value::Null },
        "syncType": "word",
        "source": source,
        "lyrics": "",
        "footer": footer,
    })
}

fn lyric_query_title(title: &str) -> String {
    let mut out = title.trim().to_string();
    for sep in ['[', '('] {
        if let Some(i) = out.find(sep) {
            let tail = out[i..].to_ascii_lowercase();
            if tail.contains("official") || tail.contains("lyric") || tail.contains("audio")
                || tail.contains("from ") || tail.contains("video") || tail.contains("visual")
            {
                out.truncate(i);
            }
        }
    }
    out.trim().trim_end_matches('-').trim().to_string()
}

fn primary_artist(artist: &str) -> String {
    let cut = artist.split([',', '&', '·']).next().unwrap_or(artist);
    let cut = cut.split(" feat").next().unwrap_or(cut);
    let cut = cut.split(" ft.").next().unwrap_or(cut);
    cut.trim().to_string()
}

async fn better_ttml(client: &reqwest::Client, title: &str, artist: &str, album: &str, dur: Option<f64>, video_id: &str) -> Option<String> {
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    let seconds = dur.map(|n| format!("{}", n.round() as i64)).unwrap_or_default();
    let url = format!(
        "https://api.betterlyrics.org/getLyrics?s={}&a={}&al={}&d={}&videoId={}",
        urlencoding::encode(title),
        urlencoding::encode(artist),
        urlencoding::encode(album),
        urlencoding::encode(&seconds),
        urlencoding::encode(video_id),
    );
    let data = lyric_json(client, &url).await?;
    let ttml = data.get("ttml").and_then(|v| v.as_str()).unwrap_or("");
    if ttml.contains("<p") { Some(ttml.to_string()) } else { None }
}

async fn lrcred_ttml(client: &reqwest::Client, title: &str, artist: &str, dur: Option<f64>) -> Option<String> {
    if title.is_empty() {
        return None;
    }
    let url = format!("https://lrc.red/search.json?q={}", urlencoding::encode(&format!("{title} {artist}").trim()));
    let data = lyric_json(client, &url).await?;
    let hits = data.get("hits").and_then(|v| v.as_array())?;
    let mut best: Option<(f64, String)> = None;
    for hit in hits {
        let name = hit.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let by = hit.get("artist").and_then(|v| v.as_str()).unwrap_or("");
        let isrc = hit.get("isrc").and_then(|v| v.as_str()).unwrap_or("");
        if isrc.len() < 8 {
            continue;
        }
        let mut score = title_score(title, name) + artist_score(artist, by);
        if score < 6.0 {
            continue;
        }
        if let (Some(d), Some(want)) = (hit.get("duration").and_then(|v| v.as_f64()), dur) {
            let diff = (d - want).abs();
            if diff > 8.0 {
                continue;
            }
            score -= diff;
        }
        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, isrc.to_string()));
        }
    }
    let (_, isrc) = best?;
    let resp = client.get(format!("https://lrc.red/s/{isrc}.ttml")).header("User-Agent", LYRIC_UA).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    if text.contains("<p") { Some(text) } else { None }
}

async fn lyric_json(client: &reqwest::Client, url: &str) -> Option<Value> {
    let resp = client.get(url).header("User-Agent", LYRIC_UA).header("Accept", "application/json").send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json().await.ok()
}

fn title_score(want: &str, got: &str) -> f64 {
    let want = want.to_ascii_lowercase();
    let got = got.to_ascii_lowercase();
    if want == got { 8.0 }
    else if !want.is_empty() && (got.contains(&want) || want.contains(&got)) { 4.0 }
    else { 0.0 }
}

fn artist_score(want: &str, got: &str) -> f64 {
    let want = want.to_ascii_lowercase();
    let got = got.to_ascii_lowercase();
    if want.is_empty() { return 0.0; }
    if want == got || got.contains(&want) || want.contains(&got) { 4.0 } else { 0.0 }
}

fn ttml_lines(ttml: &str) -> Vec<Value> {
    let mut lines = Vec::new();
    let mut rest = ttml;
    while let Some(start) = rest.find("<p ") {
        rest = &rest[start + 3..];
        let Some(tag_end) = rest.find('>') else { break };
        let open = &rest[..tag_end];
        rest = &rest[tag_end + 1..];
        let Some(close) = rest.find("</p>") else { break };
        let inner = &rest[..close];
        rest = &rest[close + 4..];
        let Some(t) = attr_value(open, "begin").and_then(|v| ttml_time(&v)) else { continue };
        let end = attr_value(open, "end").and_then(|v| ttml_time(&v));
        let (words, text) = ttml_spans(inner);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let mut line = json!({ "t": t, "text": text });
        if let Some(end) = end { line["end"] = json!(end); }
        if !words.is_empty() { line["words"] = Value::Array(words); }
        lines.push(line);
    }
    lines
}

fn ttml_spans(inner: &str) -> (Vec<Value>, String) {
    let mut words = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < inner.len() {
        if inner.as_bytes()[i] == b'<' && inner[i..].starts_with("<span") {
            if let Some(rel) = inner[i..].find('>') {
                let open = &inner[i + 5..i + rel];
                let after = i + rel + 1;
                if let Some(end_rel) = inner[after..].find("</span>") {
                    let raw = &inner[after..after + end_rel];
                    let w = raw.trim();
                    let after_span = after + end_rel + "</span>".len();
                    let sep = if inner[after_span..].starts_with(char::is_whitespace) { " " } else { "" };
                    if let Some(t) = attr_value(open, "begin").and_then(|v| ttml_time(&v)) {
                        if !w.is_empty() {
                            let mut word = json!({ "t": t, "w": w, "sep": sep });
                            if let Some(end) = attr_value(open, "end").and_then(|v| ttml_time(&v)) {
                                word["end"] = json!(end);
                            }
                            words.push(word);
                        }
                    }
                    text.push_str(raw);
                    if sep == " " { text.push(' '); }
                    i = after_span;
                    continue;
                }
            }
        }
        if inner.as_bytes().get(i) == Some(&b'<') {
            if let Some(rel) = inner[i..].find('>') {
                i += rel + 1;
                continue;
            }
        }
        let ch = inner[i..].chars().next().unwrap_or(' ');
        if !ch.is_whitespace() || !text.ends_with(' ') {
            text.push(ch);
        }
        i += ch.len_utf8();
    }
    (words, text)
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let start = tag.find(&needle)? + needle.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_string())
}

fn ttml_time(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    if raw.contains(':') {
        let parts: Vec<&str> = raw.split(':').collect();
        if parts.len() == 3 {
            let h: f64 = parts[0].parse().ok()?;
            let m: f64 = parts[1].parse().ok()?;
            let s: f64 = parts[2].parse().ok()?;
            return Some(h * 3600.0 + m * 60.0 + s);
        }
        return lrc_time(raw);
    }
    raw.parse().ok()
}

fn duration_seconds(duration: &str) -> Option<f64> {
    if duration.is_empty() { return None; }
    let parts: Vec<&str> = duration.split(':').collect();
    if parts.len() == 2 {
        let m: f64 = parts[0].parse().ok()?;
        let s: f64 = parts[1].parse().ok()?;
        return Some(m * 60.0 + s);
    }
    if parts.len() == 3 {
        let h: f64 = parts[0].parse().ok()?;
        let m: f64 = parts[1].parse().ok()?;
        let s: f64 = parts[2].parse().ok()?;
        return Some(h * 3600.0 + m * 60.0 + s);
    }
    duration.parse().ok()
}

pub fn stream_format(quality: &str) -> String {
    if quality == "audio" {
        return "bestaudio[ext=m4a]/bestaudio".into();
    }
    let cap: u64 = if quality.is_empty() || quality == "auto" {
        1080
    } else {
        quality.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1080)
    };
    let video = format!("bestvideo[vcodec^=avc1][height<={cap}]");
    format!("{video}[ext=mp4]+bestaudio[ext=m4a][language^=en]/{video}+bestaudio[ext=m4a]/{video}[ext=mp4]+bestaudio[ext=m4a]/{video}+bestaudio")
}

pub fn download_format(height: u64) -> String {
    format!(
        "bestvideo[height<={height}][ext=mp4]+bestaudio[ext=m4a][language^=en]/bestvideo[height<={height}][ext=mp4]+bestaudio[ext=m4a]/best[height<={height}][ext=mp4]/best[height<={height}]"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_watch_id() {
        assert_eq!(extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ").as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(extract_video_id("https://youtu.be/dQw4w9WgXcQ").as_deref(), Some("dQw4w9WgXcQ"));
    }

    #[test]
    fn parses_a_vtt_cue() {
        let cues = parse_vtt("WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello &amp; welcome\n");
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0]["text"], "Hello & welcome");
    }

    #[test]
    fn reads_word_times_from_ttml() {
        let lines = ttml_lines(r#"<p begin="27.395" end="28.960"><span begin="27.395" end="27.549">I</span> <span begin="27.549" end="28.960">been</span></p>"#);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["text"], "I been");
        assert!((lines[0]["words"][0]["t"].as_f64().unwrap() - 27.395).abs() < 0.001);
        assert_eq!(lines[0]["words"][1]["w"], "been");
    }

    #[test]
    fn drops_video_suffix_from_lyric_title() {
        assert_eq!(lyric_query_title("Flower In A Hurricane [From GTAVI: Original Score]"), "Flower In A Hurricane");
    }

    #[test]
    fn strips_word_timestamps_from_lrc() {
        let lines = parse_lrc("[00:01.00]<00:01.00>Hello <00:01.40>world\n[ti:Song]\n");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["text"], "Hello world");
        let words = lines[0]["words"].as_array().unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0]["w"], "Hello");
        assert_eq!(words[1]["w"], "world");
    }
}
