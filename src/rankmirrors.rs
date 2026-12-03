//! rankmirrors model — mirrorlist parsing and latency ranking.
//!
//! Upstream `rankmirrors` reads `/etc/pacman.d/mirrorlist`, probes each
//! `Server =` URL for response time, and emits the list sorted fastest
//! first. This module separates parsing, probing (injectable for
//! tests), and rendering.

/// A parsed mirrorlist entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mirror {
    /// The `Server =` URL.
    pub url: String,
    /// Original line, preserved verbatim for non-Server lines
    /// (comments, includes) when rendering.
    pub raw: Option<String>,
}

/// Parse a pacman mirrorlist.
///
/// Handles `Server = <url>` (with optional whitespace), commented-out
/// `#Server =` lines (returned disabled via `enabled` flag semantics —
/// here we simply skip them, matching rankmirrors which only ranks
/// active servers), `[repo]` section headers, and `Include` directives.
pub fn parse_mirrorlist(text: &str) -> Vec<Mirror> {
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        // Section headers like [core] and Include lines are preserved as
        // raw entries so render keeps file structure.
        if t.starts_with('[') || t.starts_with("Include") || t.starts_with("SigLevel") {
            out.push(Mirror {
                url: String::new(),
                raw: Some(t.to_string()),
            });
            continue;
        }
        if let Some(rest) = t.strip_prefix("Server") {
            if let Some(eq) = rest.find('=') {
                let url = rest[eq + 1..].trim().to_string();
                if !url.is_empty() {
                    out.push(Mirror { url, raw: None });
                }
            }
        }
    }
    out
}

/// A mirror paired with its measured latency in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedMirror {
    /// Mirror URL.
    pub url: String,
    /// Round-trip time in milliseconds; `u64::MAX` when unreachable.
    pub latency_ms: u64,
}

/// Rank mirrors by latency, fastest first. Unreachable mirrors sort
/// last, ties broken by URL for determinism.
pub fn rank(mirrors: &[Mirror], latencies: &[u64]) -> Vec<RankedMirror> {
    let mut out: Vec<RankedMirror> = mirrors
        .iter()
        .filter(|m| !m.url.is_empty())
        .enumerate()
        .map(|(i, m)| RankedMirror {
            url: m.url.clone(),
            latency_ms: latencies.get(i).copied().unwrap_or(u64::MAX),
        })
        .collect();
    out.sort_by(|a, b| a.latency_ms.cmp(&b.latency_ms).then(a.url.cmp(&b.url)));
    out
}

/// Render ranked mirrors as `Server = <url>` lines (mirrorlist format).
pub fn render_ranked(ranked: &[RankedMirror]) -> String {
    ranked
        .iter()
        .map(|r| format!("Server = {}", r.url))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Probe a mirror URL and return round-trip time in milliseconds.
///
/// Uses `curl -o /dev/null -w %{time_total}` against the mirror root;
/// returns `Err` when curl fails or the mirror is unreachable.
pub fn probe(url: &str) -> Result<u64, String> {
    let out = std::process::Command::new("curl")
        .args([
            "-o",
            "/dev/null",
            "-sS",
            "--max-time",
            "10",
            "-w",
            "%{time_total}",
        ])
        .arg(url)
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("mirror unreachable: {url}"));
    }
    let secs: f64 = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .map_err(|_| "unparseable curl timing".to_string())?;
    Ok((secs * 1000.0) as u64)
}

/// Rank a mirrorlist by actually probing each server.
/// Unreachable mirrors get `u64::MAX`.
pub fn rank_by_probing(mirrors: &[Mirror]) -> Vec<RankedMirror> {
    let latencies: Vec<u64> = mirrors
        .iter()
        .map(|m| {
            if m.url.is_empty() {
                u64::MAX
            } else {
                probe(&m.url).unwrap_or(u64::MAX)
            }
        })
        .collect();
    rank(mirrors, &latencies)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_server_lines_and_sections() {
        let text = "# comment\n[core]\nServer = https://a.example.com/$repo/os/\nServer=https://b.example.com/$repo/os/\nInclude = /etc/pacman.d/mirrorlist.d/*\n";
        let m = parse_mirrorlist(text);
        assert_eq!(m.len(), 4);
        assert_eq!(m[0].raw.as_deref(), Some("[core]"));
        assert_eq!(m[1].url, "https://a.example.com/$repo/os/");
        assert_eq!(m[2].url, "https://b.example.com/$repo/os/");
        assert!(m[3].raw.as_deref().unwrap().starts_with("Include"));
    }

    #[test]
    fn skips_comments_and_blank() {
        let m = parse_mirrorlist(
            "#Server = https://off.example.com\n\n   \nServer = https://on.example.com\n",
        );
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].url, "https://on.example.com");
    }

    #[test]
    fn rank_sorts_by_latency_then_url() {
        let mirrors = parse_mirrorlist(
            "Server = https://slow.example.com\nServer = https://fast.example.com\nServer = https://mid.example.com\n",
        );
        let lat = [300u64, 10, 100];
        let r = rank(&mirrors, &lat);
        assert_eq!(r[0].url, "https://fast.example.com");
        assert_eq!(r[1].url, "https://mid.example.com");
        assert_eq!(r[2].url, "https://slow.example.com");
    }

    #[test]
    fn unreachable_sorts_last() {
        let mirrors = parse_mirrorlist("Server = https://a\nServer = https://b\n");
        let r = rank(&mirrors, &[u64::MAX, 5]);
        assert_eq!(r[0].url, "https://b");
        assert_eq!(r[1].latency_ms, u64::MAX);
    }

    #[test]
    fn render_produces_server_lines() {
        let r = vec![
            RankedMirror {
                url: "https://a".into(),
                latency_ms: 1,
            },
            RankedMirror {
                url: "https://b".into(),
                latency_ms: 2,
            },
        ];
        assert_eq!(
            render_ranked(&r),
            "Server = https://a\nServer = https://b\n"
        );
    }
}
