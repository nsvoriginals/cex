use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub bind_addr: String,
    pub symbols: Vec<String>,
    pub bot_symbols: Vec<String>,
    pub database_url: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0:8080".to_string(),
            symbols: vec![
                "BTC-INR".to_string(),
                "ETH-INR".to_string(),
                "SOL-INR".to_string(),
                "DOGE-INR".to_string(),
                "USDT-INR".to_string(),
                "EUR-USD".to_string(),
                "GBP-USD".to_string(),
                "USD-JPY".to_string(),
            ],
            bot_symbols: vec![
                "BTC-INR".to_string(),
                "ETH-INR".to_string(),
                "SOL-INR".to_string(),
                "DOGE-INR".to_string(),
                "USDT-INR".to_string(),
            ],
            database_url: String::new(),
        }
    }
}

impl AppConfig {
    pub fn from_env() -> anyhow::Result<Self> {
        let mut cfg = Self::default();
        if let Ok(addr) = std::env::var("CEX_BIND_ADDR") {
            cfg.bind_addr = addr;
        }
        if let Ok(symbols) = std::env::var("CEX_SYMBOLS") {
            cfg.symbols = symbols
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Ok(bot_symbols) = std::env::var("CEX_BOT_SYMBOLS") {
            cfg.bot_symbols = bot_symbols
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        let raw =
            std::env::var("DATABASE_URL").map_err(|_| anyhow::anyhow!("DATABASE_URL not set"))?;
        cfg.database_url = normalize_database_url(&raw);
        if cfg.database_url.is_empty() {
            return Err(anyhow::anyhow!("DATABASE_URL is empty after normalization"));
        }
        tracing::info!(host = %db_host(&cfg.database_url).unwrap_or_else(|| "(unparsed)".into()), "database target");
        Ok(cfg)
    }
}

/// Clean up a `DATABASE_URL` copied from a dashboard or a `.env` written on
/// Windows, then make it connectable by clients that cannot send TLS SNI.
///
/// Two real-world failure modes are handled here:
///   1. the value arrives wrapped in quotes and/or with a trailing `\r` (CRLF
///      `.env` files), which corrupts the hostname or the `sslmode` value;
///   2. Neon routes pooled connections by endpoint id. Clients that do not
///      send SNI must pass it explicitly as `options=endpoint%3D<id>`.
pub fn normalize_database_url(raw: &str) -> String {
    let cleaned = raw.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    if cleaned.is_empty() {
        return String::new();
    }

    let (base, query) = match cleaned.split_once('?') {
        Some((b, q)) => (b, Some(q)),
        None => (cleaned, None),
    };

    let params: Vec<(&str, Option<&str>)> = query
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (p, None),
        })
        .collect();
    let has = |name: &str| params.iter().any(|(k, _)| *k == name);

    let host = db_host(cleaned);
    let endpoint_id = host
        .as_deref()
        .filter(|h| h.ends_with(".neon.tech"))
        .and_then(|h| h.split('.').next())
        .filter(|id| id.starts_with("ep-"));

    let mut extra: Vec<String> = Vec::new();
    if let Some(id) = endpoint_id {
        if !params.iter().any(|(k, v)| {
            *k == "options"
                && v.is_some_and(|v| v.contains("endpoint=") || v.contains("endpoint%3D"))
        }) {
            extra.push(format!("options=endpoint%3D{id}"));
        }
        if !has("sslmode") {
            extra.push("sslmode=require".to_string());
        }
    }

    if extra.is_empty() {
        return cleaned.to_string();
    }
    let mut out = base.to_string();
    out.push('?');
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        out.push_str(q);
        out.push('&');
    }
    out.push_str(&extra.join("&"));
    out
}

/// Host portion of a `postgres://user:pass@host:port/db` URL, without credentials.
pub fn db_host(url: &str) -> Option<String> {
    let after_scheme = url.split_once("://")?.1;
    let authority = after_scheme.split(['/', '?']).next()?;
    let hostport = authority.rsplit('@').next()?;
    let host = hostport.split_once(':').map_or(hostport, |(h, _)| h);
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

/// Same URL with the host swapped for `new_host` (an IP literal), keeping user,
/// password, port, database and query intact. The Neon endpoint id is derived
/// from the *original* hostname, since an IP gives the server nothing to route on.
pub fn db_url_with_host(url: &str, new_host: &str) -> String {
    let cleaned = url.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    let (base, query) = match cleaned.split_once('?') {
        Some((b, q)) => (b.to_string(), Some(q.to_string())),
        None => (cleaned.to_string(), None),
    };

    let swapped = match base.find("://") {
        Some(scheme_end) => {
            let authority_start = scheme_end + 3;
            let authority_end = base[authority_start..]
                .find('/')
                .map_or(base.len(), |i| authority_start + i);
            let authority = &base[authority_start..authority_end];
            // authority is `[userinfo@]host[:port]`
            let userinfo_end = authority.rfind('@').map_or(0, |i| i + 1);
            let hostport = &authority[userinfo_end..];
            let new_authority = match hostport.split_once(':') {
                Some((_, port)) => format!("{}{new_host}:{port}", &authority[..userinfo_end]),
                None => format!("{}{new_host}", &authority[..userinfo_end]),
            };
            let mut out = String::with_capacity(base.len() + new_host.len());
            out.push_str(&base[..authority_start]);
            out.push_str(&new_authority);
            out.push_str(&base[authority_end..]);
            out
        }
        None => base.clone(),
    };

    let mut params: Vec<String> = query
        .as_deref()
        .unwrap_or("")
        .split('&')
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();

    let old_host = db_host(cleaned);
    if let Some(id) = old_host
        .as_deref()
        .filter(|h| h.ends_with(".neon.tech"))
        .and_then(|h| h.split('.').next())
        .filter(|id| id.starts_with("ep-"))
    {
        if !params.iter().any(|p| {
            p.starts_with("options=") && (p.contains("endpoint=") || p.contains("endpoint%3D"))
        }) {
            params.push(format!("options=endpoint%3D{id}"));
        }
        if !params.iter().any(|p| p.starts_with("sslmode=")) {
            params.push("sslmode=require".to_string());
        }
    }

    if params.is_empty() {
        swapped
    } else {
        format!("{swapped}?{}", params.join("&"))
    }
}

#[cfg(test)]
mod tests {
    use super::{db_host, db_url_with_host, normalize_database_url};

    const NEON: &str = "postgresql://user:pass@ep-spring-voice-b5ot2ciw-pooler.c-7.us-east-2.aws.neon.tech/neondb?sslmode=require";

    #[test]
    fn strips_quotes_and_cr() {
        let raw = format!("'{NEON}'\r");
        let out = normalize_database_url(&raw);
        assert!(out.starts_with("postgresql://user:pass@ep-spring"), "{out}");
        assert!(!out.contains('\r'), "{out}");
        assert!(!out.contains('\''), "{out}");
        assert_eq!(
            db_host(&out).as_deref(),
            Some("ep-spring-voice-b5ot2ciw-pooler.c-7.us-east-2.aws.neon.tech")
        );
    }

    #[test]
    fn adds_neon_endpoint_option() {
        let out = normalize_database_url(NEON);
        assert!(
            out.contains("options=endpoint%3Dep-spring-voice-b5ot2ciw-pooler"),
            "{out}"
        );
        assert!(out.contains("sslmode=require"), "{out}");
        // original params are preserved, exactly once
        assert_eq!(out.matches("sslmode=require").count(), 1, "{out}");
    }

    #[test]
    fn adds_sslmode_when_missing() {
        let out = normalize_database_url(
            "postgresql://u:p@ep-spring-voice-b5ot2ciw-pooler.c-7.us-east-2.aws.neon.tech/neondb",
        );
        assert!(out.contains("sslmode=require"), "{out}");
        assert!(out.contains("options=endpoint%3Dep-spring-voice-b5ot2ciw-pooler"));
    }

    #[test]
    fn leaves_existing_endpoint_option_alone() {
        let out = normalize_database_url(
            "postgresql://u:p@host.neon.tech/db?sslmode=require&options=endpoint%3Dep-abc123",
        );
        assert_eq!(out.matches("options=").count(), 1, "{out}");
        assert!(out.contains("ep-abc123"));
    }

    #[test]
    fn doubles_are_not_created_by_url_host_swap() {
        let once = normalize_database_url(NEON);
        let out = db_url_with_host(&once, "18.189.49.143");
        assert_eq!(out.matches("options=").count(), 1, "{out}");
    }

    #[test]
    fn non_neon_urls_are_only_trimmed() {
        let out = normalize_database_url(" postgresql://localhost:5432/cex \r");
        assert_eq!(out, "postgresql://localhost:5432/cex");
        assert!(!out.contains("options="));
    }

    #[test]
    fn host_extraction_skips_credentials_and_port() {
        assert_eq!(
            db_host("postgresql://me:s3cret@db.example.com:5432/x").as_deref(),
            Some("db.example.com")
        );
        assert_eq!(db_host("not a url"), None);
    }

    #[test]
    fn ip_fallback_url_keeps_credentials_and_neon_endpoint() {
        let out = db_url_with_host(NEON, "18.189.49.143");
        assert!(
            out.starts_with("postgresql://user:pass@18.189.49.143/neondb?"),
            "{out}"
        );
        assert!(
            out.contains("options=endpoint%3Dep-spring-voice-b5ot2ciw-pooler"),
            "{out}"
        );
        assert!(out.contains("sslmode=require"), "{out}");
        assert_eq!(out.matches("sslmode=require").count(), 1, "{out}");
    }

    #[test]
    fn ip_fallback_url_preserves_port() {
        let out = db_url_with_host(
            "postgresql://u:p@db.example.com:5433/app?sslmode=disable",
            "10.0.0.4",
        );
        assert_eq!(out, "postgresql://u:p@10.0.0.4:5433/app?sslmode=disable");
    }
}
