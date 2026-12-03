//! siglevel — parse and normalize the `SigLevel` pacman.conf option.
//!
//! Upstream `pacman-contrib` ships a `siglevel` helper that reads
//! `pacman.conf`, extracts the `SigLevel` option, and prints the
//! effective signature requirements for packages and the sync database.
//!
//! SigLevel grammar: a space-separated list of levels. Bare levels
//! (`Never`, `Optional`, `Required`) apply to both package and database
//! signatures; `Database`-prefixed levels apply to the database only.

/// Signature enforcement level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigLevel {
    /// Signatures are never required.
    Never,
    /// Signatures are checked when present but not required.
    Optional,
    /// Signatures are required and must verify.
    Required,
}

impl SigLevel {
    /// Parse a level keyword (case-insensitive).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "never" => Some(Self::Never),
            "optional" => Some(Self::Optional),
            "required" => Some(Self::Required),
            _ => None,
        }
    }

    /// Canonical keyword for this level.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::Optional => "Optional",
            Self::Required => "Required",
        }
    }
}

/// Effective signature requirements parsed from a SigLevel value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SigLevels {
    /// Required signature level for package files.
    pub package: SigLevel,
    /// Required signature level for the sync database.
    pub database: SigLevel,
}

/// Error returned when a SigLevel value cannot be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigLevelError(pub String);

impl std::fmt::Display for SigLevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid SigLevel value: {}", self.0)
    }
}

impl std::error::Error for SigLevelError {}

/// Parse a SigLevel option value into effective package/database levels.
///
/// Accepts tokens like `Required DatabaseOptional`. The last level seen
/// for each context wins, matching pacman's behavior of applying options
/// in order. Returns an error on unknown tokens or an empty value.
pub fn parse_siglevel(value: &str) -> Result<SigLevels, SigLevelError> {
    let mut package = None;
    let mut database = None;
    for tok in value.split_whitespace() {
        if tok.len() > 8 && tok[..8].eq_ignore_ascii_case("database") {
            let level = SigLevel::parse(&tok[8..]).ok_or_else(|| SigLevelError(tok.to_string()))?;
            database = Some(level);
        } else {
            let level = SigLevel::parse(tok).ok_or_else(|| SigLevelError(tok.to_string()))?;
            package = Some(level);
        }
    }
    match (package, database) {
        (None, None) => Err(SigLevelError(value.to_string())),
        (p, d) => Ok(SigLevels {
            package: p.unwrap_or(SigLevel::Required),
            database: d.unwrap_or(p.unwrap_or(SigLevel::Required)),
        }),
    }
}

/// Extract the `SigLevel` value from pacman.conf text.
///
/// Handles `SigLevel = value` inside any `[section]`, comments, and
/// extra whitespace. Returns `None` when the option is absent.
pub fn siglevel_from_conf(conf: &str) -> Option<String> {
    for line in conf.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("siglevel") {
                let val = val.trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

/// Resolve the effective SigLevels for a pacman.conf document.
///
/// Falls back to pacman's default (`Required` for both) when the
/// option is absent. Returns an error for malformed values.
pub fn resolve_siglevels(conf: &str) -> Result<SigLevels, SigLevelError> {
    match siglevel_from_conf(conf) {
        Some(v) => parse_siglevel(&v),
        None => Ok(SigLevels {
            package: SigLevel::Required,
            database: SigLevel::Required,
        }),
    }
}

/// Render SigLevels in the canonical `SigLevel = ...` form.
pub fn render_siglevels(levels: &SigLevels) -> String {
    let mut parts = vec![levels.package.keyword().to_string()];
    if levels.database != levels.package {
        parts.push(format!("Database{}", levels.database.keyword()));
    }
    format!("SigLevel = {}", parts.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_bare_levels_apply_to_both() {
        let l = parse_siglevel("Optional").unwrap();
        assert_eq!(l.package, SigLevel::Optional);
        assert_eq!(l.database, SigLevel::Optional);
    }

    #[test]
    fn parse_database_prefix_overrides_db_only() {
        let l = parse_siglevel("Required DatabaseOptional").unwrap();
        assert_eq!(l.package, SigLevel::Required);
        assert_eq!(l.database, SigLevel::Optional);
    }

    #[test]
    fn last_token_wins() {
        let l = parse_siglevel("Never Required").unwrap();
        assert_eq!(l.package, SigLevel::Required);
    }

    #[test]
    fn database_only_value_defaults_package_to_required() {
        let l = parse_siglevel("DatabaseNever").unwrap();
        assert_eq!(l.package, SigLevel::Required);
        assert_eq!(l.database, SigLevel::Never);
    }

    #[test]
    fn rejects_unknown_token() {
        assert!(parse_siglevel("Required Bogus").is_err());
        assert!(parse_siglevel("databasefoo").is_err());
        assert!(parse_siglevel("").is_err());
    }

    #[test]
    fn extracts_from_conf_with_comments() {
        let conf = "[options]\n# SigLevel = Never\nSigLevel = Required DatabaseOptional\n\
                    [core]\nServer = https://example\n";
        assert_eq!(
            siglevel_from_conf(conf).as_deref(),
            Some("Required DatabaseOptional")
        );
    }

    #[test]
    fn missing_option_defaults_to_required() {
        let l = resolve_siglevels("[options]\n").unwrap();
        assert_eq!(l.package, SigLevel::Required);
        assert_eq!(l.database, SigLevel::Required);
    }

    #[test]
    fn render_roundtrip() {
        let l = parse_siglevel("Required DatabaseNever").unwrap();
        assert_eq!(render_siglevels(&l), "SigLevel = Required DatabaseNever");
        let l2 = parse_siglevel(&render_siglevels(&l)[10..]).unwrap();
        assert_eq!(l, l2);
    }
}
