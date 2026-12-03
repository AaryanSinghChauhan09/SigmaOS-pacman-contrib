//! mirrorlist — generate a pacman mirrorlist from the upstream
//! mirrorlist service (`pacman-mirrorlist` equivalent).

/// Options controlling which mirrors are requested.
#[derive(Debug, Default, Clone)]
pub struct MirrorlistOpts {
    /// ISO country code filter (e.g. "US", "DE"). Empty = all countries.
    pub country: String,
    /// Protocol filter: "https", "http", or empty for both.
    pub protocol: String,
    /// Restrict to IPv4 mirrors.
    pub ipv4: bool,
    /// Restrict to IPv6 mirrors.
    pub ipv6: bool,
}

const BASE: &str = "https://archlinux.org/mirrorlist/";

/// Build the mirrorlist generator URL for the given options.
/// `country` accepts an ISO code or "all"; `protocol`/`ip_version` map
/// to the generator form's checkbox params.
pub fn service_url(opts: &MirrorlistOpts) -> String {
    // The generator requires an explicit country selection; the form's
    // default value is lowercase "all" (Django choice values are
    // case-sensitive — ISO codes are uppercase, "all" is not).
    let upper = opts.country.to_uppercase();
    let country = if upper.is_empty() || upper == "ALL" {
        "all"
    } else {
        upper.as_str()
    };
    let mut params: Vec<String> = vec![format!("country={country}")];
    if !opts.protocol.is_empty() {
        params.push(format!("protocol={}", opts.protocol));
    }
    if opts.ipv4 {
        params.push("ip_version=4".to_string());
    }
    if opts.ipv6 {
        params.push("ip_version=6".to_string());
    }
    if params.is_empty() {
        BASE.to_string()
    } else {
        format!("{}?{}", BASE, params.join("&"))
    }
}

/// Fetch the mirrorlist text from the service.
pub fn fetch(opts: &MirrorlistOpts) -> Result<String, String> {
    let url = service_url(opts);
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "30", &url])
        .output()
        .map_err(|e| format!("curl failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("mirrorlist fetch failed: {}", out.status));
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    Ok(activate(&text, opts))
}

/// Post-process the service response. The generator returns every server
/// commented out under `## <Section>` headers. When a country filter was
/// requested the service already narrowed the body to that country, so
/// all `#Server` lines are uncommented; without a country filter only the
/// `## Worldwide` section is activated (a sane default — activating every
/// country's mirrors would produce an unusable list). Servers whose
/// protocol doesn't match `opts.protocol` are dropped entirely.
pub fn activate(text: &str, opts: &MirrorlistOpts) -> String {
    let country_filtered = !opts.country.is_empty();
    let mut out = String::with_capacity(text.len());
    let mut in_worldwide = false;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            in_worldwide = rest.trim().eq_ignore_ascii_case("Worldwide");
            out.push_str(line);
            out.push('\n');
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(server) = trimmed.strip_prefix("#Server") {
            let keep = protocol_ok(server, &opts.protocol);
            let active = keep && (country_filtered || in_worldwide);
            if active {
                out.push_str(&line.replacen("#Server", "Server", 1));
            } else if !keep {
                // Protocol excluded — drop the line entirely.
            } else {
                out.push_str(line);
            }
            out.push('\n');
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Does a `#Server = <url>` payload line match the requested protocol?
fn protocol_ok(server_line: &str, protocol: &str) -> bool {
    if protocol.is_empty() {
        return true;
    }
    let url = server_line
        .split_once('=')
        .map(|(_, u)| u.trim())
        .unwrap_or("");
    url.starts_with(&format!("{protocol}://"))
}

/// Parse CLI-style args into options.
pub fn parse_args(args: &[String]) -> Result<MirrorlistOpts, String> {
    let mut opts = MirrorlistOpts::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--country" | "-c" => {
                i += 1;
                opts.country = args.get(i).ok_or("--country needs a value")?.clone();
            }
            "--protocol" | "-p" => {
                i += 1;
                let v = args.get(i).ok_or("--protocol needs a value")?;
                if v != "http" && v != "https" {
                    return Err("--protocol must be http or https".into());
                }
                opts.protocol = v.clone();
            }
            "--ipv4" => opts.ipv4 = true,
            "--ipv6" => opts.ipv6 = true,
            "--help" | "-h" => return Err("help".into()),
            other => return Err(format!("unknown option: {other}")),
        }
        i += 1;
    }
    if opts.ipv4 && opts.ipv6 {
        return Err("--ipv4 and --ipv6 are mutually exclusive".into());
    }
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_defaults_to_all() {
        assert_eq!(
            service_url(&MirrorlistOpts::default()),
            format!("{BASE}?country=all")
        );
    }

    #[test]
    fn url_builds_query_params() {
        let opts = MirrorlistOpts {
            country: "us".into(),
            protocol: "https".into(),
            ipv4: true,
            ipv6: false,
        };
        assert_eq!(
            service_url(&opts),
            "https://archlinux.org/mirrorlist/?country=US&protocol=https&ip_version=4"
        );
    }

    #[test]
    fn parse_args_handles_flags() {
        let opts = parse_args(&["--country".into(), "de".into(), "--ipv6".into()]).unwrap();
        assert_eq!(opts.country, "de");
        assert!(opts.ipv6);
        assert!(!opts.ipv4);
    }

    #[test]
    fn parse_args_rejects_bad_protocol() {
        assert!(parse_args(&["--protocol".into(), "ftp".into()]).is_err());
    }

    #[test]
    fn activate_uncomments_country_filtered_body() {
        let text = "## Header\n## United States\n#Server = https://us.example.com/$repo/os/\n#Server = http://us-http.example.com/$repo/os/\n";
        let opts = MirrorlistOpts {
            country: "US".into(),
            protocol: String::new(),
            ipv4: false,
            ipv6: false,
        };
        let out = activate(text, &opts);
        assert!(out.contains("Server = https://us.example.com"));
        assert!(out.contains("Server = http://us-http.example.com"));
        assert!(!out.contains("#Server"));
    }

    #[test]
    fn activate_defaults_to_worldwide_only() {
        let text = "## Worldwide\n#Server = https://ww.example.com/$repo/os/\n## Germany\n#Server = https://de.example.com/$repo/os/\n";
        let out = activate(text, &MirrorlistOpts::default());
        assert!(out.contains("Server = https://ww.example.com"));
        assert!(out.contains("#Server = https://de.example.com"));
    }

    #[test]
    fn activate_drops_nonmatching_protocol() {
        let text = "## United States\n#Server = https://us.example.com/$repo/os/\n#Server = http://us-http.example.com/$repo/os/\n";
        let opts = MirrorlistOpts {
            country: "US".into(),
            protocol: "https".into(),
            ipv4: false,
            ipv6: false,
        };
        let out = activate(text, &opts);
        assert!(out.contains("Server = https://us.example.com"));
        assert!(!out.contains("us-http"));
    }

    #[test]
    fn parse_args_rejects_both_ip_versions() {
        assert!(parse_args(&["--ipv4".into(), "--ipv6".into()]).is_err());
    }
}
