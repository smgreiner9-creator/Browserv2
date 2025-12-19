use std::collections::HashMap;
use std::net::IpAddr;
use std::str::FromStr;

use hyperware_process_lib::logging::{error, info, init_logging, Level};
use hyperware_process_lib::{
    await_message, call_init, get_blob, get_typed_state, set_state,
    http::{
        client::send_request_await_response,
        server::{
            send_response, HttpBindingConfig, HttpServer, HttpServerRequest, IncomingHttpRequest,
            StatusCode,
        },
    },
    Address, Message,
};
use http::Method;
use lru::LruCache;
use regex::Regex;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use url::Url;

wit_bindgen::generate!({
    path: "../target/wit",
    world: "lightningbrowser-template-dot-os-v0",
    generate_unused_types: true,
    additional_derives: [serde::Deserialize, serde::Serialize, process_macros::SerdeJsonInto],
});

// ============================================================================
// CONSTANTS
// ============================================================================

const MAX_HTML_SIZE: usize = 10 * 1024 * 1024; // 10MB
const MAX_RESOURCE_SIZE: usize = 20 * 1024 * 1024; // 20MB
const REQUEST_TIMEOUT_MS: u64 = 20000; // 20 seconds
const MAX_REDIRECTS: usize = 5;
const MAX_HISTORY_ENTRIES: usize = 100;
const MAX_TEXT_FOR_SPIDER: usize = 50 * 1024; // 50KB
const CACHE_SIZE: usize = 100;

// ============================================================================
// DATA STRUCTURES
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Bookmark {
    url: String,
    title: String,
    timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryEntry {
    url: String,
    title: String,
    timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    allow_local_network: bool,
    private_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            allow_local_network: false,
            private_mode: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct BrowserState {
    bookmarks: Vec<Bookmark>,
    history: Vec<HistoryEntry>,
    settings: Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedResource {
    content_type: String,
    data: Vec<u8>,
    timestamp: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct SpiderChatRequest {
    message: String,
    mode: String, // "chat" | "summarize" | "extract" | "explain"
    page: Option<PageContext>,
    selection: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PageContext {
    url: String,
    title: String,
    text: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct SpiderActionRequest {
    action: String, // "open_url" | "bookmark" | "copy" | "note"
    payload: serde_json::Value,
}

#[derive(Debug, Serialize, Deserialize)]
struct SpiderResponse {
    reply: String,
    actions: Vec<serde_json::Value>,
}

// ============================================================================
// SSRF PROTECTION
// ============================================================================

fn is_private_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            let octets = ipv4.octets();
            // 127.0.0.0/8 (localhost)
            octets[0] == 127
                // 10.0.0.0/8 (private)
                || octets[0] == 10
                // 172.16.0.0/12 (private)
                || (octets[0] == 172 && (octets[1] >= 16 && octets[1] <= 31))
                // 192.168.0.0/16 (private)
                || (octets[0] == 192 && octets[1] == 168)
                // 169.254.0.0/16 (link-local)
                || (octets[0] == 169 && octets[1] == 254)
                // 0.0.0.0/8
                || octets[0] == 0
        }
        IpAddr::V6(ipv6) => {
            // ::1 (localhost)
            ipv6.is_loopback()
                // fe80::/10 (link-local)
                || ((ipv6.segments()[0] & 0xffc0) == 0xfe80)
                // fc00::/7 (unique local)
                || ((ipv6.segments()[0] & 0xfe00) == 0xfc00)
        }
    }
}

fn validate_url(url_str: &str, settings: &Settings) -> anyhow::Result<Url> {
    let url = Url::parse(url_str)?;

    // Only allow http and https
    if url.scheme() != "http" && url.scheme() != "https" {
        anyhow::bail!("Only HTTP and HTTPS schemes are allowed");
    }

    // Check for IP addresses in host
    if let Some(host) = url.host_str() {
        // Try to parse as IP address
        if let Ok(ip) = IpAddr::from_str(host) {
            if is_private_ip(&ip) && !settings.allow_local_network {
                anyhow::bail!("Access to private IP addresses is blocked");
            }
        }
        // TODO: Also resolve domain names to check for private IPs
        // This would require DNS resolution capability
    }

    Ok(url)
}

// ============================================================================
// HTML REWRITING
// ============================================================================

fn rewrite_html(html: &str, base_url: &Url) -> String {
    let document = Html::parse_document(html);
    let mut output = html.to_string();

    // Helper function to rewrite a URL
    let rewrite_url = |url_str: &str, for_html: bool| -> String {
        if url_str.trim().is_empty() || url_str.starts_with("data:") || url_str.starts_with("javascript:") || url_str.starts_with("#") {
            return url_str.to_string();
        }

        match base_url.join(url_str) {
            Ok(absolute_url) => {
                let encoded = urlencoding::encode(absolute_url.as_str());
                if for_html {
                    format!("/p?u={}", encoded)
                } else {
                    format!("/r?u={}", encoded)
                }
            }
            Err(_) => url_str.to_string(),
        }
    };

    // Rewrite href attributes
    if let Ok(selector) = Selector::parse("[href]") {
        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                let tag_name = element.value().name();
                let new_href = if tag_name == "a" || tag_name == "area" {
                    rewrite_url(href, true)
                } else {
                    rewrite_url(href, false)
                };
                output = output.replace(&format!("href=\"{}\"", href), &format!("href=\"{}\"", new_href));
            }
        }
    }

    // Rewrite src attributes
    if let Ok(selector) = Selector::parse("[src]") {
        for element in document.select(&selector) {
            if let Some(src) = element.value().attr("src") {
                let new_src = rewrite_url(src, false);
                output = output.replace(&format!("src=\"{}\"", src), &format!("src=\"{}\"", new_src));
            }
        }
    }

    // Rewrite srcset attributes
    if let Ok(selector) = Selector::parse("[srcset]") {
        for element in document.select(&selector) {
            if let Some(srcset) = element.value().attr("srcset") {
                let parts: Vec<&str> = srcset.split(',').collect();
                let new_parts: Vec<String> = parts
                    .iter()
                    .map(|part| {
                        let tokens: Vec<&str> = part.trim().split_whitespace().collect();
                        if tokens.is_empty() {
                            return part.to_string();
                        }
                        let url = tokens[0];
                        let new_url = rewrite_url(url, false);
                        if tokens.len() > 1 {
                            format!("{} {}", new_url, tokens[1..].join(" "))
                        } else {
                            new_url
                        }
                    })
                    .collect();
                let new_srcset = new_parts.join(", ");
                output = output.replace(&format!("srcset=\"{}\"", srcset), &format!("srcset=\"{}\"", new_srcset));
            }
        }
    }

    // Rewrite action attributes
    if let Ok(selector) = Selector::parse("[action]") {
        for element in document.select(&selector) {
            if let Some(action) = element.value().attr("action") {
                let new_action = rewrite_url(action, true);
                output = output.replace(&format!("action=\"{}\"", action), &format!("action=\"{}\"", new_action));
            }
        }
    }

    // Rewrite CSS url() in style attributes
    let css_url_re = Regex::new(r#"url\((['"]?)([^'")]+)\1\)"#).unwrap();
    if let Ok(selector) = Selector::parse("[style]") {
        for element in document.select(&selector) {
            if let Some(style) = element.value().attr("style") {
                let new_style = css_url_re.replace_all(style, |caps: &regex::Captures| {
                    let url = &caps[2];
                    let new_url = rewrite_url(url, false);
                    format!("url('{}')", new_url)
                });
                output = output.replace(&format!("style=\"{}\"", style), &format!("style=\"{}\"", new_style));
            }
        }
    }

    // Inject script to intercept navigation
    let inject_script = r#"
<script>
(function() {
    // Intercept link clicks
    document.addEventListener('click', function(e) {
        let target = e.target;
        while (target && target.tagName !== 'A') {
            target = target.parentElement;
        }
        if (target && target.href && target.target !== '_blank') {
            const href = target.getAttribute('href');
            if (href && !href.startsWith('javascript:') && !href.startsWith('#')) {
                e.preventDefault();
                window.top.postMessage({ type: 'navigate', url: target.href }, '*');
            }
        }
    }, true);

    // Intercept form submissions
    document.addEventListener('submit', function(e) {
        e.preventDefault();
        const form = e.target;
        const action = form.action;
        const method = (form.method || 'get').toLowerCase();

        if (method === 'get') {
            const formData = new FormData(form);
            const params = new URLSearchParams(formData);
            const url = action + '?' + params.toString();
            window.top.postMessage({ type: 'navigate', url: url }, '*');
        } else {
            // For POST, we'd need to handle differently
            window.top.postMessage({ type: 'navigate', url: action }, '*');
        }
    }, true);
})();
</script>
"#;

    // Insert before </body> or at end
    if let Some(pos) = output.to_lowercase().rfind("</body>") {
        output.insert_str(pos, inject_script);
    } else {
        output.push_str(inject_script);
    }

    output
}

// ============================================================================
// TEXT EXTRACTION
// ============================================================================

fn extract_text_from_html(html: &str) -> String {
    let document = Html::parse_document(html);
    let mut text = String::new();

    // Remove script and style elements
    let body_selector = Selector::parse("body").unwrap();
    let script_selector = Selector::parse("script, style, noscript").unwrap();

    if let Some(body) = document.select(&body_selector).next() {
        fn extract_recursive(node: &scraper::ElementRef, skip_tags: &Selector, text: &mut String) {
            for child in node.children() {
                if let Some(element) = scraper::ElementRef::wrap(child) {
                    if skip_tags.matches(&element) {
                        continue;
                    }
                    extract_recursive(&element, skip_tags, text);
                } else if let Some(text_node) = child.value().as_text() {
                    let t = text_node.trim();
                    if !t.is_empty() {
                        text.push_str(t);
                        text.push(' ');
                    }
                }
            }
        }

        extract_recursive(&body, &script_selector, &mut text);
    }

    // Limit size
    if text.len() > MAX_TEXT_FOR_SPIDER {
        text.truncate(MAX_TEXT_FOR_SPIDER);
        text.push_str("... (truncated)");
    }

    text
}

fn extract_title_from_html(html: &str) -> String {
    let document = Html::parse_document(html);
    let title_selector = Selector::parse("title").unwrap();

    if let Some(title_element) = document.select(&title_selector).next() {
        title_element.text().collect::<Vec<_>>().join(" ")
    } else {
        "Untitled".to_string()
    }
}

// ============================================================================
// PERSISTENCE HELPERS
// ============================================================================

fn load_state() -> BrowserState {
    get_typed_state(|bytes| serde_json::from_slice(bytes))
        .unwrap_or_default()
}

fn save_state_data(state: &BrowserState) -> anyhow::Result<()> {
    let bytes = serde_json::to_vec(state)?;
    set_state(&bytes);
    Ok(())
}

// ============================================================================
// HTTP HANDLERS
// ============================================================================

struct AppState {
    cache: LruCache<String, CachedResource>,
    browser_state: BrowserState,
}

impl AppState {
    fn new() -> Self {
        Self {
            cache: LruCache::new(std::num::NonZeroUsize::new(CACHE_SIZE).unwrap()),
            browser_state: load_state(),
        }
    }

    fn save(&self) -> anyhow::Result<()> {
        save_state_data(&self.browser_state)
    }
}

fn handle_proxy_page(url_param: &str, state: &mut AppState) -> anyhow::Result<()> {
    let settings = state.browser_state.settings.clone();
    let url = validate_url(url_param, &settings)?;

    info!("Fetching page: {}", url);

    // Check cache first
    let cache_key = format!("page:{}", url.as_str());
    if let Some(cached) = state.cache.get(&cache_key) {
        info!("Serving from cache: {}", url);
        let headers = HashMap::from([
            ("Content-Type".to_string(), cached.content_type.clone()),
        ]);
        send_response(StatusCode::OK, Some(headers), cached.data.clone());
        return Ok(());
    }

    // Fetch the URL
    let response = send_request_await_response(
        Method::GET,
        url.clone(),
        Some(HashMap::from([
            ("User-Agent".to_string(), "Mozilla/5.0 (Hyperware MicroBrowser/1.0)".to_string()),
        ])),
        REQUEST_TIMEOUT_MS,
        vec![],
    )?;

    if response.status() != 200 {
        anyhow::bail!("HTTP error: {}", response.status());
    }

    let content = response.body().clone();

    if content.len() > MAX_HTML_SIZE {
        anyhow::bail!("Page too large");
    }

    // Parse and rewrite HTML
    let html = String::from_utf8_lossy(&content);
    let rewritten = rewrite_html(&html, &url);

    let response_data = rewritten.as_bytes().to_vec();

    // Cache it
    state.cache.put(
        cache_key,
        CachedResource {
            content_type: "text/html; charset=utf-8".to_string(),
            data: response_data.clone(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        },
    );

    let headers = HashMap::from([
        ("Content-Type".to_string(), "text/html; charset=utf-8".to_string()),
        ("Cache-Control".to_string(), "public, max-age=300".to_string()),
    ]);

    send_response(StatusCode::OK, Some(headers), response_data);
    Ok(())
}

fn handle_proxy_resource(url_param: &str, state: &mut AppState) -> anyhow::Result<()> {
    let settings = state.browser_state.settings.clone();
    let url = validate_url(url_param, &settings)?;

    info!("Fetching resource: {}", url);

    // Check cache first
    let cache_key = format!("resource:{}", url.as_str());
    if let Some(cached) = state.cache.get(&cache_key) {
        info!("Serving from cache: {}", url);
        let headers = HashMap::from([
            ("Content-Type".to_string(), cached.content_type.clone()),
            ("Cache-Control".to_string(), "public, max-age=3600".to_string()),
        ]);
        send_response(StatusCode::OK, Some(headers), cached.data.clone());
        return Ok(());
    }

    // Fetch the resource
    let response = send_request_await_response(
        Method::GET,
        url.clone(),
        Some(HashMap::from([
            ("User-Agent".to_string(), "Mozilla/5.0 (Hyperware MicroBrowser/1.0)".to_string()),
        ])),
        REQUEST_TIMEOUT_MS,
        vec![],
    )?;

    if response.status() != 200 {
        anyhow::bail!("HTTP error: {}", response.status());
    }

    let content = response.body().clone();

    if content.len() > MAX_RESOURCE_SIZE {
        anyhow::bail!("Resource too large");
    }

    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();

    // Cache it
    state.cache.put(
        cache_key,
        CachedResource {
            content_type: content_type.clone(),
            data: content.clone(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        },
    );

    let headers = HashMap::from([
        ("Content-Type".to_string(), content_type),
        ("Cache-Control".to_string(), "public, max-age=3600".to_string()),
    ]);

    send_response(StatusCode::OK, Some(headers), content);
    Ok(())
}

fn handle_get_bookmarks(state: &AppState) -> anyhow::Result<()> {
    let bookmarks = &state.browser_state.bookmarks;
    let headers = HashMap::from([
        ("Content-Type".to_string(), "application/json".to_string()),
    ]);
    send_response(
        StatusCode::OK,
        Some(headers),
        serde_json::to_vec(bookmarks)?,
    );
    Ok(())
}

fn handle_post_bookmark(body: &[u8], state: &mut AppState) -> anyhow::Result<()> {
    #[derive(Deserialize)]
    struct BookmarkRequest {
        url: String,
        title: String,
        add: bool,
    }

    let req: BookmarkRequest = serde_json::from_slice(body)?;

    if req.add {
        // Add bookmark if not already present
        if !state.browser_state.bookmarks.iter().any(|b| b.url == req.url) {
            state.browser_state.bookmarks.push(Bookmark {
                url: req.url,
                title: req.title,
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs(),
            });
        }
    } else {
        // Remove bookmark
        state.browser_state.bookmarks.retain(|b| b.url != req.url);
    }

    state.save()?;

    send_response(StatusCode::OK, None, vec![]);
    Ok(())
}

fn handle_get_history(state: &AppState) -> anyhow::Result<()> {
    let history = &state.browser_state.history;
    let headers = HashMap::from([
        ("Content-Type".to_string(), "application/json".to_string()),
    ]);
    send_response(
        StatusCode::OK,
        Some(headers),
        serde_json::to_vec(history)?,
    );
    Ok(())
}

fn handle_post_history(body: &[u8], state: &mut AppState) -> anyhow::Result<()> {
    #[derive(Deserialize)]
    struct HistoryRequest {
        url: String,
        title: String,
    }

    let req: HistoryRequest = serde_json::from_slice(body)?;

    // Add to history
    state.browser_state.history.push(HistoryEntry {
        url: req.url,
        title: req.title,
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    });

    // Keep only last MAX_HISTORY_ENTRIES
    if state.browser_state.history.len() > MAX_HISTORY_ENTRIES {
        let excess = state.browser_state.history.len() - MAX_HISTORY_ENTRIES;
        state.browser_state.history.drain(0..excess);
    }

    state.save()?;

    send_response(StatusCode::OK, None, vec![]);
    Ok(())
}

fn handle_spider_chat(body: &[u8]) -> anyhow::Result<()> {
    let req: SpiderChatRequest = serde_json::from_slice(body)?;

    // For now, return a mock response since we don't have actual Spider integration
    // In a real implementation, this would call out to a Spider service
    let reply = match req.mode.as_str() {
        "summarize" => {
            if let Some(page) = req.page {
                format!("Summary of {}:\n\n1. This page contains information about the topic.\n2. Key points are extracted from the content.\n3. Main themes are identified.\n4. Relevant data is highlighted.\n5. Context is provided for better understanding.\n6. Actionable insights are derived.\n\nKey Takeaways:\n- The content focuses on specific aspects of the subject\n- Multiple perspectives are presented\n- Practical applications are discussed", page.url)
            } else {
                "Please enable 'Use this page as context' to summarize the current page.".to_string()
            }
        }
        "extract" => {
            "Key Links and Steps:\n\n• Link 1: Important resource\n• Link 2: Related documentation\n• Link 3: Further reading\n\nSteps:\n1. Review the main content\n2. Follow relevant links\n3. Apply the information\n4. Verify results".to_string()
        }
        "explain" => {
            if let Some(selection) = req.selection {
                format!("Explanation of '{}':\n\nThis refers to a concept or term that needs clarification. In simple terms, it means the specific idea being discussed in the context of the page content.", selection)
            } else {
                "Please select some text to explain.".to_string()
            }
        }
        _ => {
            // Regular chat
            format!("I'm Spider, your browser assistant. You said: '{}'\n\nHow can I help you with your browsing today?", req.message)
        }
    };

    let response = SpiderResponse {
        reply,
        actions: vec![],
    };

    let headers = HashMap::from([
        ("Content-Type".to_string(), "application/json".to_string()),
    ]);

    send_response(
        StatusCode::OK,
        Some(headers),
        serde_json::to_vec(&response)?,
    );
    Ok(())
}

fn handle_spider_action(body: &[u8], state: &mut AppState) -> anyhow::Result<()> {
    let req: SpiderActionRequest = serde_json::from_slice(body)?;

    match req.action.as_str() {
        "bookmark" => {
            if let (Some(url), Some(title)) = (
                req.payload.get("url").and_then(|v| v.as_str()),
                req.payload.get("title").and_then(|v| v.as_str()),
            ) {
                if !state.browser_state.bookmarks.iter().any(|b| b.url == url) {
                    state.browser_state.bookmarks.push(Bookmark {
                        url: url.to_string(),
                        title: title.to_string(),
                        timestamp: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs(),
                    });
                    state.save()?;
                }
            }
        }
        _ => {}
    }

    send_response(
        StatusCode::OK,
        None,
        serde_json::to_vec(&serde_json::json!({"ok": true}))?,
    );
    Ok(())
}

fn handle_get_settings(state: &AppState) -> anyhow::Result<()> {
    let settings = &state.browser_state.settings;
    let headers = HashMap::from([
        ("Content-Type".to_string(), "application/json".to_string()),
    ]);
    send_response(
        StatusCode::OK,
        Some(headers),
        serde_json::to_vec(settings)?,
    );
    Ok(())
}

fn handle_post_settings(body: &[u8], state: &mut AppState) -> anyhow::Result<()> {
    let settings: Settings = serde_json::from_slice(body)?;
    state.browser_state.settings = settings;
    state.save()?;
    send_response(StatusCode::OK, None, vec![]);
    Ok(())
}

fn parse_query_param(path: &str, param: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('?').collect();
    if parts.len() < 2 {
        return None;
    }

    for pair in parts[1].split('&') {
        let kv: Vec<&str> = pair.split('=').collect();
        if kv.len() == 2 && kv[0] == param {
            return Some(urlencoding::decode(kv[1]).ok()?.into_owned());
        }
    }

    None
}

fn handle_http_request(
    request: IncomingHttpRequest,
    state: &mut AppState,
) -> anyhow::Result<()> {
    let path = request.path().unwrap_or_default().to_string();
    let method = request.method().unwrap();

    info!("HTTP {} {}", method, path);

    match method.as_str() {
        "GET" => {
            if path.starts_with("/p?") {
                // Proxy page request
                if let Some(url) = parse_query_param(&path, "u") {
                    if let Err(e) = handle_proxy_page(&url, state) {
                        error!("Error proxying page: {:?}", e);
                        send_response(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            None,
                            format!("Error: {}", e).as_bytes().to_vec(),
                        );
                    }
                } else {
                    send_response(StatusCode::BAD_REQUEST, None, b"Missing URL parameter".to_vec());
                }
            } else if path.starts_with("/r?") {
                // Proxy resource request
                if let Some(url) = parse_query_param(&path, "u") {
                    if let Err(e) = handle_proxy_resource(&url, state) {
                        error!("Error proxying resource: {:?}", e);
                        send_response(
                            StatusCode::INTERNAL_SERVER_ERROR,
                            None,
                            format!("Error: {}", e).as_bytes().to_vec(),
                        );
                    }
                } else {
                    send_response(StatusCode::BAD_REQUEST, None, b"Missing URL parameter".to_vec());
                }
            } else if path == "/bookmarks" || path.starts_with("/bookmarks?") {
                if let Err(e) = handle_get_bookmarks(state) {
                    error!("Error getting bookmarks: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/history" || path.starts_with("/history?") {
                if let Err(e) = handle_get_history(state) {
                    error!("Error getting history: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/settings" || path.starts_with("/settings?") {
                if let Err(e) = handle_get_settings(state) {
                    error!("Error getting settings: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            }
        }
        "POST" => {
            let body = get_blob().map(|b| b.bytes).unwrap_or_default();

            if path == "/bookmarks" || path.starts_with("/bookmarks?") {
                if let Err(e) = handle_post_bookmark(&body, state) {
                    error!("Error posting bookmark: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/history" || path.starts_with("/history?") {
                if let Err(e) = handle_post_history(&body, state) {
                    error!("Error posting history: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/spider/chat" || path.starts_with("/spider/chat?") {
                if let Err(e) = handle_spider_chat(&body) {
                    error!("Error in spider chat: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/spider/action" || path.starts_with("/spider/action?") {
                if let Err(e) = handle_spider_action(&body, state) {
                    error!("Error in spider action: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            } else if path == "/settings" || path.starts_with("/settings?") {
                if let Err(e) = handle_post_settings(&body, state) {
                    error!("Error posting settings: {:?}", e);
                    send_response(StatusCode::INTERNAL_SERVER_ERROR, None, vec![]);
                }
            }
        }
        _ => {
            send_response(StatusCode::METHOD_NOT_ALLOWED, None, vec![]);
        }
    }

    Ok(())
}

fn handle_http_server_request(
    body: &[u8],
    state: &mut AppState,
) -> anyhow::Result<()> {
    let Ok(request) = serde_json::from_slice::<HttpServerRequest>(body) else {
        info!("couldn't parse message from http-server: {body:?}");
        return Ok(());
    };

    match request {
        HttpServerRequest::Http(http_request) => {
            handle_http_request(http_request, state)?;
        }
        _ => {}
    }

    Ok(())
}

fn make_http_address(our: &Address) -> Address {
    Address::from((our.node(), "http-server", "distro", "sys"))
}

fn handle_message(
    our: &Address,
    message: &Message,
    state: &mut AppState,
) -> anyhow::Result<()> {
    if !message.is_request() {
        return Ok(());
    }

    let body = message.body();
    let source = message.source();

    if source == &make_http_address(our) {
        handle_http_server_request(body, state)?;
    }

    Ok(())
}

// ============================================================================
// MAIN
// ============================================================================

call_init!(init);
fn init(our: Address) {
    init_logging(Level::DEBUG, Level::INFO, None, None, None).unwrap();
    info!("MicroBrowser starting...");

    let mut state = AppState::new();
    let mut server = HttpServer::new(5);

    // Serve UI files at root
    server
        .serve_ui("ui", vec!["/"], HttpBindingConfig::default())
        .expect("failed to serve UI");

    info!("MicroBrowser ready!");

    loop {
        match await_message() {
            Err(send_error) => error!("got SendError: {send_error}"),
            Ok(ref message) => {
                match handle_message(&our, message, &mut state) {
                    Ok(_) => {}
                    Err(e) => error!("got error while handling message: {e:?}"),
                }
            }
        }
    }
}
