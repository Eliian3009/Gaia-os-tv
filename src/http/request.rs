//! GAIA-TV OS — Parsing HTTP/1.1 typé orienté octets (`src/http/request.rs`, Lot 9.1).
//! - Parse strictement la ligne de requête (`METHOD SP TARGET SP HTTP/1.x`) et les en-têtes ASCII.
//! - Ne passe JAMAIS le corps binaire par `std::str::from_utf8`.
//! - Lit le corps en boucle selon `Content-Length` avec plafond configurable par route.

use std::borrow::Cow;
use std::io::{Read, Write};

pub const MAX_HEADER_BYTES: usize = 16 * 1024;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
    Options,
    Other,
}

impl Method {
    pub fn from_token(tok: &str) -> Self {
        if tok.eq_ignore_ascii_case("GET") {
            Self::Get
        } else if tok.eq_ignore_ascii_case("POST") {
            Self::Post
        } else if tok.eq_ignore_ascii_case("OPTIONS") {
            Self::Options
        } else {
            Self::Other
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Options => "OPTIONS",
            Self::Other => "OTHER",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Request {
    pub method: Method,
    pub raw_method: String,
    pub path: String,
    pub query: String,
    /// Clés normalisées en minuscules ASCII.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Mode de lecture du corps après parsing des en-têtes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BodyReadPolicy {
    /// Ne lit aucun octet supplémentaire au-delà de l'amorce déjà reçue avec les en-têtes
    /// (utilisé pour `GET` ou pour le streaming direct vers fichier sur `POST /api/upload`).
    StreamOrEmpty,
    /// Lit jusqu'à `Content-Length.min(max_bytes)` en boucle dans `req.body`.
    Buffered(usize),
}

impl Request {
    /// Parse uniquement la section en-têtes d'un tampon contenant `\r\n\r\n`.
    /// Retourne `(Request_sans_corps, index_debut_corps)`.
    pub fn parse_head(buf: &[u8]) -> Option<(Self, usize)> {
        let hdr_end = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map(|p| p + 4)?;
        if hdr_end > MAX_HEADER_BYTES {
            return None;
        }
        let head_str = std::str::from_utf8(&buf[..hdr_end - 4]).ok()?;
        let mut lines = head_str.split("\r\n");
        let req_line = lines.next()?.trim();
        if req_line.is_empty() {
            return None;
        }
        let mut parts = req_line.split_whitespace();
        let method_tok = parts.next()?;
        let target = parts.next()?;
        let _version = parts.next()?;

        let (raw_path, raw_query) = match target.split_once('?') {
            Some((p, q)) => (p, q),
            None => (target, ""),
        };
        if !raw_path.starts_with('/') {
            return None;
        }
        // Normalise un éventuel slash final (hors "/")
        let norm_path = if raw_path.len() > 1 {
            raw_path.trim_end_matches('/').to_string()
        } else {
            "/".to_string()
        };

        let mut headers = Vec::with_capacity(12);
        for line in lines {
            if line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
            }
        }

        Some((
            Self {
                method: Method::from_token(method_tok),
                raw_method: method_tok.to_ascii_uppercase(),
                path: norm_path,
                query: raw_query.to_string(),
                headers,
                body: Vec::new(),
            },
            hdr_end,
        ))
    }

    /// Lit une requête complète depuis un flux `Read + Write` (gère les paquets TCP fragmentés
    /// et `Expect: 100-continue` avant lecture du corps).
    pub fn read_from_stream<S, F>(stream: &mut S, policy_for: F) -> Option<Self>
    where
        S: Read + Write,
        F: FnOnce(Method, &str) -> BodyReadPolicy,
    {
        let mut raw = Vec::with_capacity(4096);
        let mut tmp = [0u8; 4096];
        let hdr_end = loop {
            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
            if raw.len() >= MAX_HEADER_BYTES {
                return None;
            }
            match stream.read(&mut tmp) {
                Ok(0) | Err(_) => return None,
                Ok(k) => raw.extend_from_slice(&tmp[..k]),
            }
        };

        let (mut req, _) = Self::parse_head(&raw[..hdr_end])?;
        let policy = policy_for(req.method, &req.path);
        let initial_body = &raw[hdr_end..];

        match policy {
            BodyReadPolicy::StreamOrEmpty => {
                if !initial_body.is_empty() {
                    req.body.extend_from_slice(initial_body);
                }
            }
            BodyReadPolicy::Buffered(max_bytes) => {
                let target_len = req.content_length().min(max_bytes);
                if target_len > 0 {
                    let take_now = initial_body.len().min(target_len);
                    req.body.reserve(target_len);
                    req.body.extend_from_slice(&initial_body[..take_now]);

                    if req.body.len() < target_len && req.expects_100_continue() {
                        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                    }

                    let mut chunk = [0u8; 16 * 1024];
                    while req.body.len() < target_len {
                        let remain = target_len - req.body.len();
                        let to_read = remain.min(chunk.len());
                        match stream.read(&mut chunk[..to_read]) {
                            Ok(0) | Err(_) => break,
                            Ok(k) => req.body.extend_from_slice(&chunk[..k]),
                        }
                    }
                }
            }
        }
        Some(req)
    }

    #[inline]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    #[inline]
    pub fn content_length(&self) -> usize {
        self.header("content-length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0)
    }

    #[inline]
    pub fn expects_100_continue(&self) -> bool {
        self.header("expect")
            .map(|v| v.to_ascii_lowercase().contains("100-continue"))
            .unwrap_or(false)
    }

    /// Retourne la valeur brute (non décodée) d'un paramètre de query `?key=val&...`.
    pub fn query_param(&self, key: &str) -> Option<&str> {
        if self.query.is_empty() {
            return None;
        }
        for pair in self.query.split('&') {
            if pair.is_empty() {
                continue;
            }
            match pair.split_once('=') {
                Some((k, v)) if k == key => return Some(v),
                None if pair == key => return Some(""),
                _ => {}
            }
        }
        None
    }

    /// Retourne la valeur URL-décodée (`%XX` et `+` -> espace) d'un paramètre de query.
    pub fn query_param_decoded(&self, key: &str) -> Option<String> {
        self.query_param(key).map(crate::city_config::url_decode)
    }

    pub fn session_cookie(&self) -> Option<String> {
        let cookie_hdr = self.header("cookie")?;
        for part in cookie_hdr.split(';') {
            if let Some((ck, cv)) = part.trim().split_once('=') {
                if ck.trim() == "gaia_session" {
                    let tok = cv.trim();
                    if !tok.is_empty() {
                        return Some(tok.to_string());
                    }
                }
            }
        }
        None
    }

    pub fn body_str_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct FragmentedStream {
        input: Vec<u8>,
        pos: usize,
        chunk_size: usize,
        written: Vec<u8>,
    }

    impl Read for FragmentedStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.input.len() {
                return Ok(0);
            }
            let n = (self.input.len() - self.pos)
                .min(buf.len())
                .min(self.chunk_size);
            buf[..n].copy_from_slice(&self.input[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    impl Write for FragmentedStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.written.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn parses_fragmented_binary_post_without_utf8_corruption() {
        let mut raw = b"POST /api/drop?name=my+photo%201.png&extra=42 HTTP/1.1\r\nHost: 192.168.2.16:8080\r\ncOnTeNt-LeNgTh: 26\r\nExpect: 100-continue\r\nX-GaIa-PiN: 4821\r\n\r\n".to_vec();
        let payload: &[u8] = b"\x89PNG\r\n\x1a\n\xff\xfeGET /nav/left\x00\x80!";
        assert_eq!(payload.len(), 26);
        raw.extend_from_slice(payload);

        let mut stream = FragmentedStream {
            input: raw,
            pos: 0,
            chunk_size: 7,
            written: Vec::new(),
        };

        let req = Request::read_from_stream(&mut stream, |m, p| {
            assert_eq!(m, Method::Post);
            assert_eq!(p, "/api/drop");
            BodyReadPolicy::Buffered(1024)
        })
        .expect("parsed fragmented binary POST");

        assert_eq!(req.method, Method::Post);
        assert_eq!(req.path, "/api/drop");
        assert_eq!(req.header("x-gaia-pin"), Some("4821"));
        assert_eq!(req.content_length(), 26);
        assert_eq!(req.query_param_decoded("name").as_deref(), Some("my photo 1.png"));
        assert_eq!(req.query_param("extra"), Some("42"));
        assert_eq!(req.body, payload);
        assert!(String::from_utf8_lossy(&stream.written).contains("100 Continue"));
    }
}
