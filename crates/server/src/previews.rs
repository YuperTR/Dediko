//! Bağlantı önizlemeleri. Sayfayı sunucu açar; mesajı okuyanların IP adresi
//! karşı siteye gitmez. Kullanıcı istediği adresi yazabildiği için yerel ağa
//! (127.0.0.1, 192.168.x.x, ...) bağlanmak her adımda engellenir.

use std::{
    net::{IpAddr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use reqwest::{
    Client, Response, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    header::CONTENT_TYPE,
    redirect,
};
use shared::{LinkPreview, Message, PREVIEWS_PER_MESSAGE, ServerEvent, markdown};
use uuid::Uuid;

use crate::{
    AppState,
    error::AppResult,
    routes::{load_one, place_for_user},
    uploads,
};

const PAGE_MAX: usize = 512 * 1024;
const IMAGE_MAX: usize = 3 * 1024 * 1024;

/// İnternette herkesin ulaşabildiği bir adres mi?
fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.is_multicast()
                || o[0] == 0
                || o[0] >= 240
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (18..20).contains(&o[1])))
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_public(v4.into());
            }
            // Sadece genel adres aralığı (2000::/3); içine IPv4 gömebilen 6to4 ve Teredo hariç.
            let s = v6.segments();
            v6 != Ipv6Addr::LOCALHOST && s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0xdb8))
        }
    }
}

/// Adreste ad yerine doğrudan IP yazılıysa DNS'e sorulmaz; burada denetlenir.
fn is_allowed(url: &Url) -> bool {
    let host_ok = match url.host_str() {
        None => false,
        Some(h) => h.trim_matches(['[', ']']).parse::<IpAddr>().map_or(true, is_public),
    };
    matches!(url.scheme(), "http" | "https") && host_ok && matches!(url.port_or_known_default(), Some(80 | 443))
}

/// Sadece herkese açık adresleri döndüren DNS. Bağlantı da bu adreslere kurulur;
/// "önce açık, sonra yerel adres" numarası bu yüzden işlemez.
struct PublicDns;

impl Resolve for PublicDns {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| is_public(a.ip())).collect();
            if found.is_empty() {
                return Err("herkese açık bir adres değil".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

pub fn client() -> anyhow::Result<Client> {
    let redirects = redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > 4 || !is_allowed(attempt.url()) { attempt.stop() } else { attempt.follow() }
    });
    Ok(Client::builder()
        .dns_resolver(std::sync::Arc::new(PublicDns))
        // Ortamdaki vekil sunucu ayarı, yukarıdaki denetimi atlatabilirdi.
        .no_proxy()
        .redirect(redirects)
        .timeout(Duration::from_secs(8))
        .user_agent("Mozilla/5.0 (compatible; DedikoPreview/1.0)")
        .build()?)
}

async fn get(web: &Client, url: Url) -> Option<Response> {
    if !is_allowed(&url) {
        return None;
    }
    let res = web.get(url).send().await.ok()?;
    res.status().is_success().then_some(res)
}

/// Gövdenin en fazla `max` baytını okur. `exact`: daha uzunsa vazgeç.
async fn read(mut res: Response, max: usize, exact: bool) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        out.extend_from_slice(&chunk);
        if out.len() > max {
            if exact {
                return None;
            }
            out.truncate(max);
            break;
        }
    }
    Some(out)
}

fn content_type(res: &Response) -> String {
    let v = res.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    v.split(';').next().unwrap_or_default().trim().to_ascii_lowercase()
}

async fn fetch(state: &AppState, url: &str) -> Option<LinkPreview> {
    let res = get(&state.web, Url::parse(url).ok()?).await?;
    if content_type(&res) != "text/html" {
        return None;
    }
    let base = res.url().clone();
    let page = parse_page(&String::from_utf8_lossy(&read(res, PAGE_MAX, false).await?));
    let title = page.title?;
    let image_url = match page.image.and_then(|i| base.join(&i).ok()) {
        Some(image) => save_image(state, image).await,
        None => None,
    };
    Some(LinkPreview { url: url.to_string(), title, description: page.description, site_name: page.site_name, image_url })
}

async fn save_image(state: &AppState, url: Url) -> Option<String> {
    let res = get(&state.web, url).await?;
    let kind = content_type(&res);
    let data = read(res, IMAGE_MAX, true).await?;
    let ext = uploads::image_extension(&kind, &data)?;
    let dir = state.config.upload_dir.join("previews");
    let name = format!("{}.{ext}", Uuid::new_v4());
    tokio::fs::create_dir_all(&dir).await.ok()?;
    tokio::fs::write(dir.join(&name), data).await.ok()?;
    Some(format!("/uploads/previews/{name}"))
}

/// Mesajın önizlemelerini (resimleriyle) siler.
pub async fn clear(state: &AppState, message_id: Uuid) -> sqlx::Result<bool> {
    let old: Vec<Option<String>> = sqlx::query_scalar("DELETE FROM link_previews WHERE message_id = $1 RETURNING image_url")
        .bind(message_id)
        .fetch_all(&state.db)
        .await?;
    for url in &old {
        uploads::remove(state, url.as_deref()).await;
    }
    Ok(!old.is_empty())
}

/// Mesaj beklemesin diye ayrı görevde; bitince `MessageUpdated` ile herkese gider.
pub fn fetch_in_background(state: &AppState, message: &Message) {
    let (state, message) = (state.clone(), message.clone());
    tokio::spawn(async move {
        if let Err(e) = refresh(&state, &message).await {
            tracing::warn!("önizleme alınamadı: {}", e.message);
        }
    });
}

async fn refresh(state: &AppState, message: &Message) -> AppResult<()> {
    let mut changed = clear(state, message.id).await?;
    let links = markdown::links(&message.content);
    let found = futures::future::join_all(links.iter().take(PREVIEWS_PER_MESSAGE).map(|l| fetch(state, l))).await;
    for (i, p) in found.into_iter().flatten().enumerate() {
        // Bu arada mesaj silindiyse ya da düzenlendiyse ekleme.
        let added = sqlx::query(
            "INSERT INTO link_previews (message_id, position, url, title, description, site_name, image_url)
             SELECT id, $2, $3, $4, $5, $6, $7 FROM messages WHERE id = $1 AND deleted_at IS NULL AND content = $8
             ON CONFLICT DO NOTHING",
        )
        .bind(message.id)
        .bind(i as i32)
        .bind(&p.url)
        .bind(&p.title)
        .bind(&p.description)
        .bind(&p.site_name)
        .bind(&p.image_url)
        .bind(&message.content)
        .execute(&state.db)
        .await?;
        if added.rows_affected() == 0 {
            uploads::remove(state, p.image_url.as_deref()).await;
        } else {
            changed = true;
        }
    }
    if changed {
        let place = place_for_user(state, message.channel_id, message.author.id).await?;
        place.broadcast(state, &ServerEvent::MessageUpdated(load_one(state, message.id).await?)).await;
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq)]
struct Page {
    title: Option<String>,
    description: Option<String>,
    site_name: Option<String>,
    image: Option<String>,
}

/// Sayfanın başındaki `<title>` ve `<meta>` etiketlerini okur. Tam bir HTML
/// ayrıştırıcı değil; tanımadığını atlar.
fn parse_page(html: &str) -> Page {
    // Aramalar için; `to_ascii_lowercase` bayt konumlarını değiştirmez.
    let lower = html.to_ascii_lowercase();
    let mut meta: Vec<(String, String)> = Vec::new();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<meta").map(|i| from + i + 5) {
        let (attrs, end) = attributes(html, start);
        from = end;
        let get = |n: &str| attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        if let (Some(key), Some(value)) = (get("property").or_else(|| get("name")), get("content")) {
            meta.push((key.to_ascii_lowercase(), value));
        }
    }
    let pick = |names: &[&str], max: usize| {
        names.iter().find_map(|n| meta.iter().find(|(k, _)| k == n).and_then(|(_, v)| clean(v, max)))
    };
    let title_tag = lower.find("<title").and_then(|i| {
        let open = i + lower[i..].find('>')? + 1;
        let close = open + lower[open..].find("</title")?;
        clean(&html[open..close], 200)
    });
    Page {
        title: pick(&["og:title", "twitter:title"], 200).or(title_tag),
        description: pick(&["og:description", "twitter:description", "description"], 300),
        site_name: pick(&["og:site_name"], 80),
        image: pick(&["og:image:secure_url", "og:image", "og:image:url", "twitter:image"], 2000),
    }
}

/// Etiketin özelliklerini okur; etiketin bittiği yeri de döndürür.
fn attributes(html: &str, start: usize) -> (Vec<(String, String)>, usize) {
    let mut out = Vec::new();
    let bytes = html.as_bytes();
    let mut i = start;
    loop {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            return (out, i);
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = html[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if bytes.get(i) != Some(&b'=') {
            // Değersiz özellik. Ad da boşsa takılıp kalma.
            if i == name_start {
                i += 1;
                while i < bytes.len() && !html.is_char_boundary(i) {
                    i += 1;
                }
            }
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let (value_start, value_end);
        match bytes.get(i) {
            Some(&q @ (b'"' | b'\'')) => {
                value_start = i + 1;
                value_end = html[value_start..].find(q as char).map_or(bytes.len(), |n| value_start + n);
                i = (value_end + 1).min(bytes.len());
            }
            _ => {
                value_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                value_end = i;
            }
        }
        out.push((name, html[value_start..value_end].to_string()));
    }
}

/// Karakter kodlarını çözer, boşlukları sadeleştirir ve kısaltır. Boşsa `None`.
fn clean(s: &str, max: usize) -> Option<String> {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let decoded = rest.find(';').filter(|end| *end <= 10).and_then(|end| {
            let c = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                e => {
                    let n = e.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end + 1))
        });
        let (c, len) = decoded.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[len..];
    }
    out.push_str(rest);
    let text: String = out.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
    match text.char_indices().nth(max) {
        Some((i, _)) => Some(format!("{}…", text[..i].trim_end())),
        None => (!text.is_empty()).then_some(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages() {
        let p = parse_page(
            r#"<html><head><TITLE>Yedek başlık</TITLE>
            <meta charset="utf-8"><meta property="og:title" content="Rust &amp; Türkçe &#39;ı&#x27;">
            <meta content='Kısa
              açıklama' name=description /><meta property=og:image content=/resim.png></head>"#,
        );
        assert_eq!(p.title.as_deref(), Some("Rust & Türkçe 'ı'"));
        assert_eq!(p.description.as_deref(), Some("Kısa açıklama"));
        assert_eq!(p.image.as_deref(), Some("/resim.png"));
        assert_eq!(parse_page("<title>Sadece başlık</title>").title.as_deref(), Some("Sadece başlık"));
    }

    #[test]
    fn broken_pages() {
        for s in ["", "<meta", "<meta ===", "<meta content=\"açık", "<title>kapanmamış", "<meta ş= é>", "<meta name='x' content='&#xFFFFFFFF;&;&uzunbirşey'>"] {
            parse_page(s);
        }
        assert_eq!(clean("a && b &bilinmeyen; c", 50).as_deref(), Some("a && b &bilinmeyen; c"));
        assert_eq!(clean(&"ş".repeat(20), 5).as_deref(), Some("şşşşş…"));
    }

    #[test]
    fn only_public_addresses() {
        for ip in ["127.0.0.1", "10.0.0.5", "192.168.1.1", "172.16.0.1", "169.254.169.254", "0.0.0.0", "100.64.0.1", "::1", "fe80::1", "fd00::1", "::ffff:127.0.0.1", "64:ff9b::7f00:1", "2002:7f00:1::"] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["1.1.1.1", "93.184.216.34", "2606:4700::1111"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for url in ["http://localhost:3000/", "http://127.0.0.1/", "http://[::1]/", "http://2130706433/", "http://0x7f.1/", "ftp://ornek.com/", "http://ornek.com:5432/"] {
            assert!(!is_allowed(&Url::parse(url).unwrap()), "{url}");
        }
        assert!(is_allowed(&Url::parse("https://ornek.com/a").unwrap()));
    }
}
