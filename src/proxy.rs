use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use axum::body::Body;
use axum::extract::Query;
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use reqwest::Client;
use serde::Deserialize;
use url::Url;

const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_REDIRECTS: usize = 6;
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36";

#[derive(Deserialize)]
pub struct ProxyParams {
    pub url: String,
    #[serde(default)]
    pub theme: Option<String>,
}

pub fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(8))
            .user_agent(USER_AGENT)
            .build()
            .expect("failed to build http client")
    })
}

/// Rejects loopback, private, link-local and other non-routable targets so the
/// proxy cannot be used to reach services inside the cluster.
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public_v4(v4);
            }
            let seg = v6.segments();
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80)
        }
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let oct = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || ip.is_unspecified()
        || (oct[0] == 100 && (64..128).contains(&oct[1]))
        || (oct[0] == 198 && (18..20).contains(&oct[1]))
        || oct[0] == 0)
}

async fn validate(target: &Url) -> Result<(), String> {
    match target.scheme() {
        "http" | "https" => {}
        other => {
            return Err(format!(
                "Skema \"{other}\" tidak didukung. Gunakan http atau https."
            ))
        }
    }
    if !target.username().is_empty() || target.password().is_some() {
        return Err("URL yang memuat kredensial tidak diizinkan.".to_string());
    }
    let host = target
        .host_str()
        .ok_or_else(|| "URL tidak memiliki host.".to_string())?;
    let lower = host.to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
        || lower.ends_with(".home.arpa")
    {
        return Err("Alamat lokal diblokir oleh pengaman proxy.".to_string());
    }
    let port = target
        .port_or_known_default()
        .ok_or_else(|| "Port tidak dapat ditentukan.".to_string())?;
    let addrs = tokio::net::lookup_host((host, port))
        .await
        .map_err(|e| format!("DNS gagal untuk {host}: {e}"))?
        .collect::<Vec<_>>();
    if addrs.is_empty() {
        return Err(format!("Host {host} tidak dapat di-resolve."));
    }
    for addr in addrs {
        if !is_public(addr.ip()) {
            return Err(format!(
                "Alamat jaringan internal diblokir ({}).",
                addr.ip()
            ));
        }
    }
    Ok(())
}

async fn fetch_following(url: &Url) -> Result<(Url, reqwest::Response), String> {
    let mut current = url.clone();
    for _ in 0..MAX_REDIRECTS {
        validate(&current).await?;
        let resp = client()
            .get(current.as_str())
            .header(
                header::ACCEPT,
                "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8",
            )
            .header(header::ACCEPT_LANGUAGE, "id,en-US;q=0.9,en;q=0.8")
            .send()
            .await
            .map_err(|e| {
                format!(
                    "Tidak dapat menghubungi {}: {e}",
                    current.host_str().unwrap_or("host")
                )
            })?;

        if resp.status().is_redirection() {
            if let Some(location) = resp
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
            {
                current = current
                    .join(location)
                    .map_err(|e| format!("Redirect tidak valid: {e}"))?;
                continue;
            }
        }
        return Ok((current, resp));
    }
    Err("Terlalu banyak redirect.".to_string())
}

async fn read_capped(mut resp: reqwest::Response, cap: usize) -> Result<Vec<u8>, String> {
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Gagal membaca respons: {e}"))?
    {
        if buf.len() + chunk.len() > cap {
            buf.extend_from_slice(&chunk[..cap.saturating_sub(buf.len())]);
            break;
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

fn header_str(resp: &reqwest::Response, name: header::HeaderName) -> Option<String> {
    resp.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
}

fn is_html(content_type: &str) -> bool {
    let ct = content_type.to_ascii_lowercase();
    ct.contains("text/html") || ct.contains("application/xhtml")
}

pub async fn page(Query(params): Query<ProxyParams>) -> Response {
    let dark = params.theme.as_deref() == Some("ink");
    let target = match Url::parse(&params.url) {
        Ok(u) => u,
        Err(e) => return error_page("Alamat tidak valid", &e.to_string(), &params.url, dark),
    };

    let (final_url, resp) = match fetch_following(&target).await {
        Ok(v) => v,
        Err(e) => return error_page("Halaman tidak dapat dimuat", &e, target.as_str(), dark),
    };

    let status = StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let content_type =
        header_str(&resp, header::CONTENT_TYPE).unwrap_or_else(|| "text/html".to_string());

    let body = match read_capped(resp, MAX_BODY).await {
        Ok(b) => b,
        Err(e) => return error_page("Gagal membaca halaman", &e, final_url.as_str(), dark),
    };

    if is_html(&content_type) {
        let html = String::from_utf8_lossy(&body);
        let out = rewrite_html(&html, &final_url);
        build(StatusCode::OK, "text/html; charset=utf-8", Body::from(out))
    } else {
        build(status, &content_type, Body::from(body))
    }
}

fn build(status: StatusCode, content_type: &str, body: Body) -> Response {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn rewrite_html(html: &str, base: &Url) -> String {
    let csp = regex_lite::Regex::new(
        r#"(?is)<meta[^>]+http-equiv\s*=\s*["']?content-security-policy["']?[^>]*>"#,
    )
    .expect("valid regex");
    let base_tag = regex_lite::Regex::new(r#"(?is)<base\b[^>]*>"#).expect("valid regex");

    let cleaned = csp.replace_all(html, "").to_string();
    let cleaned = base_tag.replace_all(&cleaned, "").to_string();

    let injection = format!(
        r#"<base href="{base}">
<meta name="rush-base" content="{base}">
<style>html{{-webkit-text-size-adjust:100%}}::-webkit-scrollbar{{width:12px;height:12px}}::-webkit-scrollbar-thumb{{background:rgba(120,120,120,.45);border-radius:8px}}::-webkit-scrollbar-track{{background:transparent}}</style>
<script>{shim}</script>"#,
        base = html_escape(base.as_str()),
        shim = SHIM
    );

    match find_tag_end(&cleaned, "head") {
        Some((_, end)) => {
            let mut out = String::with_capacity(cleaned.len() + injection.len());
            out.push_str(&cleaned[..end]);
            out.push_str(&injection);
            out.push_str(&cleaned[end..]);
            out
        }
        None => format!("{injection}{cleaned}"),
    }
}

/// Returns (start, end) of the opening `<head ...>` tag, `end` is exclusive.
fn find_tag_end(html: &str, tag: &str) -> Option<(usize, usize)> {
    let lower = html.to_ascii_lowercase();
    let needle = format!("<{tag}");
    let start = lower.find(&needle)?;
    let rest = &lower[start..];
    let end_rel = rest.find('>')?;
    Some((start, start + end_rel + 1))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const SHIM: &str = r#"
(function () {
  if (window.__rushShim) return;
  window.__rushShim = true;
  var host = window.parent;
  function send(payload) {
    try { host.postMessage(Object.assign({ __rush: true }, payload), '*'); } catch (e) {}
  }
  function absolute(href) {
    try { return new URL(href, document.baseURI).href; } catch (e) { return null; }
  }
  function closestAnchor(node) {
    while (node && node.nodeType !== 1) node = node.parentNode;
    return node && node.closest ? node.closest('a[href]') : null;
  }
  document.addEventListener('click', function (ev) {
    var anchor = closestAnchor(ev.target);
    if (!anchor) return;
    var href = anchor.getAttribute('href');
    if (!href || href.charAt(0) === '#') return;
    if (/^javascript:/i.test(href)) return;
    ev.preventDefault();
    ev.stopPropagation();
    if (/^(mailto|tel|sms|magnet|ftp):/i.test(href)) { send({ type: 'external', url: href }); return; }
    var url = absolute(href);
    if (!url) return;
    var newTab = anchor.target === '_blank' || ev.ctrlKey || ev.metaKey || ev.button === 1;
    send({ type: 'navigate', url: url, newTab: !!newTab });
  }, true);
  document.addEventListener('auxclick', function (ev) {
    if (ev.button !== 1) return;
    var anchor = closestAnchor(ev.target);
    if (!anchor) return;
    var url = absolute(anchor.getAttribute('href'));
    if (url) { ev.preventDefault(); send({ type: 'navigate', url: url, newTab: true }); }
  }, true);
  document.addEventListener('submit', function (ev) {
    var form = ev.target;
    if (!form || form.tagName !== 'FORM') return;
    var method = (form.getAttribute('method') || 'get').toLowerCase();
    if (method !== 'get') return;
    var action = form.getAttribute('action') || document.baseURI;
    var url = absolute(action);
    if (!url) return;
    var params = new URLSearchParams();
    new FormData(form).forEach(function (value, key) {
      if (typeof value === 'string') params.append(key, value);
    });
    ev.preventDefault();
    var target = new URL(url);
    target.search = params.toString();
    send({ type: 'navigate', url: target.href, newTab: false });
  }, true);
  var nativeOpen = window.open;
  window.open = function (url) {
    var abs = url ? absolute(String(url)) : null;
    if (abs) { send({ type: 'navigate', url: abs, newTab: true }); return null; }
    return nativeOpen.apply(window, arguments);
  };
  window.addEventListener('keydown', function (ev) {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'l') {
      ev.preventDefault();
      send({ type: 'focus-omnibox' });
    }
  });
  send({ type: 'ready' });
})();
"#;

pub fn error_page(title: &str, detail: &str, url: &str, dark: bool) -> Response {
    let palette = if dark {
        "body{background:#12140f;color:#ece5d3}.card{background:#171a14;border-color:#ece5d3;box-shadow:10px 10px 0 #2b2f34}code{background:#1f2327}"
    } else {
        ""
    };
    let body = format!(
        r#"<!doctype html>
<html lang="id"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<style>
  html,body {{ height:100%; margin:0; }}
  body {{
    display:grid; place-items:center; padding:48px 24px; background:#f4f0e6; color:#171512;
    font-family: ui-monospace, "SFMono-Regular", Menlo, monospace;
  }}
  .card {{ max-width:580px; width:100%; border:1px solid #171512; background:#faf7ef; padding:36px 32px; box-shadow:10px 10px 0 #171512; }}
  .kicker {{ font-size:11px; letter-spacing:.24em; text-transform:uppercase; color:#b0401c; }}
  h1 {{ font-family: Georgia, "Times New Roman", serif; font-size:30px; line-height:1.15; margin:14px 0 10px; }}
  p {{ font-size:13px; line-height:1.7; margin:0 0 14px; }}
  code {{ display:block; padding:12px 14px; background:#efe9db; border-left:3px solid #b0401c; font-size:12px; word-break:break-all; }}
  {palette}
</style></head>
<body><div class="card">
  <div class="kicker">Rush · kesalahan jaringan</div>
  <h1>{title}</h1>
  <p>{detail}</p>
  <code>{url}</code>
</div></body></html>"#,
        title = html_escape(title),
        detail = html_escape(detail),
        url = html_escape(url),
        palette = palette
    );
    build(
        StatusCode::BAD_GATEWAY,
        "text/html; charset=utf-8",
        Body::from(body),
    )
}

#[derive(Deserialize)]
pub struct FaviconParams {
    pub url: String,
}

fn favicon_cache() -> &'static Mutex<HashMap<String, (Vec<u8>, String)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Vec<u8>, String)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub async fn favicon(Query(params): Query<FaviconParams>) -> Response {
    if let Some((bytes, ctype)) = favicon_cache().lock().unwrap().get(&params.url).cloned() {
        return build(StatusCode::OK, &ctype, Body::from(bytes));
    }

    let target = match Url::parse(&params.url) {
        Ok(u) => u,
        Err(_) => {
            return build(
                StatusCode::NOT_FOUND,
                "text/plain",
                Body::from("no favicon"),
            )
        }
    };

    let mut candidates = vec![target.clone()];
    if let Some(host) = target.host_str() {
        if target.path() != "/favicon.ico" {
            if let Ok(u) = Url::parse(&format!("{}://{host}/favicon.ico", target.scheme())) {
                candidates.push(u);
            }
        }
    }

    for candidate in candidates {
        if validate(&candidate).await.is_err() {
            continue;
        }
        let Ok(resp) = client().get(candidate.as_str()).send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let ctype = header_str(&resp, header::CONTENT_TYPE).unwrap_or_else(|| "image/x-icon".into());
        if !ctype.to_ascii_lowercase().starts_with("image/") {
            continue;
        }
        let Ok(bytes) = read_capped(resp, 512 * 1024).await else {
            continue;
        };
        if bytes.is_empty() {
            continue;
        }
        let mut cache = favicon_cache().lock().unwrap();
        if cache.len() > 256 {
            cache.clear();
        }
        cache.insert(params.url.clone(), (bytes.clone(), ctype.clone()));
        return build(StatusCode::OK, &ctype, Body::from(bytes));
    }
    build(
        StatusCode::NOT_FOUND,
        "text/plain",
        Body::from("no favicon"),
    )
}
