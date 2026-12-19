use std::process::{Command, Stdio};

use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub duration: Option<u64>,
    pub live: bool,
}

/// Run a YouTube search with yt-dlp's flat-playlist mode. This returns only
/// metadata (no stream URLs), which keeps it fast and cheap.
pub fn search(query: &str, limit: usize) -> Result<Vec<Video>, String> {
    let target = format!("ytsearch{limit}:{query}");

    let output = Command::new("yt-dlp")
        .args([
            "--flat-playlist",
            "--no-warnings",
            "--ignore-config",
            "-J",
            &target,
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err(clean_error(&String::from_utf8_lossy(&output.stderr)));
    }

    parse_search_json(&output.stdout)
}

fn parse_search_json(bytes: &[u8]) -> Result<Vec<Video>, String> {
    let root: Value =
        serde_json::from_slice(bytes).map_err(|e| format!("could not parse yt-dlp output: {e}"))?;

    let entries = root
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| "yt-dlp returned no results".to_string())?;

    let mut videos = Vec::new();
    for entry in entries {
        let Some(id) = entry.get("id").and_then(Value::as_str) else {
            continue;
        };

        // Search can occasionally surface channels/playlists; video ids are 11 chars.
        if id.len() != 11 {
            continue;
        }

        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .map(sanitize)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "Untitled".to_string());

        let channel = entry
            .get("channel")
            .or_else(|| entry.get("uploader"))
            .and_then(Value::as_str)
            .map(sanitize)
            .filter(|channel| !channel.is_empty())
            .unwrap_or_else(|| "Unknown channel".to_string());

        let duration = entry
            .get("duration")
            .and_then(Value::as_f64)
            .filter(|d| d.is_finite() && *d >= 0.0)
            .map(|d| d as u64);

        let live = entry
            .get("live_status")
            .and_then(Value::as_str)
            .is_some_and(|s| s == "is_live");

        videos.push(Video {
            id: id.to_string(),
            title,
            channel,
            duration,
            live,
        });
    }

    if videos.is_empty() {
        return Err("no playable videos found".to_string());
    }

    Ok(videos)
}

/// Terminal-safe text: control characters from remote titles must never reach
/// the escape-sequence parser of the user's terminal.
fn sanitize(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clean_error(stderr: &str) -> String {
    let line = stderr
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("yt-dlp failed")
        .trim();

    let line = line.strip_prefix("ERROR: ").unwrap_or(line);
    truncate(&sanitize(line), 240)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flat_search_entries() {
        let json = br#"{
            "entries": [
                {
                    "id": "abcdefghijk",
                    "title": "A video",
                    "channel": "A channel",
                    "duration": 123.4,
                    "live_status": "not_live"
                },
                {
                    "id": "livenow0000",
                    "title": "A stream",
                    "uploader": "Somebody",
                    "duration": null,
                    "live_status": "is_live"
                },
                { "id": "a-channel-that-is-not-a-video" }
            ]
        }"#;

        let videos = parse_search_json(json).unwrap();
        assert_eq!(videos.len(), 2);
        assert_eq!(videos[0].id, "abcdefghijk");
        assert_eq!(videos[0].duration, Some(123));
        assert!(!videos[0].live);
        assert_eq!(videos[1].channel, "Somebody");
        assert!(videos[1].live);
    }

    #[test]
    fn rejects_empty_results() {
        assert!(parse_search_json(br#"{"entries": []}"#).is_err());
    }
}
