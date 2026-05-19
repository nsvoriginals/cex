import {
    api,
    connectWs,
    getToken,
    getUser,
    clearSession,
    fmtPrice,
    fmtQty,
    fmtTime,
    priceSymbol,
    nameFor,
} from '/js/api.js';
import {
    createPriceChart,
    loadCryptoCandles,
    bucketTime,
    isCryptoInr,
    configureSeriesForSymbol,
} from '/js/chart.js';

if (!getToken()) location.replace('/auth.html');

const user = getUser();
const state = {
    symbol: null,
    symbols: [],
    side: 'buy',
    orderType: 'limit',
    bids: [],
    asks: [],
    lastPrice: null,
    prevLast: null,
    trades: [],
    myOrders: [],
    ws: null,
    tickers: new Map(),
    timeframe: '5m',
    chart: null,
    series: null,
    chartPoints: new Map(),
};

const el = {
    symbolSelector: document.getElementById('symbol-selector'),
    statLast: document.getElementById('stat-last'),
    statChange: document.getElementById('stat-change'),
    statBid: document.getElementById('stat-bid'),
    statAsk: document.getElementById('stat-ask'),
    statSpread: document.getElementById('stat-spread'),
    wsInd: document.getElementById('ws-ind'),
    wsText: document.getElementById('ws-text'),
    username: document.getElementById('username-label'),
    avatar: document.getElementById('avatar'),
    signout: document.getElementById('signout'),
    obSymbol: document.getElementById('ob-symbol'),
    asksList: document.getElementById('asks-list'),
    bidsList: document.getElementById('bids-list'),
    obLast: document.getElementById('ob-last'),
    obSpread: document.getElementById('ob-spread-val'),
    chartSymbol: document.getElementById('chart-symbol'),
    chartName: document.getElementById('chart-name'),
    chartPrice: document.getElementById('chart-price'),
    chartChange: document.getElementById('chart-change'),
    chartTimeframes: document.getElementById('chart-timeframes'),
    chartHost: document.getElementById('chart-host'),
    formSymbol: document.getElementById('form-symbol'),
    sideToggle: document.getElementById('side-toggle'),
    typePills: document.getElementById('type-pills'),
    priceInput: document.getElementById('price'),
    priceRow: document.getElementById('price-row'),
    qtyInput: document.getElementById('quantity'),
    totalInput: document.getElementById('total'),
    submitOrder: document.getElementById('submit-order'),
    submitLabel: document.getElementById('submit-label'),
    formError: document.getElementById('form-error'),
    formOk: document.getElementById('form-ok'),
    tradesList: document.getElementById('trades-list'),
    ordersList: document.getElementById('orders-list'),
    ordersMeta: document.getElementById('orders-meta'),
};

el.username.textContent = user?.username ?? 'guest';
el.avatar.textContent = (user?.username ?? '·').charAt(0).toUpperCase();

el.signout.addEventListener('click', () => {
    clearSession();
    location.replace('/auth.html');
});

el.sideToggle.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-side]');
    if (!btn) return;
    state.side = btn.dataset.side;
    for (const b of el.sideToggle.querySelectorAll('button')) {
        b.classList.toggle('active', b.dataset.side === state.side);
    }
    el.submitLabel.textContent = state.side === 'buy' ? 'Buy' : 'Sell';
    el.submitOrder.classList.toggle('buy', state.side === 'buy');
    el.submitOrder.classList.toggle('sell', state.side === 'sell');
});

el.typePills.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-type]');
    if (!btn) return;
    state.orderType = btn.dataset.type;
    for (const b of el.typePills.querySelectorAll('button')) {
        b.classList.toggle('active', b.dataset.type === state.orderType);
    }
    const noPrice = state.orderType === 'market';
    el.priceRow.style.opacity = noPrice ? '0.4' : '1';
    el.priceInput.disabled = noPrice;
    if (noPrice) el.priceInput.value = '';
    updateTotal();
});

el.chartTimeframes.addEventListener('click', async (e) => {
    const btn = e.target.closest('button[data-tf]');
    if (!btn) return;
    state.timeframe = btn.dataset.tf;
    for (const b of el.chartTimeframes.querySelectorAll('button')) {
        b.classList.toggle('active', b.dataset.tf === state.timeframe);
    }
    await reloadChart();
});

function updateTotal() {
    const p = parseFloat(el.priceInput.value) || 0;
    const q = parseFloat(el.qtyInput.value) || 0;
    const sym = priceSymbol(state.symbol);
    el.totalInput.value = p && q ? `${sym}${fmtPrice(p * q, state.symbol)}` : '—';
}

el.priceInput.addEventListener('input', updateTotal);
el.qtyInput.addEventListener('input', updateTotal);

function ensureChart() {
    if (!state.chart) {
        const built = createPriceChart(el.chartHost);
        if (built) {
            state.chart = built.chart;
            state.series = built.series;
        }
    }
}

async function reloadChart() {
    ensureChart();
    if (!state.series) return;
    configureSeriesForSymbol(state.series, state.symbol);

    let points = [];
    if (isCryptoInr(state.symbol)) {
        const usdInr = state.tickers.get('USDT-INR')?.last ?? 83.5;
        const candles = await loadCryptoCandles(state.symbol, state.timeframe);
        if (candles && candles.length) {
            points = candles.map((c) => ({ time: c.time, value: c.close * usdInr }));
        }
    }

    if (!points.length) {
        const cached = state.chartPoints.get(state.symbol) ?? [];
        points = cached;
    }

    if (!points.length) {
        const t = state.tickers.get(state.symbol);
        if (t) {
            const seed = bucketTime(Math.floor(t.updated_at / 1000), state.timeframe);
            points = [{ time: seed, value: t.last }];
        }
    }

    state.chartPoints.set(state.symbol, points);
    state.series.setData(points);
    if (state.chart) {
        state.chart.timeScale().fitContent();
    }
}

function pushChartPoint(symbol, value, tsMs) {
    if (!state.series || symbol !== state.symbol) return;
    const time = bucketTime(Math.floor(tsMs / 1000), state.timeframe);
    const points = state.chartPoints.get(symbol) ?? [];
    const last = points[points.length - 1];
    if (last && last.time === time) {
        last.value = value;
        state.series.update({ time, value });
    } else {
        points.push({ time, value });
        if (points.length > 1000) points.shift();
        state.series.update({ time, value });
    }
    state.chartPoints.set(symbol, points);
}

function renderOrderbook() {
    const sym = priceSymbol(state.symbol);
    const maxSum = (rows) => {
        let acc = 0;
        let max = 0;
        for (const r of rows) { acc += r.quantity; max = Math.max(max, acc); }
        return max || 1;
    };

    const renderSide = (rows, side, container) => {
        const max = maxSum(rows);
        let acc = 0;
        container.innerHTML = rows.map((r) => {
            acc += r.quantity;
            const pct = (acc / max) * 100;
            return `
                <div class="ob-row ${side}" data-price="${r.price}">
                    <span class="bar" style="width: ${pct}%"></span>
                    <span class="price">${sym}${fmtPrice(r.price, state.symbol)}</span>
                    <span class="qty">${fmtQty(r.quantity)}</span>
                    <span class="total">${fmtQty(acc)}</span>
                </div>
            `;
        }).join('');
        for (const row of container.querySelectorAll('.ob-row')) {
            row.addEventListener('click', () => {
                if (state.orderType !== 'market') {
                    el.priceInput.value = row.dataset.price;
                    updateTotal();
                }
            });
        }
    };

    renderSide(state.asks.slice(0, 14), 'ask', el.asksList);
    renderSide(state.bids.slice(0, 14), 'bid', el.bidsList);

    const topBid = state.bids[0]?.price ?? null;
    const topAsk = state.asks[0]?.price ?? null;
    const spread = (topBid !== null && topAsk !== null) ? topAsk - topBid : null;

    const bidTxt = topBid !== null ? `${sym}${fmtPrice(topBid, state.symbol)}` : '—';
    const askTxt = topAsk !== null ? `${sym}${fmtPrice(topAsk, state.symbol)}` : '—';
    const spreadTxt = spread !== null ? `${sym}${fmtPrice(spread, state.symbol)}` : '—';

    el.statBid.textContent = bidTxt;
    el.statAsk.textContent = askTxt;
    el.statSpread.textContent = spreadTxt;
    el.obSpread.textContent = spreadTxt;

    const ticker = state.tickers.get(state.symbol);
    const tickerLast = ticker?.last;
    const displayLast = tickerLast ?? state.lastPrice;

    if (displayLast !== null && displayLast !== undefined) {
        const txt = `${sym}${fmtPrice(displayLast, state.symbol)}`;
        const direction = state.prevLast === null || state.lastPrice === null
            ? null
            : state.lastPrice > state.prevLast ? 'up' : state.lastPrice < state.prevLast ? 'down' : null;
        el.obLast.textContent = txt;
        el.obLast.className = `last ${direction ?? ''}`.trim();
        el.statLast.textContent = txt;
        el.statLast.className = `value ${direction ?? ''}`.trim() || 'value';
        el.chartPrice.textContent = txt;
        el.chartPrice.className = `chart-price ${direction ?? ''}`.trim();
    } else {
        el.obLast.textContent = '—';
        el.obLast.className = 'last';
        el.statLast.textContent = '—';
        el.statLast.className = 'value';
        el.chartPrice.textContent = '—';
        el.chartPrice.className = 'chart-price';
    }

    if (ticker && ticker.change_24h_pct !== undefined && ticker.change_24h_pct !== null) {
        const v = ticker.change_24h_pct;
        const sign = v > 0 ? '+' : '';
        const cls = v > 0 ? 'up' : v < 0 ? 'down' : '';
        const txt = `${sign}${v.toFixed(2)}% 24h`;
        el.chartChange.textContent = txt;
        el.chartChange.className = `chart-change ${cls}`;
        el.statChange.textContent = `${sign}${v.toFixed(2)}%`;
        el.statChange.className = `value ${cls}`;
    } else {
        el.chartChange.textContent = '—';
        el.chartChange.className = 'chart-change';
        el.statChange.textContent = '—';
        el.statChange.className = 'value';
    }
}

function renderTrades() {
    if (!state.trades.length) {
        el.tradesList.innerHTML = '<div class="empty">No trades yet.</div>';
        return;
    }
    const sym = priceSymbol(state.symbol);
    el.tradesList.innerHTML = state.trades.slice(0, 80).map((t) => `
        <div class="feed-row ${t.taker_side}">
            <span class="price">${sym}${fmtPrice(t.price, state.symbol)}</span>
            <span class="qty">${fmtQty(t.quantity)}</span>
            <span class="time">${fmtTime(t.timestamp)}</span>
        </div>
    `).join('');
}

function renderOrders() {
    const orders = state.myOrders;
    el.ordersMeta.textContent = orders.length ? `${orders.length} total` : '—';

    if (!orders.length) {
        el.ordersList.innerHTML = '<div class="empty">No orders yet.</div>';
        return;
    }

    el.ordersList.innerHTML = orders.slice(0, 60).map((o) => {
        const isOpen = o.status === 'open' || o.status === 'partially_filled';
        const sym = priceSymbol(o.symbol);
        return `
            <div class="order-row">
                <div class="top">
                    <span><span class="side ${o.side}">${o.side}</span> <span class="symbol">${o.symbol}</span></span>
                    <span style="color: var(--mute); font-size: 12px; text-transform: uppercase; letter-spacing: 0.08em; font-weight: 700;">${o.order_type}</span>
                </div>
                <div class="meta">
                    <span>${o.price ? `${sym}${fmtPrice(o.price, o.symbol)}` : 'mkt'} · ${fmtQty(o.remaining)}/${fmtQty(o.quantity)}</span>
                    <span class="status ${o.status}">${o.status.replace('_', ' ')}</span>
                </div>
                ${isOpen ? `<button class="cancel-btn" data-cancel="${o.id}" data-symbol="${o.symbol}">Cancel</button>` : ''}
            </div>
        `;
    }).join('');

    for (const btn of el.ordersList.querySelectorAll('.cancel-btn')) {
        btn.addEventListener('click', async () => {
            btn.disabled = true;
            try {
                await api.cancelOrder(btn.dataset.symbol, btn.dataset.cancel);
                await refreshMyOrders();
            } catch (e) {
                showError(e.message);
                btn.disabled = false;
            }
        });
    }
}

function showError(msg) {
    el.formError.textContent = msg;
    el.formError.classList.add('show');
    el.formOk.classList.remove('show');
    setTimeout(() => el.formError.classList.remove('show'), 4500);
}

function showOk(msg) {
    el.formOk.textContent = msg;
    el.formOk.classList.add('show');
    el.formError.classList.remove('show');
    setTimeout(() => el.formOk.classList.remove('show'), 3500);
}

document.getElementById('order-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    el.submitOrder.disabled = true;
    try {
        const body = {
            symbol: state.symbol,
            side: state.side,
            type: state.orderType,
            quantity: parseInt(el.qtyInput.value, 10),
        };
        if (state.orderType !== 'market') {
            body.price = parseInt(el.priceInput.value, 10);
        }
        const result = await api.placeOrder(body);
        const filled = result.trades.reduce((a, t) => a + t.quantity, 0);
        showOk(filled ? `Order #${result.order.id} placed, ${fmtQty(filled)} filled` : `Order #${result.order.id} on the book`);
        el.qtyInput.value = '';
        updateTotal();
        await refreshMyOrders();
    } catch (err) {
        showError(err.message);
    } finally {
        el.submitOrder.disabled = false;
    }
});

async function refreshMyOrders() {
    try {
        const res = await api.myOrders(100);
        state.myOrders = res.orders;
        renderOrders();
    } catch (e) {
        if (e.status === 401) {
            clearSession();
            location.replace('/auth.html');
        }
    }
}

async function loadSnapshot(symbol) {
    state.symbol = symbol;
    el.obSymbol.textContent = symbol;
    el.formSymbol.textContent = symbol;
    el.chartSymbol.textContent = symbol;
    el.chartName.textContent = nameFor(symbol);
    const [ob, tr] = await Promise.all([
        api.orderbook(symbol, 20),
        api.trades(symbol, 60),
    ]);
    state.bids = ob.bids;
    state.asks = ob.asks;
    state.prevLast = state.lastPrice;
    state.lastPrice = ob.last_price;
    state.trades = tr.trades;
    renderOrderbook();
    renderTrades();
    await reloadChart();
}

async function loadTickers() {
    try {
        const res = await api.tickers();
        for (const t of res.tickers) state.tickers.set(t.symbol, t);
        renderOrderbook();
    } catch (_) {}
}

function setWsStatus(live, text) {
    el.wsInd.classList.toggle('live', !!live);
    el.wsText.textContent = text;
}

function connect() {
    setWsStatus(false, 'connecting');
    const ws = connectWs();
    state.ws = ws;

    ws.addEventListener('open', () => {
        setWsStatus(true, 'live');
        ws.send(JSON.stringify({ action: 'auth', token: getToken() }));
        ws.send(JSON.stringify({ action: 'subscribe', channel: 'ticker' }));
        if (state.symbol) {
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'orderbook', symbol: state.symbol }));
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'trades', symbol: state.symbol }));
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'me' }));
        }
    });

    ws.addEventListener('message', (ev) => {
        try {
            const msg = JSON.parse(ev.data);
            if (msg.channel === 'orderbook_update' && msg.symbol === state.symbol) {
                state.bids = msg.bids;
                state.asks = msg.asks;
                state.prevLast = state.lastPrice;
                state.lastPrice = msg.last_price;
                renderOrderbook();
            } else if (msg.channel === 'trade' && msg.symbol === state.symbol) {
                state.trades.unshift(msg.trade);
                if (state.trades.length > 200) state.trades.length = 200;
                renderTrades();
                pushChartPoint(state.symbol, msg.trade.price, msg.trade.timestamp);
            } else if (msg.channel === 'order_update') {
                refreshMyOrders();
            } else if (msg.channel === 'ticker_update' && msg.ticker) {
                state.tickers.set(msg.ticker.symbol, msg.ticker);
                if (msg.ticker.symbol === state.symbol) {
                    renderOrderbook();
                    pushChartPoint(state.symbol, msg.ticker.last, msg.ticker.updated_at);
                }
            }
        } catch (_) {}
    });

    ws.addEventListener('close', () => {
        setWsStatus(false, 'reconnecting');
        setTimeout(connect, 1500);
    });

    ws.addEventListener('error', () => ws.close());
}

async function bootstrap() {
    try {
        const { symbols } = await api.symbols();
        if (!symbols.length) {
            alert('No markets configured');
            return;
        }
        state.symbols = symbols;
        el.symbolSelector.innerHTML = symbols.map((s) => `<option value="${s}">${s}</option>`).join('');
        el.symbolSelector.addEventListener('change', async () => {
            const next = el.symbolSelector.value;
            if (state.ws && state.ws.readyState === 1 && state.symbol) {
                state.ws.send(JSON.stringify({ action: 'unsubscribe', channel: 'orderbook', symbol: state.symbol }));
                state.ws.send(JSON.stringify({ action: 'unsubscribe', channel: 'trades', symbol: state.symbol }));
            }
            await loadSnapshot(next);
            if (state.ws && state.ws.readyState === 1) {
                state.ws.send(JSON.stringify({ action: 'subscribe', channel: 'orderbook', symbol: next }));
                state.ws.send(JSON.stringify({ action: 'subscribe', channel: 'trades', symbol: next }));
            }
        });

        await loadTickers();
        await loadSnapshot(symbols[0]);
        await refreshMyOrders();
        connect();
    } catch (e) {
        if (e.status === 401) {
            clearSession();
            location.replace('/auth.html');
            return;
        }
        showError(`Failed to load: ${e.message}`);
    }
}

bootstrap();
