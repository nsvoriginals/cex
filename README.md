# दलाल Street (Dalal Street) — CEX

A small, self-contained central limit order book (CLOB) exchange written in Rust, with a vanilla-JavaScript trading terminal, PostgreSQL persistence, live WebSocket market data, and a built-in price simulator.

The project is built for learning how an exchange works end-to-end: order intake, price-time matching, trade generation, persistence, market-data fan-out, authentication, and a browser UI. It is **not** intended for real money.

- Repository: <https://github.com/nsvoriginals/cex>
- Package: `cex` v0.1.0
- Language/edition: Rust 2024 (`rustc 1.98` used for the numbers below)
- Backend: Tokio + Axum 0.7 + SQLx 0.8 (PostgreSQL)
- Frontend: vanilla ES modules, hash routing, Lightweight Charts, GSAP
- Tests: 23 passing (9 unit + 14 integration)
- Benchmarks: 2 Criterion benchmarks (results below)

---

## Table of contents

1. [What it does](#what-it-does)
2. [Screens and routes](#screens-and-routes)
3. [Architecture](#architecture)
4. [Matching engine semantics](#matching-engine-semantics)
5. [Order types](#order-types)
6. [Markets and price feeds](#markets-and-price-feeds)
7. [Data model and persistence](#data-model-and-persistence)
8. [HTTP API](#http-api)
9. [WebSocket protocol](#websocket-protocol)
10. [Configuration](#configuration)
11. [Running locally](#running-locally)
12. [Docker](#docker)
13. [Testing](#testing)
14. [Benchmarks](#benchmarks)
15. [Project layout](#project-layout)
16. [Design decisions and trade-offs](#design-decisions-and-trade-offs)
17. [Reliability fixes in this revision](#reliability-fixes-in-this-revision)
18. [Limitations / not production-ready](#limitations--not-production-ready)

---

## What it does

- Maintains an in-memory limit order book per symbol.
- Matches incoming orders using **price-time priority**.
- Supports **market, limit, IOC, FOK, and post-only** orders.
- Emits executions with maker/taker IDs, price, quantity, side, and timestamp.
- Persists users, orders, and trades to PostgreSQL; recreates open orders and ID counters on restart.
- Streams public market data and private order updates over a single `/ws` endpoint.
- Serves a static SPA from the same Axum server (landing page, auth, trading terminal).
- Seeds live prices from Binance (crypto) and an FX rates API, with automatic mock fallbacks.
- Runs a bot simulator that creates two-sided liquidity so the book is never empty.

### Default markets

| Symbol | Quote | Source |
|---|---|---|
| `BTC-INR` | INR | Binance `BTCUSDT` × USD/INR |
| `ETH-INR` | INR | Binance `ETHUSDT` × USD/INR |
| `SOL-INR` | INR | Binance `SOLUSDT` × USD/INR |
| `DOGE-INR` | INR | Binance `DOGEUSDT` × USD/INR |
| `USDT-INR` | INR | open.er-api.com USD→INR |
| `EUR-USD` | USD | open.er-api.com (inverted EUR rate) |
| `GBP-USD` | USD | open.er-api.com (inverted GBP rate) |
| `USD-JPY` | JPY | open.er-api.com USD→JPY |

Bot liquidity runs on the five INR markets by default.

> **Price units:** order prices and quantities are integer `u64` values. The engine does not use floating-point arithmetic. The frontend formats integers for display (INR values are whole rupees; USD/GBP/EUR are shown with four decimals; JPY with two on charts).

---

## Screens and routes

The frontend is a hash-routed SPA (`/#/`, `/#/auth`, `/#/trade`).

| Route | View | Behaviour |
|---|---|---|
| `/` | Landing | Hero, live market rows, sparklines, marquee, animated sections. Opens a public WebSocket for tickers. |
| `/auth` | Authentication | Login/register tabs, client-side hints, JWT session stored in `localStorage`. Redirects to `/trade` when already signed in. |
| `/trade` | Trading terminal | Order book, chart, recent trades, my orders, order form, live status indicator. Requires a token. |

Deep links are guarded: an unauthenticated visit to `/trade` is redirected to `/auth` before the terminal is painted, and an authenticated visit to `/auth` is redirected to `/trade`.

The terminal supports:

- Symbol switching with live order-book/trade resubscription.
- Click-to-fill from an order-book row.
- Quick-fill sizes (25/50/75/Max) against visible depth.
- Live trading chart with 1m / 5m / 15m / 1h timeframes.
- Cancel buttons for open or partially filled orders.
- Reconnect with backoff when the WebSocket closes.
- Responsive layout and GSAP entrance/scroll animations (all animations degrade gracefully if the CDNs are unavailable).

---

## Architecture

```
                         ┌──────────────────────────────┐
                         │          Browser SPA         │
                         │  landing / auth / terminal   │
                         └──────────────┬───────────────┘
                                        │ HTTP + WebSocket
                         ┌──────────────▼───────────────┐
                         │         Axum server          │
                         │  routes · auth · ws · static │
                         └───────┬──────────────┬───────┘
                                 │              │
                    ┌────────────▼───┐   ┌──────▼────────────┐
                    │  AppState      │   │  broadcast channel │
                    │  engine: Mutex │   │  MarketEvent       │
                    │  db: PgPool    │   └──────▲────────────┘
                    │  jwt config    │          │
                    └───────┬────────┘          │
                            │                   │
             ┌──────────────▼───────┐   ┌───────┴────────────┐
             │   MatchingEngine     │   │  services.rs       │
             │  HashMap<Symbol,     │◄──│  place / cancel    │
             │    OrderBook>        │   │  persist + publish │
             └──────────┬───────────┘   └───────▲────────────┘
                        │                       │
        ┌───────────────▼──────────────┐  ┌─────┴─────────────┐
        │ OrderBook                    │  │ Background tasks  │
        │ BTreeMap<Price, PriceLevel>  │  │ feed.rs  sim.rs   │
        │ order_index HashMap          │  └───────────────────┘
        └───────────────┬──────────────┘
                        │
                 ┌──────▼──────┐
                 │ PostgreSQL  │
                 │ users       │
                 │ orders      │
                 │ trades      │
                 └─────────────┘
```

Key runtime components:

- **`src/main.rs`** — loads config, connects the DB, hydrates open orders / last prices / ID floors, starts feeds and the simulator, mounts routes, serves static files, handles Ctrl-C/SIGTERM.
- **`src/engine/matching_engine.rs`** — owns all books and tickers, validates orders, allocates IDs, snapshots depth, and exposes symbol/ticker state.
- **`src/orderbook/book.rs` + `level.rs`** — the actual CLOB data structures and matching loop.
- **`src/services.rs`** — the transactional boundary: match under the engine lock, persist taker/makers/trades, then publish events.
- **`src/api/*`** — Axum handlers, DTOs, routing, auth extractor, WebSocket fan-out.
- **`src/feed.rs`** — Binance/FX polling and mock fallbacks.
- **`src/sim.rs`** — bot that places passive pairs, aggressive limits, and market orders.
- **`src/db.rs`** — schema bootstrap, CRUD helpers, and DNS-over-HTTPS fallback for Neon resolver failures.

---

## Matching engine semantics

### Data structures

- `MatchingEngine` keeps `HashMap<Symbol, OrderBook>` plus an insertion-ordered `symbol_order` vector, so `/v1/symbols` and ticker snapshots are stable across runs.
- `OrderBook`:
  - `bids: BTreeMap<Price, PriceLevel>` — best bid is the **last** key.
  - `asks: BTreeMap<Price, PriceLevel>` — best ask is the **first** key.
  - `order_index: HashMap<OrderId, (Side, Price)>` — O(1) lookup for cancellation.
  - `last_price`.
- `PriceLevel`:
  - `total_quantity` — maintained incrementally so depth snapshots are O(depth).
  - `orders: VecDeque<Order>` — FIFO time priority.

### Matching loop

1. Validate quantity > 0 and, for limit/post-only, price > 0.
2. Allocate an order ID and build the order.
3. For post-only: reject if the order would cross the best opposite price.
4. For FOK: sum eligible liquidity; reject the whole order if it cannot fill completely.
5. Repeatedly take the best opposite level while the order remains and the price crosses:
   - Fill against the oldest order at that level first.
   - Emit one `Trade` per maker fill.
   - Decrement maker remaining and level total quantity.
   - Remove filled makers from the level and order index.
   - Remove empty levels.
   - Update `last_price` to the traded price.
6. Final status:
   - `filled` when remaining is zero.
   - `partially_filled` when some quantity executed but not all.
   - `open` otherwise.
7. Residual handling:
   - `market`, `ioc`, `fok` → cancel the unfilled remainder.
   - `limit`, `postonly` → rest the remainder at its limit price.

### Complexity

- Best bid/ask: `O(log n)`.
- Insert resting order: `O(log n)` map lookup + amortized `O(1)` deque append.
- Cancel: `O(log n)` map/level lookup + `O(k)` scan within the price level.
- Snapshot depth `d`: `O(d)`.
- Matching: proportional to the number of price levels and makers touched.

---

## Order types

| Type | Rests? | Can cross? | Behaviour |
|---|---|---|---|
| `market` | No | Yes | Sweeps the book at any price, cancels the unfilled remainder. |
| `limit` | Yes | Yes | Crosses eligible prices, then rests the remainder. |
| `ioc` | No | Yes | Immediate-or-cancel; fills what it can and cancels the rest. |
| `fok` | No | Yes | Fill-or-kill; rejected unless the full quantity is immediately available. |
| `postonly` | Yes | No | Rejected if it would cross; otherwise rests as a maker. |

Statuses: `open`, `partially_filled`, `filled`, `cancelled`, `rejected`.

Request order types use lowercase JSON values: `"market"`, `"limit"`, `"ioc"`, `"fok"`, `"postonly"`.

---

## Markets and price feeds

### Crypto

- Polls `GET https://api.binance.com/api/v3/ticker/24hr?symbols=[...]` every **5 seconds**.
- Converts USD prices to INR using the live `USDT-INR` ticker.
- Uses Binance's 24h change/high/low/volume directly.
- After 3 consecutive failures, switches to a random-walk mock feed.

### Forex

- Polls `GET https://open.er-api.com/v6/latest/USD` every **60 seconds**.
- Derives `USDT-INR`, `USD-JPY`, `EUR-USD = 1 / USD→EUR`, `GBP-USD = 1 / USD→GBP`.
- Tracks session open/high/low and reports change relative to the session open.
- After 3 consecutive failures, switches to a gentle mock feed around reference rates (`USDT-INR ≈ 88.60`, `EUR-USD ≈ 1.0820`, `GBP-USD ≈ 1.2740`, `USD-JPY ≈ 152.40`).

### Mock crypto

- Runs every **3 seconds** if Binance is unavailable.
- Random walk bounded to 0.5×–2× the reference price.
- Re-reads `USDT-INR` every tick, so it stays consistent with the forex feed.

### Liquidity bot

- Runs every **900 ms** across `CEX_BOT_SYMBOLS`.
- 70% passive two-sided limit pairs, 22% aggressive crossing limits, 8% market orders.
- Keeps at most 30 live orders per symbol and cancels the oldest when full.
- Sizes orders to roughly ₹50,000–₹15,00,000 notional.

All feeds publish `TickerUpdate` events and update the engine ticker map. The matching engine rounds ticker prices to integers to set `last_price`; the chart and tape use the raw `f64` ticker.

---

## Data model and persistence

PostgreSQL is the system of record. The schema is created automatically on startup (`CREATE TABLE IF NOT EXISTS`) and is safe to run repeatedly.

### `users`

| Column | Type | Notes |
|---|---|---|
| `id` | `BIGSERIAL PK` | user ID |
| `username` | `TEXT UNIQUE NOT NULL` | 3–32 chars, `[A-Za-z0-9_-]` |
| `password_hash` | `TEXT NOT NULL` | Argon2id PHC string |
| `created_at` | `TIMESTAMPTZ` | default `NOW()` |

### `orders`

| Column | Type | Notes |
|---|---|---|
| `id` | `TEXT PK` | `u128` serialized as decimal text |
| `user_id` | `BIGINT` | no foreign key (bot user `0` is synthetic) |
| `symbol` | `TEXT` | e.g. `BTC-INR` |
| `side` | `TEXT` | `buy` / `sell` |
| `order_type` | `TEXT` | `market`, `limit`, `ioc`, `fok`, `postonly` |
| `price` | `BIGINT` | integer quote units |
| `quantity` | `BIGINT` | original quantity |
| `remaining` | `BIGINT` | open quantity |
| `status` | `TEXT` | `open` … `rejected` |
| `ts_ms` | `BIGINT` | exchange timestamp, Unix ms |
| `created_at` / `updated_at` | `TIMESTAMPTZ` | DB bookkeeping |

Indexes: `(symbol, status)` and `(user_id, ts_ms DESC)`.

### `trades`

| Column | Type |
|---|---|
| `id` | `TEXT PK` (`u128` decimal) |
| `symbol` | `TEXT` |
| `maker_order_id` / `taker_order_id` | `TEXT` |
| `taker_side` | `TEXT` |
| `price` / `quantity` | `BIGINT` |
| `ts_ms` | `BIGINT` |
| `created_at` | `TIMESTAMPTZ` |

Index: `(symbol, ts_ms DESC)`.

### Startup recovery

1. Load all `open` / `partially_filled` orders ordered by `ts_ms`.
2. Re-seed each into the in-memory book.
3. Load the last trade price per symbol.
4. Compute `MAX(id)` across orders and trades and set the engine's ID floors.

---

## HTTP API

Base URL: `http://<CEX_BIND_ADDR>` (default `0.0.0.0:8080`; `.env.example` uses `127.0.0.1:8088`).

Authenticated endpoints expect:

```http
Authorization: Bearer <jwt>
```

| Method | Path | Auth | Description |
|---|---|---|---|
| `GET` | `/health` | — | `{ "status": "ok" }` |
| `POST` | `/auth/register` | — | Create a user, return a JWT. |
| `POST` | `/auth/login` | — | Verify credentials, return a JWT. |
| `GET` | `/v1/symbols` | — | `{ "symbols": [...] }` in configured order. |
| `GET` | `/v1/ticker` | — | `{ "tickers": [...] }` in configured symbol order. |
| `POST` | `/v1/orders` | Yes | Place an order. |
| `DELETE` | `/v1/orders/:symbol/:order_id` | Yes | Cancel your order. |
| `GET` | `/v1/orderbook/:symbol?depth=20` | — | Snapshot bids/asks (depth capped at 500). |
| `GET` | `/v1/trades/:symbol?limit=50` | — | Recent trades (limit clamped 1–500). |
| `GET` | `/v1/me/orders?limit=100` | Yes | Your orders (limit clamped 1–500). |
| `GET` | `/ws` | — | WebSocket upgrade. |

### Register / login

```json
POST /auth/register
{ "username": "rakesh_j", "password": "at-least-8-chars" }

200 OK
{ "token": "<jwt>", "user_id": 1, "username": "rakesh_j" }
```

Errors use the shape:

```json
{ "error": "human readable message" }
```

Common statuses: `400` validation/rejection, `401` missing/invalid token, `403` not your order, `404` unknown symbol/order, `409` username taken, `500` internal/DB.

### Place an order

```json
POST /v1/orders
Authorization: Bearer <jwt>

{
  "symbol": "BTC-INR",
  "side": "buy",
  "type": "limit",
  "quantity": 2,
  "price": 8000000
}
```

Response:

```json
{
  "order": {
    "id": 42,
    "user_id": 1,
    "symbol": "BTC-INR",
    "side": "buy",
    "order_type": "limit",
    "price": 8000000,
    "quantity": 2,
    "remaining": 0,
    "status": "filled",
    "timestamp": 1760000000000
  },
  "trades": [
    {
      "id": 17,
      "symbol": "BTC-INR",
      "maker_order_id": 12,
      "taker_order_id": 42,
      "taker_side": "buy",
      "price": 8000000,
      "quantity": 2,
      "timestamp": 1760000000000
    }
  ]
}
```

Market orders may omit `price` (defaults to `0`). Limit/post-only require `price > 0`.

### Cancel an order

```http
DELETE /v1/orders/BTC-INR/42
Authorization: Bearer <jwt>

{ "order": { "...": "...", "status": "cancelled" } }
```

Cancellation verifies ownership against the database before touching the book.

### Order-book snapshot

```json
GET /v1/orderbook/BTC-INR?depth=20

{
  "symbol": "BTC-INR",
  "bids": [{ "price": 7999000, "quantity": 10 }],
  "asks": [{ "price": 8001000, "quantity": 4 }],
  "last_price": 8000000
}
```

Bids are sorted high → low; asks low → high.

---

## WebSocket protocol

Connect once to `/ws`. The server sends a welcome message immediately:

```json
{ "channel": "welcome", "symbols": ["BTC-INR", "ETH-INR"] }
```

### Client → server

```json
{ "action": "subscribe", "channel": "ticker" }
{ "action": "subscribe", "channel": "orderbook", "symbol": "BTC-INR" }
{ "action": "subscribe", "channel": "trades", "symbol": "BTC-INR" }
{ "action": "subscribe", "channel": "me" }
{ "action": "unsubscribe", "channel": "orderbook", "symbol": "BTC-INR" }
{ "action": "auth", "token": "<jwt>" }
{ "action": "ping" }
```

Subscribing to `orderbook` or `ticker` triggers an immediate snapshot before live updates.

### Server → client

All events are internally tagged with `channel`:

```json
{ "channel": "ticker_update", "ticker": { "...": "..." } }
{ "channel": "orderbook_update", "symbol": "BTC-INR", "bids": [], "asks": [], "last_price": 8000000 }
{ "channel": "trade", "symbol": "BTC-INR", "trade": { "...": "..." } }
{ "channel": "order_update", "user_id": 1, "order": { "...": "..." } }
{ "channel": "auth_ok", "user_id": 1 }
{ "channel": "auth_error" }
{ "channel": "pong" }
{ "channel": "error", "message": "bad message" }
{ "channel": "lagged" }
```

Private `order_update` events are only delivered to a connection subscribed to `me` **and** authenticated as the order owner. The broadcast channel capacity is 1024; slow clients receive `lagged` and continue.

---

## Configuration

Configuration comes from environment variables, optionally loaded from `.env`.

| Variable | Required | Default | Description |
|---|---|---|---|
| `DATABASE_URL` | **Yes** | — | PostgreSQL URL. Quotes/CRLF are stripped; Neon endpoints get `sslmode=require` and `options=endpoint%3D…` automatically. |
| `JWT_SECRET` | **Yes** | — | JWT signing secret, minimum 16 characters. |
| `JWT_TTL_HOURS` | No | `168` | Token lifetime in hours. |
| `CEX_BIND_ADDR` | No | `0.0.0.0:8080` | HTTP listen address. |
| `CEX_SYMBOLS` | No | 8 default markets | Comma-separated market list. |
| `CEX_BOT_SYMBOLS` | No | 5 INR markets | Symbols the simulator trades. |
| `CEX_WEB_DIR` | No | `./web` if present | Directory for static SPA files. |
| `RUST_LOG` | No | `info,cex=debug` | `tracing` filter. |

`.env.example`:

```dotenv
DATABASE_URL=postgresql://user:pass@host/dbname?sslmode=require
CEX_BIND_ADDR=127.0.0.1:8088
CEX_SYMBOLS=BTC-INR,ETH-INR,SOL-INR,DOGE-INR,USDT-INR,EUR-USD,GBP-USD,USD-JPY
CEX_BOT_SYMBOLS=BTC-INR,ETH-INR,SOL-INR,DOGE-INR,USDT-INR
RUST_LOG=info,cex=debug
JWT_SECRET=change-me-use-openssl-rand-base64-32
JWT_TTL_HOURS=168
```

Generate a real secret with:

```bash
openssl rand -base64 32
```

### Database URL handling

`src/config.rs` normalises common copy/paste problems:

- trims whitespace, wrapping quotes, and trailing `\r`;
- preserves existing query parameters;
- for `*.neon.tech` hosts, adds `options=endpoint%3D<endpoint-id>` and `sslmode=require` when missing;
- can rewrite the host to an IP while keeping credentials/port/query.

`src/db.rs` additionally retries via DNS-over-HTTPS (Cloudflare/Google) when the OS resolver fails, which is useful behind restrictive routers.

---

## Running locally

### Prerequisites

- Rust 1.88+ (edition 2024).
- PostgreSQL 13+ (local, Docker, or a Neon account).
- A modern browser.

### Steps

```bash
git clone https://github.com/nsvoriginals/cex.git
cd cex
cp .env.example .env
# edit DATABASE_URL and JWT_SECRET
cargo run
```

Open <http://127.0.0.1:8088> (or the address in `CEX_BIND_ADDR`).

The database schema and indexes are created automatically on first start. No migration tool is required.

### Release build

```bash
cargo build --release
./target/release/cex
```

### Serving the frontend

If `CEX_WEB_DIR` is set, that directory is served. Otherwise the server looks for `./web` relative to the working directory. Unknown non-API paths fall back to `web/index.html`, which is what the hash router expects.

---

## Docker

The Dockerfile uses a multi-stage build:

- Build stage: `rust:1.88-slim-bookworm`, compiles `--release --locked`, strips the binary.
- Runtime stage: `debian:bookworm-slim`, installs CA certificates and `tini`, runs as a non-root `cex` user (UID/GID 1000).
- Exposes port `8088`.

```bash
docker build -t cex .
docker run --rm -p 8088:8088 \
  -e DATABASE_URL='postgresql://...' \
  -e JWT_SECRET='replace-with-a-long-random-secret' \
  cex
```

The image includes `web/` at `/app/web` and sets `CEX_WEB_DIR=/app/web`.

---

## Testing

```bash
cargo test --all-targets
cargo clippy --all-targets
cargo fmt --all -- --check
```

Current status on this machine:

- **9 unit tests** — database URL normalisation, quote/CR stripping, Neon endpoint options, host extraction, IP fallback URL rewriting.
- **14 integration tests** — resting limits, price-time priority, partial fills and later completion, cancellation, post-only, FOK, IOC, market sweeps on both sides, empty-book market cancellation, invalid orders, stable symbol ordering, partially-filled maker cancellation.

```
test result: ok. 9 passed; 0 failed
test result: ok. 14 passed; 0 failed
```

`cargo clippy --all-targets` and `cargo fmt --check` are clean.

---

## Benchmarks

Two Criterion 0.5 benchmarks live in `benches/matching_bench.rs`. They measure the pure in-memory engine; PostgreSQL, HTTP, JSON, and WebSocket overhead are excluded.

Run them with:

```bash
cargo bench --bench matching_bench
```

To save a baseline and compare later:

```bash
cargo bench --bench matching_bench -- --save-baseline before
cargo bench --bench matching_bench -- --baseline before
```

### Benchmark definitions

| Benchmark | What it measures |
|---|---|
| `process_100k_orders` | Creates a fresh `MatchingEngine`, then places 100,000 alternating buy/sell limit orders (100 qty each) across 100 price levels per side. Includes construction, validation, matching, resting, ID allocation, and snapshots. |
| `cancel_100k_orders` | Builds an `OrderBook` with 100,000 resting buy orders across 50 price levels, then cancels all 100,000 by ID. Measures index + level removal. |

### Measured results

Environment:

- CPU: Intel Core i5-3470S @ 2.90 GHz (4 cores)
- RAM: 15.9 GB
- OS: Windows 10 Enterprise
- Rust: `rustc 1.98.1` / `cargo 1.98.1`
- Criterion: 100 samples, 3 s warm-up, release profile

| Benchmark | Lower | **Median** | Upper | Throughput (median) | Per operation |
|---|---:|---:|---:|---:|---:|
| `process_100k_orders` | 78.940 ms | **80.010 ms** | 81.277 ms | ≈ **1.25 M orders/s** | ≈ **0.80 µs/order** |
| `cancel_100k_orders` | 53.109 ms | **54.617 ms** | 56.687 ms | ≈ **1.83 M cancels/s** | ≈ **0.55 µs/cancel** |

Outliers: 4/100 high-mild for each benchmark. These numbers are machine-dependent and should be treated as an order-of-magnitude reference, not a guarantee. A previous run on the same machine measured ~103 ms and ~75 ms respectively, so expect ±20–30% run-to-run variance on this hardware.

The benchmark intentionally includes engine/order-book construction each iteration, so the reported time is for the whole workload, not just steady-state matching.

---

## Project layout

```
.
├── Cargo.toml                  # crate metadata, dependencies, Criterion bench
├── Cargo.lock
├── Dockerfile                  # multi-stage release image
├── .dockerignore
├── .env.example
├── benches/
│   └── matching_bench.rs       # 100k order + 100k cancel benchmarks
├── src/
│   ├── main.rs                 # bootstrap, recovery, servers, shutdown
│   ├── lib.rs                  # public library surface
│   ├── config.rs               # env config + DB URL normalisation
│   ├── db.rs                   # schema, queries, DoH fallback
│   ├── auth.rs                 # Argon2, JWT, AuthUser extractor
│   ├── error.rs                # ExchangeError -> HTTP response
│   ├── services.rs             # match + persist + publish
│   ├── feed.rs                 # Binance, FX, mock feeds
│   ├── sim.rs                  # liquidity bot
│   ├── api/
│   │   ├── mod.rs
│   │   ├── routes.rs           # Axum router + CORS/trace + static fallback
│   │   ├── state.rs            # AppState
│   │   ├── handlers.rs         # market/order endpoints
│   │   ├── auth_handlers.rs    # register/login
│   │   ├── dto.rs              # request/response types
│   │   └── ws.rs               # WebSocket subscriptions
│   ├── engine/
│   │   ├── mod.rs
│   │   └── matching_engine.rs  # books, tickers, snapshots, validation
│   ├── orderbook/
│   │   ├── mod.rs
│   │   ├── book.rs             # BTreeMap books, matching orchestration
│   │   └── level.rs            # FIFO price level
│   ├── orders/
│   │   ├── mod.rs
│   │   ├── order.rs
│   │   ├── order_type.rs
│   │   └── status.rs
│   ├── trades/
│   │   ├── mod.rs
│   │   └── trade.rs
│   └── types/
│       ├── mod.rs
│       └── common.rs           # Price, Quantity, IDs, Side, Symbol
├── tests/
│   └── matching_engine.rs      # 14 integration tests
└── web/
    ├── index.html              # SPA shell, CDN scripts, stylesheets
    ├── css/
    │   ├── base.css
    │   ├── landing.css
    │   ├── auth.css
    │   └── trade.css
    └── js/
        ├── app.js              # view mounting + page transitions
        ├── router.js           # hash router
        ├── api.js              # fetch wrapper, session, formatting
        ├── chart.js            # Lightweight Charts + sparklines
        ├── cursor.js           # custom pointer
        ├── stores/
        │   └── auth.js         # auth/session store
        └── views/
            ├── landing.js
            ├── auth.js
            └── trade.js
```

---

## Design decisions and trade-offs

- **Integer-only engine.** Prices and quantities are `u64`, avoiding floating-point comparison bugs in the hot path. The display layer handles formatting.
- **BTreeMap + VecDeque.** Best-price access and level removal are logarithmic; FIFO order within a level is O(1).
- **Single engine mutex.** All matching is serialised by one `tokio::sync::Mutex`. This keeps invariants simple and makes price-time priority deterministic. It is not a horizontally scalable design.
- **Persist under the engine lock.** Matching and all resulting database writes happen while the lock is held, so a slower write cannot overwrite a newer maker state. The cost is that DB latency is on the critical path; a production system would use an event log / sequenced writer instead.
- **Event fan-out via `tokio::broadcast`.** Cheap and simple, with a 1024-event buffer. Slow clients get a `lagged` marker rather than blocking the exchange.
- **Read-through recovery.** The DB is the source of truth for open orders and ID floors; there is no separate snapshot format.
- **Static SPA served by Axum.** One process, one port, no build step or Node toolchain.
- **JWT in localStorage.** Simple for a demo; production should prefer HttpOnly cookies or short-lived tokens with refresh/rotation.
- **CORS is fully open.** Convenient for local development; lock it down for deployment.

---

## Reliability fixes in this revision

The following bugs were found and corrected while preparing this README:

- **Stale DB writes under concurrency** — placement and cancellation now persist their results while holding the engine lock, preventing an older maker snapshot from landing after a newer fill.
- **Stable symbol ordering** — `MatchingEngine` now keeps an insertion-order list; `/v1/symbols` and `/v1/ticker` no longer return random `HashMap` order.
- **Forex failure counter never reset** — three failures spread over hours could permanently switch a healthy feed to mock mode; the counter now resets on every successful response.
- **Forex 24h stats were per-tick** — change/high/low now track a session open and running extremes instead of the previous 60-second tick.
- **Mock crypto frozen USD/INR rate** — the mock feed cached the first `USDT-INR` value; it now refreshes every tick, so it stays aligned with the forex feed.
- **Non-positive JWT subject accepted** — the auth extractor now rejects `sub <= 0`.
- **Duplicate order-book rows on symbol switch** — the terminal cleared its row maps but not the DOM; it now clears both and ignores stale async snapshots/chart responses.
- **Stale Recent Trades tab** — trades arriving while the My Orders tab was open are now rendered when switching back.
- **CDN failure crashes** — auth mode switching and landing scroll animations now guard against missing `gsap` / `ScrollTrigger`.
- **Rapid navigation timer stacking** — queued page transitions replace their destination instead of rendering multiple views.
- **Deep-link auth flash** — `/trade` is no longer painted before the unauthenticated redirect to `/auth`.
- **Clippy/format cleanliness** — collapsed nested conditionals, removed needless borrows, documented constructor arity, and formatted the entire crate.

---

## Limitations / not production-ready

This is a learning project. It deliberately omits things a real venue needs:

- No account balances, positions, deposits, withdrawals, fees, or settlement.
- No self-trade prevention; a user can match their own resting order.
- No risk limits, rate limiting, or abuse protection.
- No order-amend endpoint (cancel + replace only).
- No deterministic replay/event log; DB writes are the recovery path.
- No horizontal scaling, sharding, or cross-process matching.
- No market-data sequence numbers or gap recovery beyond `lagged`.
- No TLS termination in-process (put it behind a reverse proxy).
- No fiat/crypto decimals; all units are integers.
- No migration framework; schema changes require manual SQL.
- The simulator and feeds are best-effort; upstream outages fall back to synthetic prices.
- Icons/fonts/charting/GSAP are loaded from public CDNs, so the UI needs internet access for full visuals.

Use at your own risk. Not financial advice. Not for real money.
