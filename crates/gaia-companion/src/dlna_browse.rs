//! GAIA-TV OS — S4.2 Navigation UPnP / DLNA (`ContentDirectory:Browse`)
//! Construction de requêtes SOAP légères et extraction XML sans allocateur lourd.

#![allow(dead_code)]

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_didl_extracts_titles_and_urls() {
        let sample = "<DIDL-Lite><item id=\"1\"><dc:title>Film Demo</dc:title><res protocolInfo=\"http-get:*:video/mp4:*\">http://192.168.1.10:8096/v.mp4</res></item></DIDL-Lite>";
        let items = parse_didl_items(sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Film Demo");
        assert_eq!(items[0].url, "http://192.168.1.10:8096/v.mp4");
    }
}
