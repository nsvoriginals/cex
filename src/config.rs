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
        cfg.database_url = std::env::var("DATABASE_URL")
            .map_err(|_| anyhow::anyhow!("DATABASE_URL not set"))?;
        Ok(cfg)
    }
}
