//! GAIA-TV OS — S4.2 Navigation UPnP / DLNA (`ContentDirectory:Browse`)
//! Client HTTP/SOAP LAN pur `std::net::TcpStream` et parseur XML DIDL-Lite.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlnaMediaItem {
    pub title: String,
    pub url: String,
    pub is_container: bool,
}

pub fn build_browse_soap_envelope(object_id: &str, start: usize, count: usize) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
        <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
        <s:Body><u:Browse xmlns:u=\"urn:schemas-upnp-org:service:ContentDirectory:1\">\
        <ObjectID>{}</ObjectID><BrowseFlag>BrowseDirectChildren</BrowseFlag>\
        <Filter>*</Filter><StartingIndex>{}</StartingIndex><RequestedCount>{}</RequestedCount><SortCriteria></SortCriteria>\
        </u:Browse></s:Body></s:Envelope>",
        object_id, start, count
    )
}

fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let s = xml.find(&open)? + open.len();
    let e = xml[s..].find(&close)? + s;
    Some(xml[s..e].trim().to_string())
}

pub fn unescape_didl(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

pub fn parse_didl_containers(didl_xml: &str) -> Vec<DlnaMediaItem> {
    let mut items = Vec::new();
    let mut rest = didl_xml;
    while let Some(pos) = rest.find("<container") {
        let Some(end_rel) = rest[pos..].find("</container>") else {
            break;
        };
        let block = &rest[pos..pos + end_rel + 12];
        let id = block
            .find("id=\"")
            .and_then(|i| {
                let a = &block[i + 4..];
                a.find('"').map(|e| a[..e].to_string())
            })
            .unwrap_or_default();
        let title = extract_tag(block, "dc:title").unwrap_or_else(|| "Dossier".to_string());
        if !id.is_empty() {
            items.push(DlnaMediaItem {
                title,
                url: id,
                is_container: true,
            });
        }
        rest = &rest[pos + end_rel + 12..];
        if items.len() >= 32 {
            break;
        }
    }
    items
}

pub fn parse_didl_items(didl_xml: &str) -> Vec<DlnaMediaItem> {
    let mut items = Vec::new();
    let mut rest = didl_xml;
    while let Some(pos) = rest.find("<item") {
        let block_start = pos;
        let Some(end_rel) = rest[block_start..].find("</item>") else {
            break;
        };
        let block = &rest[block_start..block_start + end_rel + 7];
        let title = extract_tag(block, "dc:title").unwrap_or_else(|| "Media".to_string());
        if let Some(res_pos) = block.find("<res") {
            if let Some(gt) = block[res_pos..].find('>') {
                let after = &block[res_pos + gt + 1..];
                if let Some(end_res) = after.find("</res>") {
                    let url = after[..end_res].trim().to_string();
                    if !url.is_empty() {
                        items.push(DlnaMediaItem {
                            title,
                            url,
                            is_container: false,
                        });
                    }
                }
            }
        }
        rest = &rest[block_start + end_rel + 7..];
        if items.len() >= 64 {
            break;
        }
    }
    items
}

fn parse_http_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("http://")?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()?),
        None => (host_port.to_string(), 80),
    };
    Some((host, port, path.to_string()))
}

pub fn extract_control_url(desc_xml: &str, desc_url: &str) -> Option<String> {
    let cd_pos = desc_xml.find("ContentDirectory")?;
    let after = &desc_xml[cd_pos..];
    let ctrl = extract_tag(after, "controlURL")?;
    if ctrl.starts_with("http://") {
        return Some(ctrl);
    }
    let (host, port, _) = parse_http_url(desc_url)?;
    let slash = if ctrl.starts_with('/') { "" } else { "/" };
    Some(format!("http://{}:{}{}{}", host, port, slash, ctrl))
}

fn http_lan_request(url: &str, method: &str, headers: &[(&str, &str)], body: &str) -> Result<String, String> {
    let (host, port, path) = parse_http_url(url).ok_or_else(|| "URL http:// LAN invalide".to_string())?;
    let addr = format!("{}:{}", host, port);
    let mut sock = TcpStream::connect(&addr).map_err(|e| format!("TCP connect: {}", e))?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(2500)));
    let _ = sock.set_write_timeout(Some(Duration::from_millis(2500)));

    let mut req = format!(
        "{} {} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n",
        method, path, host, port
    );
    for (k, v) in headers {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    if !body.is_empty() {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    req.push_str(body);
    sock.write_all(req.as_bytes()).map_err(|e| format!("TCP write: {}", e))?;

    let mut raw = Vec::new();
    let _ = sock.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw).to_string();
    let body_start = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
    Ok(text[body_start..].to_string())
}

pub fn browse_lan_http(desc_url: &str, object_id: &str) -> Result<Vec<DlnaMediaItem>, String> {
    let desc_xml = http_lan_request(desc_url, "GET", &[], "")?;
    let ctrl_url = extract_control_url(&desc_xml, desc_url)
        .ok_or_else(|| "ContentDirectory controlURL introuvable".to_string())?;
    let soap = build_browse_soap_envelope(object_id, 0, 50);
    let resp = http_lan_request(
        &ctrl_url,
        "POST",
        &[
            ("Content-Type", "text/xml; charset=\"utf-8\""),
            ("SOAPACTION", "\"urn:schemas-upnp-org:service:ContentDirectory:1#Browse\""),
        ],
        &soap,
    )?;
    let didl_raw = extract_tag(&resp, "Result").unwrap_or(resp);
    let didl = unescape_didl(&didl_raw);
    let mut out = parse_didl_containers(&didl);
    out.extend(parse_didl_items(&didl));
    Ok(out)
}

pub fn items_json(items: &[DlnaMediaItem]) -> String {
    let mut out = String::from("{\"items\":[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"title\":\"{}\",\"url\":\"{}\",\"is_container\":{}}}",
            it.title.replace('"', "'"),
            it.url.replace('"', "'"),
            it.is_container
        ));
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_didl_extracts_containers_and_items() {
        let sample = "<DIDL-Lite><container id=\"0$1\"><dc:title>Films</dc:title></container><item id=\"1\"><dc:title>Film Demo</dc:title><res protocolInfo=\"http-get:*:video/mp4:*\">http://192.168.1.10:8096/v.mp4</res></item></DIDL-Lite>";
        let containers = parse_didl_containers(sample);
        assert_eq!(containers.len(), 1);
        assert!(containers[0].is_container);
        assert_eq!(containers[0].url, "0$1");
        let items = parse_didl_items(sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Film Demo");
    }

    #[test]
    fn extract_control_url_resolves_relative_path() {
        let desc = "<service><serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType><controlURL>/ContentDirectory/control</controlURL></service>";
        let u = extract_control_url(desc, "http://192.168.2.1:9000/dev0/desc.xml").unwrap();
        assert_eq!(u, "http://192.168.2.1:9000/ContentDirectory/control");
    }
}
