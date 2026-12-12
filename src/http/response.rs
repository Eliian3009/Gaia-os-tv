//! GAIA-TV OS — Constructeur de réponses HTTP/1.1 centralisé (`src/http/response.rs`, Lot 9.3).
//! `Access-Control-Allow-Origin: *` est désactivé par défaut et réservé explicitement
//! aux routes publiques en lecture seule (`json_public_ro` / `.with_public_cors()`).

use std::io::{self, Write};

#[derive(Clone, Debug)]
pub struct Response {
    pub status: &'static str,
    pub content_type: String,
    pub extra_headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub public_cors: bool,
}

impl Response {
    pub fn json(status: &'static str, json_body: impl Into<String>) -> Self {
        let s = json_body.into();
        Self {
            status,
            content_type: "application/json; charset=utf-8".to_string(),
            extra_headers: Vec::new(),
            body: s.into_bytes(),
            public_cors: false,
        }
    }

    pub fn json_ok(json_body: impl Into<String>) -> Self {
        Self::json("200 OK", json_body)
    }

    /// JSON 200 OK avec `Access-Control-Allow-Origin: *` (uniquement pour les routes publiques lecture seule).
    pub fn json_public_ro(json_body: impl Into<String>) -> Self {
        Self::json("200 OK", json_body).with_public_cors()
    }

    pub fn html(html_body: impl Into<String>) -> Self {
        let s = html_body.into();
        Self {
            status: "200 OK",
            content_type: "text/html; charset=utf-8".to_string(),
            extra_headers: Vec::new(),
            body: s.into_bytes(),
            public_cors: false,
        }
    }

    pub fn binary(status: &'static str, content_type: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            status,
            content_type: content_type.into(),
            extra_headers: Vec::new(),
            body: bytes,
            public_cors: false,
        }
    }

    pub fn with_public_cors(mut self) -> Self {
        self.public_cors = true;
        self
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.extra_headers.push((name.into(), value.into()));
        self
    }

    pub fn header_bytes(&self) -> Vec<u8> {
        let mut hdr = String::with_capacity(256);
        hdr.push_str("HTTP/1.1 ");
        hdr.push_str(self.status);
        hdr.push_str("\r\nContent-Type: ");
        hdr.push_str(&self.content_type);
        hdr.push_str("\r\n");
        if self.public_cors {
            hdr.push_str("Access-Control-Allow-Origin: *\r\n");
        }
        for (k, v) in &self.extra_headers {
            hdr.push_str(k);
            hdr.push_str(": ");
            hdr.push_str(v);
            hdr.push_str("\r\n");
        }
        hdr.push_str(&format!(
            "Content-Length: {}\r\nConnection: close\r\n\r\n",
            self.body.len()
        ));
        hdr.into_bytes()
    }

    pub fn write_to(&self, w: &mut impl Write) -> io::Result<()> {
        let hdr = self.header_bytes();
        w.write_all(&hdr)?;
        if !self.body.is_empty() {
            w.write_all(&self.body)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutating_response_omits_wildcard_cors_while_public_ro_includes_it() {
        let priv_resp = Response::json_ok("{\"ok\":true}");
        let priv_hdr = String::from_utf8(priv_resp.header_bytes()).unwrap();
        assert!(!priv_hdr.contains("Access-Control-Allow-Origin"));

        let pub_resp = Response::json_public_ro("{\"status\":\"OK\"}");
        let pub_hdr = String::from_utf8(pub_resp.header_bytes()).unwrap();
        assert!(pub_hdr.contains("Access-Control-Allow-Origin: *"));
    }
}
