use sqlx::Row;
use sqlx::postgres::{PgPool, PgPoolOptions};

use crate::error::{ExchangeError, ExchangeResult};
use crate::orders::{Order, OrderStatus, OrderType};
use crate::trades::Trade;
use crate::types::{Side, Symbol, UserId};

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id            BIGSERIAL PRIMARY KEY,
    username      TEXT UNIQUE NOT NULL,
    password_hash TEXT        NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS orders (
    id            TEXT PRIMARY KEY,
    user_id       BIGINT      NOT NULL,
    symbol        TEXT        NOT NULL,
    side          TEXT        NOT NULL,
    order_type    TEXT        NOT NULL,
    price         BIGINT      NOT NULL,
    quantity      BIGINT      NOT NULL,
    remaining     BIGINT      NOT NULL,
    status        TEXT        NOT NULL,
    ts_ms         BIGINT      NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS orders_symbol_status_idx ON orders (symbol, status);
CREATE INDEX IF NOT EXISTS orders_user_idx ON orders (user_id, ts_ms DESC);

CREATE TABLE IF NOT EXISTS trades (
    id              TEXT PRIMARY KEY,
    symbol          TEXT   NOT NULL,
    maker_order_id  TEXT   NOT NULL,
    taker_order_id  TEXT   NOT NULL,
    taker_side      TEXT   NOT NULL,
    price           BIGINT NOT NULL,
    quantity        BIGINT NOT NULL,
    ts_ms           BIGINT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS trades_symbol_idx ON trades (symbol, ts_ms DESC);
"#;

#[derive(Clone, Debug)]
pub struct Db {
    pool: PgPool,
}

impl Db {
    pub async fn connect(url: &str) -> ExchangeResult<Self> {
        match Self::open(url).await {
            Ok(pool) => Ok(Self { pool }),
            Err(e) if is_resolver_failure(&e) => {
                let host = crate::config::db_host(url)
                    .ok_or_else(|| ExchangeError::Internal(format!("db connect: {e}")))?;
                tracing::warn!(%host, "system DNS could not resolve the database host; retrying via DNS-over-HTTPS");
                match resolve_host_doh(&host).await {
                    Some(ip) => {
                        let alt = crate::config::db_url_with_host(url, &ip);
                        tracing::debug!(
                            %host,
                            %ip,
                            params = %alt.split_once('?').map_or("", |(_, q)| q),
                            "connecting to database by address"
                        );
                        let pool = Self::open(&alt).await?;
                        Ok(Self { pool })
                    }
                    None => Err(e),
                }
            }
            Err(e) => Err(e),
        }
    }

    async fn open(url: &str) -> ExchangeResult<PgPool> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .acquire_timeout(std::time::Duration::from_secs(10))
            .connect(url)
            .await
            .map_err(|e| ExchangeError::Internal(format!("db connect: {e}")))?;

        sqlx::raw_sql(SCHEMA_SQL)
            .execute(&pool)
            .await
            .map_err(|e| ExchangeError::Internal(format!("db migrate: {e}")))?;

        Ok(pool)
    }

    pub async fn upsert_order(&self, order: &Order) -> ExchangeResult<()> {
        sqlx::query(
            "INSERT INTO orders (id,user_id,symbol,side,order_type,price,quantity,remaining,status,ts_ms) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) \
             ON CONFLICT (id) DO UPDATE SET \
               remaining = EXCLUDED.remaining, \
               status    = EXCLUDED.status, \
               updated_at = NOW()",
        )
        .bind(order.id.to_string())
        .bind(order.user_id as i64)
        .bind(&order.symbol)
        .bind(side_str(order.side))
        .bind(order_type_str(order.order_type))
        .bind(order.price as i64)
        .bind(order.quantity as i64)
        .bind(order.remaining as i64)
        .bind(order_status_str(order.status))
        .bind(order.timestamp as i64)
        .execute(&self.pool)
        .await
        .map_err(|e| ExchangeError::Internal(format!("upsert_order: {e}")))?;
        Ok(())
    }

    pub async fn insert_trade(&self, trade: &Trade) -> ExchangeResult<()> {
        sqlx::query(
            "INSERT INTO trades (id,symbol,maker_order_id,taker_order_id,taker_side,price,quantity,ts_ms) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO NOTHING",
        )
        .bind(trade.id.to_string())
        .bind(&trade.symbol)
        .bind(trade.maker_order_id.to_string())
        .bind(trade.taker_order_id.to_string())
        .bind(side_str(trade.taker_side))
        .bind(trade.price as i64)
        .bind(trade.quantity as i64)
        .bind(trade.timestamp as i64)
        .execute(&self.pool)
        .await
        .map_err(|e| ExchangeError::Internal(format!("insert_trade: {e}")))?;
        Ok(())
    }

    pub async fn load_open_orders(&self) -> ExchangeResult<Vec<Order>> {
        let rows = sqlx::query(
            "SELECT id,user_id,symbol,side,order_type,price,quantity,remaining,status,ts_ms \
             FROM orders WHERE status IN ('open','partially_filled') ORDER BY ts_ms ASC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExchangeError::Internal(format!("load_open_orders: {e}")))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.try_get("id").map_err(map_decode)?;
            let user_id: i64 = row.try_get("user_id").map_err(map_decode)?;
            let symbol: Symbol = row.try_get("symbol").map_err(map_decode)?;
            let side: String = row.try_get("side").map_err(map_decode)?;
            let otype: String = row.try_get("order_type").map_err(map_decode)?;
            let price: i64 = row.try_get("price").map_err(map_decode)?;
            let quantity: i64 = row.try_get("quantity").map_err(map_decode)?;
            let remaining: i64 = row.try_get("remaining").map_err(map_decode)?;
            let status: String = row.try_get("status").map_err(map_decode)?;
            let ts_ms: i64 = row.try_get("ts_ms").map_err(map_decode)?;

            out.push(Order {
                id: parse_u128(&id)?,
                user_id: user_id as UserId,
                symbol,
                side: parse_side(&side)?,
                order_type: parse_order_type(&otype)?,
                price: price as u64,
                quantity: quantity as u64,
                remaining: remaining as u64,
                status: parse_order_status(&status)?,
                timestamp: ts_ms as u64,
            });
        }
        Ok(out)
    }

    pub async fn create_user(&self, username: &str, password_hash: &str) -> ExchangeResult<UserId> {
        let row =
            sqlx::query("INSERT INTO users (username, password_hash) VALUES ($1, $2) RETURNING id")
                .bind(username)
                .bind(password_hash)
                .fetch_one(&self.pool)
                .await
                .map_err(|e| match &e {
                    sqlx::Error::Database(db) if db.constraint() == Some("users_username_key") => {
                        ExchangeError::Conflict("username already taken".into())
                    }
                    _ => ExchangeError::Internal(format!("create_user: {e}")),
                })?;
        let id: i64 = row.try_get("id").map_err(map_decode)?;
        Ok(id as UserId)
    }

    pub async fn find_user_by_username(
        &self,
        username: &str,
    ) -> ExchangeResult<Option<(UserId, String)>> {
        let row = sqlx::query("SELECT id, password_hash FROM users WHERE username = $1")
            .bind(username)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ExchangeError::Internal(format!("find_user: {e}")))?;
        match row {
            Some(r) => {
                let id: i64 = r.try_get("id").map_err(map_decode)?;
                let hash: String = r.try_get("password_hash").map_err(map_decode)?;
                Ok(Some((id as UserId, hash)))
            }
            None => Ok(None),
        }
    }

    pub async fn orders_for_user(&self, user_id: UserId, limit: i64) -> ExchangeResult<Vec<Order>> {
        let rows = sqlx::query(
            "SELECT id,user_id,symbol,side,order_type,price,quantity,remaining,status,ts_ms \
             FROM orders WHERE user_id = $1 ORDER BY ts_ms DESC LIMIT $2",
        )
        .bind(user_id as i64)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExchangeError::Internal(format!("orders_for_user: {e}")))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.try_get("id").map_err(map_decode)?;
            let user_id: i64 = row.try_get("user_id").map_err(map_decode)?;
            let symbol: Symbol = row.try_get("symbol").map_err(map_decode)?;
            let side: String = row.try_get("side").map_err(map_decode)?;
            let otype: String = row.try_get("order_type").map_err(map_decode)?;
            let price: i64 = row.try_get("price").map_err(map_decode)?;
            let quantity: i64 = row.try_get("quantity").map_err(map_decode)?;
            let remaining: i64 = row.try_get("remaining").map_err(map_decode)?;
            let status: String = row.try_get("status").map_err(map_decode)?;
            let ts_ms: i64 = row.try_get("ts_ms").map_err(map_decode)?;

            out.push(Order {
                id: parse_u128(&id)?,
                user_id: user_id as UserId,
                symbol,
                side: parse_side(&side)?,
                order_type: parse_order_type(&otype)?,
                price: price as u64,
                quantity: quantity as u64,
                remaining: remaining as u64,
                status: parse_order_status(&status)?,
                timestamp: ts_ms as u64,
            });
        }
        Ok(out)
    }

    pub async fn order_owner(&self, order_id: u128) -> ExchangeResult<Option<UserId>> {
        let row = sqlx::query("SELECT user_id FROM orders WHERE id = $1")
            .bind(order_id.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| ExchangeError::Internal(format!("order_owner: {e}")))?;
        match row {
            Some(r) => {
                let uid: i64 = r.try_get("user_id").map_err(map_decode)?;
                Ok(Some(uid as UserId))
            }
            None => Ok(None),
        }
    }

    pub async fn recent_trades(&self, symbol: &str, limit: i64) -> ExchangeResult<Vec<Trade>> {
        let rows = sqlx::query(
            "SELECT id,symbol,maker_order_id,taker_order_id,taker_side,price,quantity,ts_ms \
             FROM trades WHERE symbol = $1 ORDER BY ts_ms DESC LIMIT $2",
        )
        .bind(symbol)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| ExchangeError::Internal(format!("recent_trades: {e}")))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: String = row.try_get("id").map_err(map_decode)?;
            let symbol: Symbol = row.try_get("symbol").map_err(map_decode)?;
            let maker: String = row.try_get("maker_order_id").map_err(map_decode)?;
            let taker: String = row.try_get("taker_order_id").map_err(map_decode)?;
            let side: String = row.try_get("taker_side").map_err(map_decode)?;
            let price: i64 = row.try_get("price").map_err(map_decode)?;
            let quantity: i64 = row.try_get("quantity").map_err(map_decode)?;
            let ts_ms: i64 = row.try_get("ts_ms").map_err(map_decode)?;
            out.push(Trade {
                id: parse_u128(&id)?,
                symbol,
                maker_order_id: parse_u128(&maker)?,
                taker_order_id: parse_u128(&taker)?,
                taker_side: parse_side(&side)?,
                price: price as u64,
                quantity: quantity as u64,
                timestamp: ts_ms as u64,
            });
        }
        Ok(out)
    }

    pub async fn last_price(&self, symbol: &str) -> ExchangeResult<Option<u64>> {
        let row =
            sqlx::query("SELECT price FROM trades WHERE symbol = $1 ORDER BY ts_ms DESC LIMIT 1")
                .bind(symbol)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| ExchangeError::Internal(format!("last_price: {e}")))?;
        match row {
            Some(r) => {
                let p: i64 = r.try_get("price").map_err(map_decode)?;
                Ok(Some(p as u64))
            }
            None => Ok(None),
        }
    }

    pub async fn max_ids(&self) -> ExchangeResult<(u128, u128)> {
        let row = sqlx::query("SELECT COALESCE(MAX(id::numeric), 0)::text AS m FROM orders")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| ExchangeError::Internal(format!("max order id: {e}")))?;
        let max_order: String = row.try_get("m").map_err(map_decode)?;

        let row = sqlx::query("SELECT COALESCE(MAX(id::numeric), 0)::text AS m FROM trades")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| ExchangeError::Internal(format!("max trade id: {e}")))?;
        let max_trade: String = row.try_get("m").map_err(map_decode)?;

        Ok((parse_u128(&max_order)?, parse_u128(&max_trade)?))
    }
}

fn map_decode(e: sqlx::Error) -> ExchangeError {
    ExchangeError::Internal(format!("decode: {e}"))
}

/// True when the failure is name resolution rather than auth/TLS/schema.
fn is_resolver_failure(e: &ExchangeError) -> bool {
    let msg = e.to_string().to_ascii_lowercase();
    msg.contains("no such host")
        || msg.contains("failed to lookup address")
        || msg.contains("name resolution")
        || msg.contains("name_not_found")
        || msg.contains("temporary failure")
}

/// Resolve `host` to an IPv4 address using public DNS-over-HTTPS, for machines
/// whose local resolver refuses or drops the query (seen with Neon endpoint
/// hostnames behind ISP routers). Returns None when both resolvers fail.
async fn resolve_host_doh(host: &str) -> Option<String> {
    const RESOLVERS: [&str; 2] = [
        "https://cloudflare-dns.com/dns-query",
        "https://dns.google/resolve",
    ];

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;

    for endpoint in RESOLVERS {
        let url = format!("{endpoint}?name={host}&type=A");
        let resp = client
            .get(&url)
            .header("accept", "application/dns-json")
            .send()
            .await;
        let Ok(resp) = resp else { continue };
        let Ok(json) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let Some(answers) = json.get("Answer").and_then(|a| a.as_array()) else {
            continue;
        };
        for ans in answers {
            let is_a = ans.get("type").and_then(|t| t.as_u64()) == Some(1);
            let data = ans.get("data").and_then(|d| d.as_str()).unwrap_or("");
            if is_a && data.chars().all(|c| c.is_ascii_digit() || c == '.') && data.contains('.') {
                return Some(data.to_string());
            }
        }
    }
    None
}

fn parse_u128(s: &str) -> ExchangeResult<u128> {
    s.parse::<u128>()
        .map_err(|e| ExchangeError::Internal(format!("u128 parse '{s}': {e}")))
}

fn side_str(s: Side) -> &'static str {
    match s {
        Side::Buy => "buy",
        Side::Sell => "sell",
    }
}

fn parse_side(s: &str) -> ExchangeResult<Side> {
    match s {
        "buy" => Ok(Side::Buy),
        "sell" => Ok(Side::Sell),
        _ => Err(ExchangeError::Internal(format!("bad side: {s}"))),
    }
}

fn order_type_str(t: OrderType) -> &'static str {
    match t {
        OrderType::Market => "market",
        OrderType::Limit => "limit",
        OrderType::Ioc => "ioc",
        OrderType::Fok => "fok",
        OrderType::PostOnly => "postonly",
    }
}

fn parse_order_type(t: &str) -> ExchangeResult<OrderType> {
    match t {
        "market" => Ok(OrderType::Market),
        "limit" => Ok(OrderType::Limit),
        "ioc" => Ok(OrderType::Ioc),
        "fok" => Ok(OrderType::Fok),
        "postonly" => Ok(OrderType::PostOnly),
        _ => Err(ExchangeError::Internal(format!("bad order_type: {t}"))),
    }
}

fn order_status_str(s: OrderStatus) -> &'static str {
    match s {
        OrderStatus::Open => "open",
        OrderStatus::PartiallyFilled => "partially_filled",
        OrderStatus::Filled => "filled",
        OrderStatus::Cancelled => "cancelled",
        OrderStatus::Rejected => "rejected",
    }
}

fn parse_order_status(s: &str) -> ExchangeResult<OrderStatus> {
    match s {
        "open" => Ok(OrderStatus::Open),
        "partially_filled" => Ok(OrderStatus::PartiallyFilled),
        "filled" => Ok(OrderStatus::Filled),
        "cancelled" => Ok(OrderStatus::Cancelled),
        "rejected" => Ok(OrderStatus::Rejected),
        _ => Err(ExchangeError::Internal(format!("bad status: {s}"))),
    }
}
