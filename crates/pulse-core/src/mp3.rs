use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Extracted MP3 metadata using pure Rust (zero external C or decoder dependencies).
#[derive(Debug, Clone, Default)]
pub struct Mp3Meta {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u16>,
    pub duration_ms: u64,
    pub bitrate_kbps: u32,
    pub sample_rate_hz: u32,
    pub has_art: bool,
    pub embedded_lyrics: Option<String>,
}

/// Parse metadata from an MP3 file on disk without decoding audio frames.
pub fn parse_mp3_file(path: &Path) -> std::io::Result<Mp3Meta> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let mut header = [0u8; 10];
    let mut meta = Mp3Meta::default();

    let mut audio_start: u64 = 0;

    // 1) Parse ID3v2 header if present.
    if file_len >= 10 && file.read_exact(&mut header).is_ok() && &header[0..3] == b"ID3" {
        let version = header[3];
        let flags = header[5];
        let tag_size = read_syncsafe_u32(&header[6..10]) as u64;
        audio_start = 10 + tag_size;
        let to_read = tag_size.min(4 * 1024 * 1024) as usize; // Cap tag read at 4 MB
        let mut tag_buf = vec![0u8; to_read];
        if file.read_exact(&mut tag_buf).is_ok() {
            parse_id3v2_frames(version, flags, &tag_buf, &mut meta, false);
        }
    }

    // 2) Fallback to ID3v1 (last 128 bytes) for any missing fields.
    if file_len >= 128 {
        if file.seek(SeekFrom::End(-128)).is_ok() {
            let mut tail = [0u8; 128];
            if file.read_exact(&mut tail).is_ok() && &tail[0..3] == b"TAG" {
                let take_str = |slice: &[u8]| -> Option<String> {
                    let s = String::from_utf8_lossy(slice)
                        .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                        .to_string();
                    if s.is_empty() {
                        None
                    } else {
                        Some(s)
                    }
                };
                if meta.title.is_none() {
                    meta.title = take_str(&tail[3..33]);
                }
                if meta.artist.is_none() {
                    meta.artist = take_str(&tail[33..63]);
                }
                if meta.album.is_none() {
                    meta.album = take_str(&tail[63..93]);
                }
                if meta.year.is_none() {
                    meta.year = take_str(&tail[93..97]).and_then(|y| y.parse::<u16>().ok());
                }
            }
        }
    }

    // 3) Read MPEG audio header to calculate accurate bitrate, sample rate & duration.
    let audio_bytes = file_len.saturating_sub(audio_start).saturating_sub(128);
    if file.seek(SeekFrom::Start(audio_start)).is_ok() {
        let probe_len = audio_bytes.min(64 * 1024) as usize;
        let mut probe = vec![0u8; probe_len];
        if let Ok(n) = file.read(&mut probe) {
            parse_mpeg_duration(&probe[..n], file_len.saturating_sub(audio_start), &mut meta);
        }
    }

    Ok(meta)
}

/// Parse metadata from an in-memory MP3 byte slice (used by tests & stream checks).
pub fn parse_mp3_metadata(bytes: &[u8]) -> Mp3Meta {
    let mut meta = Mp3Meta::default();
    let mut audio_start = 0usize;

    if bytes.len() >= 10 && &bytes[0..3] == b"ID3" {
        let version = bytes[3];
        let flags = bytes[5];
        let tag_size = read_syncsafe_u32(&bytes[6..10]) as usize;
        let end = (10 + tag_size).min(bytes.len());
        parse_id3v2_frames(version, flags, &bytes[10..end], &mut meta, false);
        audio_start = end;
    }

    if bytes.len() >= 128 && &bytes[bytes.len() - 128..bytes.len() - 125] == b"TAG" {
        let tail = &bytes[bytes.len() - 128..];
        let take_str = |slice: &[u8]| -> Option<String> {
            let s = String::from_utf8_lossy(slice)
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        };
        if meta.title.is_none() {
            meta.title = take_str(&tail[3..33]);
        }
        if meta.artist.is_none() {
            meta.artist = take_str(&tail[33..63]);
        }
        if meta.album.is_none() {
            meta.album = take_str(&tail[63..93]);
        }
    }

    if audio_start < bytes.len() {
        let audio = &bytes[audio_start..];
        parse_mpeg_duration(audio, audio.len() as u64, &mut meta);
    }

    meta
}

/// Extract embedded album art image bytes (JPEG/PNG) from an MP3 file's ID3v2 APIC frame.
pub fn extract_mp3_cover_art(path: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if &header[0..3] != b"ID3" {
        return None;
    }
    let version = header[3];
    let flags = header[5];
    let tag_size = read_syncsafe_u32(&header[6..10]) as usize;
    let to_read = tag_size.min(6 * 1024 * 1024);
    let mut buf = vec![0u8; to_read];
    let n = file.read(&mut buf).ok()?;
    let mut dummy = Mp3Meta::default();
    parse_id3v2_frames(version, flags, &buf[..n], &mut dummy, true)
}

fn read_syncsafe_u32(b: &[u8]) -> u32 {
    ((b[0] as u32 & 0x7f) << 21)
        | ((b[1] as u32 & 0x7f) << 14)
        | ((b[2] as u32 & 0x7f) << 7)
        | (b[3] as u32 & 0x7f)
}

fn read_be_u32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn read_be_u24(b: &[u8]) -> u32 {
    ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32)
}

fn parse_id3v2_frames(
    version: u8,
    flags: u8,
    data: &[u8],
    meta: &mut Mp3Meta,
    extract_art: bool,
) -> Option<Vec<u8>> {
    let mut pos = 0usize;

    // Skip extended header if flagged (ID3v2.3 / v2.4).
    if (flags & 0x40) != 0 && version >= 3 && data.len() >= 4 {
        let ext_size = if version == 4 {
            read_syncsafe_u32(&data[0..4]) as usize
        } else {
            read_be_u32(&data[0..4]) as usize + 4
        };
        pos = ext_size.min(data.len());
    }

    let hdr_len = if version == 2 { 6 } else { 10 };

    while pos + hdr_len <= data.len() {
        if data[pos] == 0 {
            break; // Padding
        }

        let (frame_id, frame_size) = if version == 2 {
            let id = &data[pos..pos + 3];
            let sz = read_be_u24(&data[pos + 3..pos + 6]) as usize;
            (id, sz)
        } else {
            let id = &data[pos..pos + 4];
            let sz = if version == 4 {
                read_syncsafe_u32(&data[pos + 4..pos + 8]) as usize
            } else {
                read_be_u32(&data[pos + 4..pos + 8]) as usize
            };
            (id, sz)
        };

        pos += hdr_len;
        if frame_size == 0 || pos + frame_size > data.len() {
            break;
        }
        let payload = &data[pos..pos + frame_size];
        pos += frame_size;

        match frame_id {
            b"TIT2" | b"TT2" => {
                if meta.title.is_none() {
                    meta.title = decode_id3_text(payload);
                }
            }
            b"TPE1" | b"TP1" => {
                if meta.artist.is_none() {
                    meta.artist = decode_id3_text(payload);
                }
            }
            b"TALB" | b"TAL" => {
                if meta.album.is_none() {
                    meta.album = decode_id3_text(payload);
                }
            }
            b"TCON" | b"TCO" => {
                if meta.genre.is_none() {
                    meta.genre = decode_id3_text(payload).map(clean_id3_genre);
                }
            }
            b"TDRC" | b"TYER" | b"TYE" => {
                if meta.year.is_none() {
                    if let Some(s) = decode_id3_text(payload) {
                        meta.year = s.get(..4).and_then(|y| y.parse::<u16>().ok());
                    }
                }
            }
            b"TLEN" => {
                if meta.duration_ms == 0 {
                    if let Some(s) = decode_id3_text(payload) {
                        if let Ok(ms) = s.trim().parse::<u64>() {
                            meta.duration_ms = ms;
                        }
                    }
                }
            }
            b"USLT" | b"ULT" => {
                if meta.embedded_lyrics.is_none() {
                    meta.embedded_lyrics = decode_uslt(payload);
                }
            }
            b"APIC" | b"PIC" => {
                meta.has_art = true;
                if extract_art {
                    if let Some(img) = extract_apic_image(frame_id == b"PIC", payload) {
                        return Some(img);
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn decode_id3_text(payload: &[u8]) -> Option<String> {
    if payload.is_empty() {
        return None;
    }
    let encoding = payload[0];
    let raw = &payload[1..];
    let text = match encoding {
        0 => raw.iter().map(|&b| b as char).collect::<String>(), // ISO-8859-1
        1 => decode_utf16_with_bom(raw),
        2 => decode_utf16_be(raw),
        3 => String::from_utf8_lossy(raw).into_owned(),
        _ => String::from_utf8_lossy(raw).into_owned(),
    };
    let clean = text
        .split('\0')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn decode_uslt(payload: &[u8]) -> Option<String> {
    if payload.len() < 5 {
        return None;
    }
    let encoding = payload[0];
    // bytes 1..4 are language code
    let rest = &payload[4..];
    // Skip content descriptor terminated by null (1 byte for enc 0/3, 2 bytes for enc 1/2).
    let text_bytes = if encoding == 1 || encoding == 2 {
        let mut i = 0;
        while i + 1 < rest.len() {
            if rest[i] == 0 && rest[i + 1] == 0 {
                i += 2;
                break;
            }
            i += 2;
        }
        if i < rest.len() {
            &rest[i..]
        } else {
            return None;
        }
    } else if let Some(idx) = rest.iter().position(|&b| b == 0) {
        &rest[idx + 1..]
    } else {
        rest
    };

    let s = match encoding {
        1 => decode_utf16_with_bom(text_bytes),
        2 => decode_utf16_be(text_bytes),
        3 => String::from_utf8_lossy(text_bytes).into_owned(),
        _ => text_bytes.iter().map(|&b| b as char).collect::<String>(),
    };
    let clean = s.trim_matches('\0').trim().to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn extract_apic_image(is_v22: bool, payload: &[u8]) -> Option<Vec<u8>> {
    if payload.len() < 8 {
        return None;
    }
    let encoding = payload[0];
    let mut i = 1usize;

    if is_v22 {
        i += 3; // 3-byte image format ("JPG", "PNG")
    } else {
        // Null-terminated MIME string
        while i < payload.len() && payload[i] != 0 {
            i += 1;
        }
        i += 1;
    }
    if i >= payload.len() {
        return None;
    }
    i += 1; // picture type byte

    // Skip null-terminated description
    if encoding == 1 || encoding == 2 {
        while i + 1 < payload.len() {
            if payload[i] == 0 && payload[i + 1] == 0 {
                i += 2;
                break;
            }
            i += 2;
        }
    } else {
        while i < payload.len() && payload[i] != 0 {
            i += 1;
        }
        i += 1;
    }

    if i < payload.len() {
        let img = payload[i..].to_vec();
        if img.len() > 64 {
            return Some(img);
        }
    }
    None
}

fn decode_utf16_with_bom(raw: &[u8]) -> String {
    if raw.len() >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
        decode_utf16_be(&raw[2..])
    } else if raw.len() >= 2 && raw[0] == 0xFF && raw[1] == 0xFE {
        decode_utf16_le(&raw[2..])
    } else {
        decode_utf16_le(raw)
    }
}

fn decode_utf16_le(raw: &[u8]) -> String {
    let u16s: Vec<u16> = raw
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&u16s)
}

fn decode_utf16_be(raw: &[u8]) -> String {
    let u16s: Vec<u16> = raw
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&u16s)
}

fn clean_id3_genre(g: String) -> String {
    // Strip ID3v1 numeric prefix like "(17)Rock" -> "Rock"
    if g.starts_with('(') {
        if let Some(end) = g.find(')') {
            let rest = g[end + 1..].trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    g
}

fn parse_mpeg_duration(audio: &[u8], audio_len: u64, meta: &mut Mp3Meta) {
    // Locate first valid MPEG frame sync (0xFFE0 mask)
    const BITRATES_V1_L3: [u32; 16] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
    ];
    const BITRATES_V2_L3: [u32; 16] = [
        0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
    ];
    const SR_V1: [u32; 4] = [44100, 48000, 32000, 0];
    const SR_V2: [u32; 4] = [22050, 24000, 16000, 0];
    const SR_V25: [u32; 4] = [11025, 12000, 8000, 0];

    let mut i = 0usize;
    while i + 4 <= audio.len() {
        if audio[i] == 0xFF && (audio[i + 1] & 0xE0) == 0xE0 {
            let b1 = audio[i + 1];
            let b2 = audio[i + 2];
            let b3 = audio[i + 3];

            let version_bits = (b1 >> 3) & 0x03; // 3 = MPEG1, 2 = MPEG2, 0 = MPEG2.5
            let layer_bits = (b1 >> 1) & 0x03;   // 1 = Layer III
            let bitrate_idx = ((b2 >> 4) & 0x0F) as usize;
            let sr_idx = ((b2 >> 2) & 0x03) as usize;
            let channel_mode = (b3 >> 6) & 0x03;

            let bitrate_kbps = match version_bits {
                3 => BITRATES_V1_L3[bitrate_idx],
                2 | 0 => BITRATES_V2_L3[bitrate_idx],
                _ => 0,
            };
            let sample_rate = match version_bits {
                3 => SR_V1[sr_idx],
                2 => SR_V2[sr_idx],
                0 => SR_V25[sr_idx],
                _ => 0,
            };

            if layer_bits == 1 && bitrate_kbps > 0 && sample_rate > 0 {
                meta.bitrate_kbps = bitrate_kbps;
                meta.sample_rate_hz = sample_rate;

                // Check for Xing / Info VBR header inside this first frame.
                let side_info_len = match (version_bits, channel_mode == 3) {
                    (3, true) => 17,
                    (3, false) => 32,
                    (_, true) => 9,
                    (_, false) => 17,
                };
                let xing_offset = i + 4 + side_info_len;
                let samples_per_frame: u64 = if version_bits == 3 { 1152 } else { 576 };

                if xing_offset + 12 <= audio.len()
                    && (&audio[xing_offset..xing_offset + 4] == b"Xing"
                        || &audio[xing_offset..xing_offset + 4] == b"Info")
                {
                    let xflags = read_be_u32(&audio[xing_offset + 4..xing_offset + 8]);
                    if (xflags & 0x01) != 0 {
                        let frames = read_be_u32(&audio[xing_offset + 8..xing_offset + 12]) as u64;
                        if frames > 0 {
                            let ms = frames
                                .saturating_mul(samples_per_frame)
                                .saturating_mul(1000)
                                / sample_rate as u64;
                            meta.duration_ms = ms;
                            if ms > 0 {
                                meta.bitrate_kbps =
                                    ((audio_len.saturating_mul(8)) / ms) as u32;
                            }
                            return;
                        }
                    }
                }

                // Check VBRI header (Fraunhofer).
                let vbri_offset = i + 4 + 32;
                if vbri_offset + 18 <= audio.len()
                    && &audio[vbri_offset..vbri_offset + 4] == b"VBRI"
                {
                    let frames = read_be_u32(&audio[vbri_offset + 14..vbri_offset + 18]) as u64;
                    if frames > 0 {
                        let ms = frames
                            .saturating_mul(samples_per_frame)
                            .saturating_mul(1000)
                            / sample_rate as u64;
                        meta.duration_ms = ms;
                        return;
                    }
                }

                // Fallback CBR estimate.
                if meta.duration_ms == 0 {
                    meta.duration_ms = (audio_len.saturating_mul(8)) / (bitrate_kbps as u64);
                }
                return;
            }
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_id3v2_and_cbr_duration() {
        let mut bytes = Vec::new();
        // Build TIT2 frame: encoding=3 (utf8) + "Night Drive"
        let title_payload = b"\x03Night Drive";
        let artist_payload = b"\x03Pulse Band";
        let mut frames = Vec::new();
        for (id, payload) in [(b"TIT2", title_payload.as_slice()), (b"TPE1", artist_payload.as_slice())] {
            frames.extend_from_slice(id);
            frames.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            frames.extend_from_slice(&[0, 0]);
            frames.extend_from_slice(payload);
        }
        let sz = frames.len() as u32;
        bytes.extend_from_slice(b"ID3");
        bytes.extend_from_slice(&[3, 0, 0]); // ID3v2.3
        bytes.push(((sz >> 21) & 0x7f) as u8);
        bytes.push(((sz >> 14) & 0x7f) as u8);
        bytes.push(((sz >> 7) & 0x7f) as u8);
        bytes.push((sz & 0x7f) as u8);
        bytes.extend_from_slice(&frames);
        // Append MPEG1 Layer III 128kbps 44.1kHz header + dummy payload (~16000 bytes = 1 sec)
        bytes.extend_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
        bytes.resize(bytes.len() + 16_000, 0);

        let meta = parse_mp3_metadata(&bytes);
        assert_eq!(meta.title.as_deref(), Some("Night Drive"));
        assert_eq!(meta.artist.as_deref(), Some("Pulse Band"));
        assert_eq!(meta.bitrate_kbps, 128);
        assert_eq!(meta.sample_rate_hz, 44100);
        assert!(meta.duration_ms >= 900 && meta.duration_ms <= 1100);
    }
}
