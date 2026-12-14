//! GAIA-TV OS — S8 Local Drop, Presse-papiers LAN & Exif Scrubber en mémoire
//! Aucun cloud : classement sûr des fichiers déposés et suppression des métadonnées EXIF JPEG.


use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    WadOrRom,
    Audio,
    Image,
    Apk,
    Unsupported,
}

pub fn classify_drop_filename(name: &str) -> Option<(DropKind, String)> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('\0') {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let kind = if lower.ends_with(".wad")
        || lower.ends_with(".pk3")
        || lower.ends_with(".deh")
        || lower.ends_with(".bex")
        || lower.ends_with(".nes")
        || lower.ends_with(".sfc")
        || lower.ends_with(".gba")
        || lower.ends_with(".zip")
    {
        DropKind::WadOrRom
    } else if lower.ends_with(".mp3") || lower.ends_with(".flac") || lower.ends_with(".ogg") || lower.ends_with(".wav") {
        DropKind::Audio
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") || lower.ends_with(".png") || lower.ends_with(".webp") {
        DropKind::Image
    } else if lower.ends_with(".apk") {
        DropKind::Apk
    } else {
        DropKind::Unsupported
    };
    Some((kind, trimmed.to_string()))
}

/// Supprime les segments APP1..APP15 (EXIF/GPS/XMP/IPTC) d'un flux JPEG en mémoire.
pub fn scrub_jpeg_exif(data: &[u8]) -> Vec<u8> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);
    let mut i = 2usize;
    while i + 1 < data.len() {
        if data[i] != 0xFF {
            out.extend_from_slice(&data[i..]);
            break;
        }
        let marker = data[i + 1];
        if marker == 0xDA || marker == 0xD9 {
            out.extend_from_slice(&data[i..]);
            break;
        }
        if i + 3 >= data.len() {
            out.extend_from_slice(&data[i..]);
            break;
        }
        let seg_len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if seg_len < 2 || i + 2 + seg_len > data.len() {
            out.extend_from_slice(&data[i..]);
            break;
        }
        let is_app_meta = (0xE1..=0xEF).contains(&marker);
        if !is_app_meta {
            out.extend_from_slice(&data[i..i + 2 + seg_len]);
        }
        i += 2 + seg_len;
    }
    out
}

/// Supprime les chunks de métadonnées PNG (`tEXt`, `iTXt`, `zTXt`, `eXIf`) en mémoire (Lot 13.15).
/// Préserve intégralement la signature PNG et les chunks image (`IHDR`, `PLTE`, `tRNS`, `IDAT`, `IEND`…).
pub fn scrub_png_metadata(data: &[u8]) -> Vec<u8> {
    const PNG_SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if data.len() < 8 || data[..8] != PNG_SIG {
        return data.to_vec();
    }
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&PNG_SIG);
    let mut i = 8usize;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        let chunk_type = &data[i + 4..i + 8];
        let Some(total_end) = i.checked_add(12).and_then(|v| v.checked_add(len)) else {
            out.extend_from_slice(&data[i..]);
            break;
        };
        if total_end > data.len() {
            out.extend_from_slice(&data[i..]);
            break;
        }
        let strip = matches!(chunk_type, b"tEXt" | b"iTXt" | b"zTXt" | b"eXIf");
        if !strip {
            out.extend_from_slice(&data[i..total_end]);
        }
        i = total_end;
        if chunk_type == b"IEND" {
            break;
        }
    }
    out
}

static CLIPBOARD: OnceLock<Mutex<String>> = OnceLock::new();

fn clip_store() -> &'static Mutex<String> {
    CLIPBOARD.get_or_init(|| Mutex::new(String::new()))
}

pub fn set_lan_clipboard(text: &str) {
    let clean: String = text.chars().filter(|&c| c != '\r' && c != '\n').take(512).collect();
    if let Ok(mut g) = clip_store().lock() {
        *g = clean;
    }
}

pub fn get_lan_clipboard() -> String {
    clip_store().lock().map(|g| g.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_classifies_safe_drops() {
        assert!(classify_drop_filename("../evil.wad").is_none());
        assert_eq!(classify_drop_filename("freedoom1.wad").unwrap().0, DropKind::WadOrRom);
        assert_eq!(classify_drop_filename("vacances.jpg").unwrap().0, DropKind::Image);
    }

    #[test]
    fn jpeg_exif_scrubber_strips_app1_keeps_sos() {
        // SOI + APP1(len=6, "EXIF") + SOS(FF DA 00 02) + EOI(FF D9)
        let jpeg = vec![
            0xFF, 0xD8,
            0xFF, 0xE1, 0x00, 0x06, b'E', b'X', b'I', b'F',
            0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9,
        ];
        let clean = scrub_jpeg_exif(&jpeg);
        assert_eq!(clean, vec![0xFF, 0xD8, 0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9]);
    }

    #[test]
    fn png_metadata_scrubber_strips_text_itxt_ztxt_exif_and_keeps_image_chunks() {
        fn chunk(ctype: &[u8; 4], payload: &[u8]) -> Vec<u8> {
            let mut v = Vec::new();
            v.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            v.extend_from_slice(ctype);
            v.extend_from_slice(payload);
            v.extend_from_slice(&[0u8; 4]); // CRC placeholder
            v
        }
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let ihdr = chunk(b"IHDR", &[0; 13]);
        let idat = chunk(b"IDAT", &[1, 2, 3, 4]);
        let iend = chunk(b"IEND", &[]);
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&chunk(b"tEXt", b"Author\0Secret"));
        png.extend_from_slice(&chunk(b"iTXt", b"GPS\046.8,-71.2"));
        png.extend_from_slice(&chunk(b"zTXt", b"Raw\0compressed"));
        png.extend_from_slice(&chunk(b"eXIf", b"Exif\0\0MM"));
        png.extend_from_slice(&idat);
        png.extend_from_slice(&iend);

        let clean = scrub_png_metadata(&png);
        assert!(!clean.windows(4).any(|w| matches!(w, b"tEXt" | b"iTXt" | b"zTXt" | b"eXIf")));
        assert!(clean.windows(4).any(|w| w == b"IHDR"));
        assert!(clean.windows(4).any(|w| w == b"IDAT"));
        assert!(clean.windows(4).any(|w| w == b"IEND"));
        let expected_len = 8 + ihdr.len() + idat.len() + iend.len();
        assert_eq!(clean.len(), expected_len);
    }

    #[test]
    fn scrubbers_return_non_matching_headers_unchanged() {
        let raw = b"NOT_AN_IMAGE_PAYLOAD";
        assert_eq!(scrub_jpeg_exif(raw), raw);
        assert_eq!(scrub_png_metadata(raw), raw);
    }

    #[test]
    fn lan_clipboard_strips_newlines_and_caps_length() {
        set_lan_clipboard("hello\r\nworld");
        assert_eq!(get_lan_clipboard(), "helloworld");
        let long = "a".repeat(700);
        set_lan_clipboard(&long);
        assert_eq!(get_lan_clipboard().len(), 512);
    }
}
