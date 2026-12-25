use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SyncedLyrics {
    pub lines: Vec<LyricLine>,
    pub is_synced: bool,
    pub offset_ms: i64,
}

impl SyncedLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Returns index of the currently active lyric line at `position_ms`.
    pub fn active_index(&self, position_ms: u64) -> Option<usize> {
        if self.lines.is_empty() {
            return None;
        }
        if !self.is_synced {
            return Some(0);
        }
        let adj = (position_ms as i64).saturating_add(self.offset_ms).max(0) as u64;
        let idx = self.lines.partition_point(|l| l.time_ms <= adj);
        if idx == 0 {
            Some(0)
        } else {
            Some(idx - 1)
        }
    }
}

/// Parses `.lrc` synchronized lyrics or falls back gracefully to plain multiline lyrics.
pub fn parse_lrc(raw: &str) -> SyncedLyrics {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut plain: Vec<LyricLine> = Vec::new();
    let mut offset_ms: i64 = 0;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Check [offset:±ms]
        if let Some(rest) = trimmed.strip_prefix("[offset:") {
            if let Some(end) = rest.find(']') {
                if let Ok(v) = rest[..end].trim().parse::<i64>() {
                    offset_ms = v;
                }
            }
            continue;
        }

        // Extract leading [mm:ss.xx] timestamps (a single line may have multiple timestamps).
        let mut cursor = trimmed;
        let mut timestamps = Vec::new();
        while cursor.starts_with('[') {
            if let Some(close) = cursor.find(']') {
                let tag = &cursor[1..close];
                if let Some(ms) = parse_timestamp(tag) {
                    timestamps.push(ms);
                    cursor = cursor[close + 1..].trim_start();
                    continue;
                } else {
                    // Metadata tag like [ar:...], [ti:...], [al:...]
                    cursor = "";
                    break;
                }
            } else {
                break;
            }
        }

        if !timestamps.is_empty() {
            let text = cursor.trim().to_string();
            for ms in timestamps {
                lines.push(LyricLine {
                    time_ms: ms,
                    text: text.clone(),
                });
            }
        } else if !trimmed.starts_with('[') {
            plain.push(LyricLine {
                time_ms: 0,
                text: trimmed.to_string(),
            });
        }
    }

    if !lines.is_empty() {
        lines.sort_by_key(|l| l.time_ms);
        SyncedLyrics {
            lines,
            is_synced: true,
            offset_ms,
        }
    } else {
        SyncedLyrics {
            lines: plain,
            is_synced: false,
            offset_ms: 0,
        }
    }
}

fn parse_timestamp(tag: &str) -> Option<u64> {
    let mut parts = tag.split(':');
    let mins: u64 = parts.next()?.trim().parse().ok()?;
    let sec_part = parts.next()?.trim();
    if let Some((s_str, frac_str)) = sec_part.split_once('.').or_else(|| sec_part.split_once(':')) {
        let secs: u64 = s_str.parse().ok()?;
        let frac_ms: u64 = match frac_str.len() {
            0 => 0,
            1 => frac_str.parse::<u64>().ok()? * 100,
            2 => frac_str.parse::<u64>().ok()? * 10,
            _ => frac_str[..3].parse::<u64>().ok()?,
        };
        Some(mins * 60_000 + secs * 1000 + frac_ms)
    } else {
        let secs: u64 = sec_part.parse().ok()?;
        Some(mins * 60_000 + secs * 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lrc_parse_and_lookup() {
        let sample = "[ti:Test]\n[offset:0]\n[00:05.50]First line\n[00:12.00][00:45.00]Chorus\n[00:20.25]Verse two\n";
        let lrc = parse_lrc(sample);
        assert!(lrc.is_synced);
        assert_eq!(lrc.lines.len(), 4);
        assert_eq!(lrc.active_index(6000), Some(0));
        assert_eq!(lrc.active_index(13000), Some(1));
        assert_eq!(lrc.active_index(21000), Some(2));
        assert_eq!(lrc.active_index(46000), Some(3));
    }
}
