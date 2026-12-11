use serde::{Deserialize, Serialize};

/// A single timestamped lyric line in milliseconds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub romanized: Option<String>,
}

/// Parses standard LRC text (`[mm:ss.xx]`, `[mm:ss.xxx]`, `[mm:ss]`) into a
/// time-sorted vector of `LyricLine`. Supports multi-timestamp lines and ignores
/// metadata tags such as `[ar:...]`, `[ti:...]`, `[al:...]`, and `[length:...]`.
pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();

    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            let Some(close_idx) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..close_idx];
            if let Some(ms) = parse_timestamp_tag(tag) {
                timestamps.push(ms);
                rest = &rest[close_idx + 1..];
            } else {
                // Metadata tag (e.g. [ti:...]) or malformed bracket — stop tag extraction.
                if timestamps.is_empty() {
                    rest = "";
                }
                break;
            }
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = rest.trim().to_string();
        for time_ms in timestamps {
            lines.push(LyricLine {
                time_ms,
                text: text.clone(),
                romanized: None,
            });
        }
    }

    lines.sort_by_key(|line| line.time_ms);
    lines
}

fn parse_timestamp_tag(tag: &str) -> Option<u64> {
    let (mins_str, sec_part) = tag.trim().split_once(':')?;
    let mins: u64 = mins_str.parse().ok()?;

    let (secs_str, frac_ms) = match sec_part.split_once('.') {
        Some((s, frac)) => {
            let secs: u64 = s.parse().ok()?;
            let ms = parse_fractional_ms(frac)?;
            (secs, ms)
        }
        None => (sec_part.parse::<u64>().ok()?, 0),
    };

    let total_ms = mins
        .saturating_mul(60_000)
        .saturating_add(secs_str.saturating_mul(1_000))
        .saturating_add(frac_ms);
    Some(total_ms)
}

fn parse_fractional_ms(frac: &str) -> Option<u64> {
    if frac.is_empty() || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    match frac.len() {
        1 => frac.parse::<u64>().ok().map(|v| v * 100),
        2 => frac.parse::<u64>().ok().map(|v| v * 10),
        3 => frac.parse::<u64>().ok(),
        _ => frac[..3].parse::<u64>().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_centiseconds_and_milliseconds() {
        let raw = "\
[ar:Artist]
[ti:Title]
[00:12.34]First line
[01:05.678]Second line
[02:00]Third line
";
        let parsed = parse_lrc(raw);
        assert_eq!(
            parsed,
            vec![
                LyricLine {
                    time_ms: 12_340,
                    text: "First line".to_string(),
                    romanized: None,
                },
                LyricLine {
                    time_ms: 65_678,
                    text: "Second line".to_string(),
                    romanized: None,
                },
                LyricLine {
                    time_ms: 120_000,
                    text: "Third line".to_string(),
                    romanized: None,
                },
            ]
        );
    }

    #[test]
    fn expands_multi_timestamp_lines_and_sorts() {
        let raw = "\
[01:10.00][00:20.50]Chorus line
[00:05.00]Intro
";
        let parsed = parse_lrc(raw);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].time_ms, 5_000);
        assert_eq!(parsed[1].time_ms, 20_500);
        assert_eq!(parsed[1].text, "Chorus line");
        assert_eq!(parsed[2].time_ms, 70_000);
        assert_eq!(parsed[2].text, "Chorus line");
    }

    #[test]
    fn preserves_blank_instrumental_gap_lines() {
        let raw = "[00:10.00]Line\n[00:15.00]\n";
        let parsed = parse_lrc(raw);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].text, "");
    }
}
