import {
    api,
    connectWs,
    getToken,
    fmtPrice,
    fmtQty,
    fmtTime,
    priceSymbol,
    nameFor,
} from '../api.js';
import {
    createPriceChart,
    loadCryptoCandles,
    bucketTime,
    isCryptoInr,
    configureSeriesForSymbol,
    drawIn,
} from '../chart.js';

const MAX_FEED_ROWS = 80;
const MAX_CHART_POINTS = 1000;

export class TradeView {
    constructor(authStore) {
        this.authStore = authStore;
        this.destroyed = false;
        this.reconnectTimer = null;
        this.state = {
            symbol: null,
            symbols: [],
            side: 'buy',
            orderType: 'limit',
            bids: [],
            asks: [],
            lastPrice: null,
            lastShown: null,
            trades: [],
            myOrders: [],
            ws: null,
            tickers: new Map(),
            tickerHistory: new Map(),
            timeframe: '5m',
            chart: null,
            series: null,
            chartPoints: new Map(),
        };
        this.obRows = { ask: new Map(), bid: new Map() };
        this.tradesReset = true;
        this.chartReveal = null;
    }

    render() {
        return `
            <div class="trade-shell">
                <nav class="trade-top">
                    <a href="/" class="brand" data-link>
                        <span class="devanagari">दलाल</span>
                        <span>Street</span>
                    </a>

                    <div class="center">
                        <select class="symbol-selector" id="symbol-selector"></select>
                        <div class="stats">
                            <div class="stat"><span class="label">Last</span><span class="value" id="stat-last">—</span></div>
                            <div class="stat"><span class="label">24h</span><span class="value" id="stat-change">—</span></div>
                            <div class="stat"><span class="label">Bid</span><span class="value up" id="stat-bid">—</span></div>
                            <div class="stat"><span class="label">Ask</span><span class="value down" id="stat-ask">—</span></div>
                            <div class="stat"><span class="label">Spread</span><span class="value" id="stat-spread">—</span></div>
                        </div>
                    </div>

                    <div class="right">
                        <div class="ws-indicator" id="ws-ind">
                            <span class="led"></span>
                            <span id="ws-text">connecting</span>
                        </div>
                        <div class="user-chip">
                            <span class="avatar" id="avatar">·</span>
                            <span id="username-label">—</span>
                        </div>
                        <button class="signout" id="signout">Sign out</button>
                    </div>
                </nav>

                <div class="trade-body">
                    <section class="panel" id="orderbook">
                        <div class="panel-head">
                            <h3>Order Book</h3>
                            <span class="meta" id="ob-symbol">—</span>
                        </div>
                        <div class="ob-cols">
                            <span>Price</span>
                            <span>Qty</span>
                            <span>Total</span>
                        </div>
                        <div class="ob-asks" id="asks-list"></div>
                        <div class="ob-spread">
                            <div>
                                <div class="last" id="ob-last">—</div>
                                <div class="small">Last</div>
                            </div>
                            <div style="text-align: right;">
                                <div id="ob-spread-val" class="spread-val">—</div>
                                <div class="small">Spread</div>
                            </div>
                        </div>
                        <div class="ob-bids" id="bids-list"></div>
                    </section>

                    <section class="center-stack">
                        <div class="panel" id="chart-panel">
                            <div class="panel-head chart-head">
                                <div class="chart-left">
                                    <h3 id="chart-symbol">—</h3>
                                    <span class="chart-name" id="chart-name">—</span>
                                </div>
                                <div class="chart-right">
                                    <span class="chart-price" id="chart-price">—</span>
                                    <span class="chart-change" id="chart-change">—</span>
                                </div>
                                <div class="chart-timeframes" id="chart-timeframes">
                                    <button class="tf" data-tf="1m">1m</button>
                                    <button class="tf active" data-tf="5m">5m</button>
                                    <button class="tf" data-tf="15m">15m</button>
                                    <button class="tf" data-tf="1h">1h</button>
                                </div>
                            </div>
                            <div class="chart-host chart-reveal" id="chart-host"></div>
                        </div>

                        <div class="panel" id="bottom-tabs">
                            <div class="tabs-head">
                                <div class="tabs" id="bottom-tab-toggle">
                                    <button class="tab active" data-tab="trades">Recent Trades</button>
                                    <button class="tab" data-tab="orders">My Orders <span class="count" id="my-orders-count"></span></button>
                                </div>
                                <span class="meta" id="bottom-meta">live</span>
                            </div>
                            <div class="tab-pane active" id="tab-trades">
                                <div class="feed-cols">
                                    <span>Price</span>
                                    <span>Qty</span>
                                    <span>Time</span>
                                </div>
                                <div class="tab-body" id="trades-list"></div>
                            </div>
                            <div class="tab-pane" id="tab-orders">
                                <div class="tab-body" id="orders-list"></div>
                            </div>
                        </div>
                    </section>

                    <section class="panel" id="order-form-panel">
                        <div class="panel-head">
                            <h3>Place Order</h3>
                            <span class="meta" id="form-symbol">—</span>
                        </div>
                        <form id="order-form">
                            <div class="form-ok" id="form-ok"></div>
                            <div class="form-error" id="form-error"></div>
                            <div class="side-toggle" id="side-toggle">
                                <button type="button" class="buy active" data-side="buy">Buy</button>
                                <button type="button" class="sell" data-side="sell">Sell</button>
                            </div>
                            <div class="type-pills" id="type-pills">
                                <button type="button" class="active" data-type="limit">Limit</button>
                                <button type="button" data-type="market">Market</button>
                                <button type="button" data-type="ioc">IOC</button>
                                <button type="button" data-type="fok">FOK</button>
                                <button type="button" data-type="postonly">Post-Only</button>
                            </div>
                            <div class="input-row" id="price-row">
                                <label>Price</label>
                                <input type="number" id="price" min="1" step="1" placeholder="0">
                            </div>
                            <div class="input-row">
                                <label>Quantity</label>
                                <input type="number" id="quantity" min="1" step="1" placeholder="0" required>
                            </div>
                            <div class="input-row">
                                <label>Total</label>
                                <input type="text" id="total" disabled placeholder="—">
                            </div>
                            <div class="quick-fills" id="quick-fills">
                                <button type="button" data-pct="25">25%</button>
                                <button type="button" data-pct="50">50%</button>
                                <button type="button" data-pct="75">75%</button>
                                <button type="button" data-pct="100">Max</button>
                            </div>
                            <button type="submit" class="submit buy" id="submit-order">
                                <span id="submit-label">Buy</span>
                            </button>
                            <div class="form-hint">Click any order book row to autofill its price. Quick fills size against visible book depth.</div>
                        </form>
                    </section>
                </div>
            </div>
        `;
    }

    mount(container) {
        this.root = container;
        this.el = {
            symbolSelector: container.querySelector('#symbol-selector'),
            statLast: container.querySelector('#stat-last'),
            statChange: container.querySelector('#stat-change'),
            statBid: container.querySelector('#stat-bid'),
            statAsk: container.querySelector('#stat-ask'),
            statSpread: container.querySelector('#stat-spread'),
            wsInd: container.querySelector('#ws-ind'),
            wsText: container.querySelector('#ws-text'),
            username: container.querySelector('#username-label'),
            avatar: container.querySelector('#avatar'),
            signout: container.querySelector('#signout'),
            obSymbol: container.querySelector('#ob-symbol'),
            asksList: container.querySelector('#asks-list'),
            bidsList: container.querySelector('#bids-list'),
            obLast: container.querySelector('#ob-last'),
            obSpread: container.querySelector('#ob-spread-val'),
            chartSymbol: container.querySelector('#chart-symbol'),
            chartName: container.querySelector('#chart-name'),
            chartPrice: container.querySelector('#chart-price'),
            chartChange: container.querySelector('#chart-change'),
            chartTimeframes: container.querySelector('#chart-timeframes'),
            chartHost: container.querySelector('#chart-host'),
            formSymbol: container.querySelector('#form-symbol'),
            sideToggle: container.querySelector('#side-toggle'),
            typePills: container.querySelector('#type-pills'),
            priceInput: container.querySelector('#price'),
            priceRow: container.querySelector('#price-row'),
            qtyInput: container.querySelector('#quantity'),
            totalInput: container.querySelector('#total'),
            submitOrder: container.querySelector('#submit-order'),
            submitLabel: container.querySelector('#submit-label'),
            formError: container.querySelector('#form-error'),
            formOk: container.querySelector('#form-ok'),
            tradesList: container.querySelector('#trades-list'),
            ordersList: container.querySelector('#orders-list'),
            ordersMeta: container.querySelector('#my-orders-count'),
            tabTrades: container.querySelector('#tab-trades'),
            tabOrders: container.querySelector('#tab-orders'),
            bottomTabs: container.querySelector('#bottom-tab-toggle'),
            orderbook: container.querySelector('#orderbook'),
        };

        const user = this.authStore.getUser();
        this.el.username.textContent = user?.username ?? 'guest';
        this.el.avatar.textContent = (user?.username ?? '·').charAt(0).toUpperCase();

        this.bindEvents(container);
        this.animateEntrance();
        this.bootstrap();
    }

    animateEntrance() {
        if (typeof gsap === 'undefined') return;

        // One coherent entrance: panels settle, then form controls resolve.
        // Shared ease + stagger keeps the whole surface moving together.
        const tl = gsap.timeline({ defaults: { ease: 'expo.out', clearProps: 'transform,opacity' } });
        tl.from('.trade-top .brand', { x: -24, opacity: 0, duration: 0.7 }, 0)
            .from('.trade-top .center', { y: 16, opacity: 0, duration: 0.7 }, 0.05)
            .from('.trade-top .right > *', { y: 16, opacity: 0, stagger: 0.06, duration: 0.55 }, 0.1)
            .from('.panel', { y: 26, opacity: 0, stagger: 0.08, duration: 0.8 }, 0.15)
            .from('#order-form .side-toggle', { y: 14, opacity: 0, duration: 0.5 }, 0.45)
            .from('#order-form .type-pills button', { y: 10, opacity: 0, stagger: 0.04, duration: 0.4 }, 0.5)
            .from('#order-form .input-row', { y: 14, opacity: 0, stagger: 0.05, duration: 0.45 }, 0.55)
            .from('#order-form .quick-fills button', { y: 10, opacity: 0, stagger: 0.04, duration: 0.4 }, 0.6)
            .from('#order-form .submit', { y: 14, opacity: 0, duration: 0.45 }, 0.68);
    }

    bindEvents(container) {
        this.el.signout.addEventListener('click', () => {
            this.authStore.logout();
            window.navigate('/auth');
        });

        this.el.sideToggle.addEventListener('click', (e) => {
            const btn = e.target.closest('button[data-side]');
            if (!btn) return;
            this.state.side = btn.dataset.side;
            for (const b of this.el.sideToggle.querySelectorAll('button')) {
                b.classList.toggle('active', b.dataset.side === this.state.side);
            }
            this.el.submitLabel.textContent = this.state.side === 'buy' ? 'Buy' : 'Sell';
            this.el.submitOrder.classList.toggle('buy', this.state.side === 'buy');
            this.el.submitOrder.classList.toggle('sell', this.state.side === 'sell');
            this.updateTotal();
        });

        this.el.typePills.addEventListener('click', (e) => {
            const btn = e.target.closest('button[data-type]');
            if (!btn) return;
            this.state.orderType = btn.dataset.type;
            for (const b of this.el.typePills.querySelectorAll('button')) {
                b.classList.toggle('active', b.dataset.type === this.state.orderType);
            }
            const noPrice = this.state.orderType === 'market';
            this.el.priceRow.classList.toggle('muted', noPrice);
            this.el.priceInput.disabled = noPrice;
            if (noPrice) this.el.priceInput.value = '';
            this.updateTotal();
        });

        this.el.chartTimeframes.addEventListener('click', async (e) => {
            const btn = e.target.closest('button[data-tf]');
            if (!btn) return;
            this.state.timeframe = btn.dataset.tf;
            for (const b of this.el.chartTimeframes.querySelectorAll('button')) {
                b.classList.toggle('active', b.dataset.tf === this.state.timeframe);
            }
            this.tradesReset = true;
            await this.reloadChart();
        });

        container.querySelector('#quick-fills').addEventListener('click', (e) => {
            const btn = e.target.closest('button[data-pct]');
            if (!btn) return;
            this.applyQuickFill(parseInt(btn.dataset.pct, 10));
        });

        container.querySelector('#order-form').addEventListener('submit', async (e) => {
            e.preventDefault();
            await this.handleOrderSubmit();
        });

        // Book rows are reconciled between ticks; a delegated handler keeps
        // price autofill alive without re-binding per row.
        this.el.orderbook.addEventListener('click', (e) => {
            const row = e.target.closest('.ob-row');
            if (!row || this.state.orderType === 'market') return;
            if (typeof gsap !== 'undefined') {
                gsap.fromTo(this.el.priceInput, { scale: 1.015 }, { scale: 1, duration: 0.25, ease: 'power2.out' });
            }
            this.el.priceInput.value = row.dataset.price;
            this.updateTotal();
        });

        container.querySelectorAll('[data-link]').forEach(link => {
            link.addEventListener('click', (e) => {
                const href = link.getAttribute('href');
                if (href && href.startsWith('/')) {
                    e.preventDefault();
                    window.navigate(href);
                }
            });
        });

        this.el.bottomTabs.addEventListener('click', (e) => {
            const btn = e.target.closest('button[data-tab]');
            if (!btn) return;
            this.switchTab(btn.dataset.tab);
        });

        container.querySelectorAll('.input-row input').forEach(input => {
            input.addEventListener('focus', () => input.parentElement.classList.add('focused'));
            input.addEventListener('blur', () => input.parentElement.classList.remove('focused'));
        });

        container.querySelectorAll('.input-row input').forEach(input => {
            input.addEventListener('input', () => this.updateTotal());
        });
    }

    switchTab(tab) {
        const isTrades = tab === 'trades';
        this.el.bottomTabs.querySelectorAll('button').forEach(b => b.classList.toggle('active', b.dataset.tab === tab));
        this.el.tabTrades.classList.toggle('active', isTrades);
        this.el.tabOrders.classList.toggle('active', !isTrades);
        if (!isTrades) this.renderOrders();
        // Rebuild from state, not just when reset: trades that arrived while
        // the My Orders tab was open were never inserted into the DOM.
        if (isTrades) this.renderTrades();
    }

    updateTotal() {
        const p = parseFloat(this.el.priceInput.value) || 0;
        const q = parseFloat(this.el.qtyInput.value) || 0;
        const sym = priceSymbol(this.state.symbol);
        this.el.totalInput.value = p && q ? `${sym}${fmtPrice(p * q, this.state.symbol)}` : '—';
    }

    applyQuickFill(pct) {
        if (!Number.isFinite(pct) || pct <= 0) return;
        const pctFrac = Math.min(pct, 100) / 100;
        const opposite = this.state.side === 'buy' ? this.state.asks : this.state.bids;
        const limit = parseFloat(this.el.priceInput.value) || 0;
        const market = this.state.orderType === 'market';

        let crossing = 0;
        let total = 0;
        for (const level of opposite) {
            total += level.quantity;
            const crosses = market || !limit
                || (this.state.side === 'buy' ? level.price <= limit : level.price >= limit);
            if (crosses) crossing += level.quantity;
        }

        const available = crossing || total || 1;
        this.el.qtyInput.value = Math.max(1, Math.floor(available * pctFrac));
        this.updateTotal();
    }

    chartKey() {
        return `${this.state.symbol}:${this.state.timeframe}`;
    }

    normalizePoints(points) {
        const byTime = new Map();
        for (const p of points) {
            if (!Number.isFinite(p.time) || !Number.isFinite(p.value)) continue;
            byTime.set(p.time, p);
        }
        return [...byTime.values()].sort((a, b) => a.time - b.time);
    }

    /**
     * Build chart data with an honest fallback chain:
     *   1. Binance klines (converted to INR) for crypto pairs;
     *   2. the symbol's own recent executed trades, bucketed to the timeframe;
     *   3. the live ticker stream collected during this session.
     */
    async buildPoints(symbol, timeframe) {
        let points = [];
        if (isCryptoInr(symbol)) {
            const usdInr = this.state.tickers.get('USDT-INR')?.last ?? 87.5;
            const candles = await loadCryptoCandles(symbol, timeframe);
            if (this.destroyed) return points;
            if (candles && candles.length) {
                points = candles.map((c) => ({ time: c.time, value: c.close * usdInr }));
            }
        }

        if (!points.length) {
            try {
                const res = await api.trades(symbol, 240);
                if (this.destroyed) return points;
                if (res.trades.length >= 2) {
                    const byTime = new Map();
                    for (const t of res.trades) {
                        const time = bucketTime(Math.floor(t.timestamp / 1000), timeframe);
                        byTime.set(time, t.price);
                    }
                    points = [...byTime.entries()]
                        .sort((a, b) => a[0] - b[0])
                        .map(([time, value]) => ({ time, value }));
                }
            } catch (_) { /* Fall through to live history. */ }
        }

        if (!points.length) {
            const t = this.state.tickers.get(symbol);
            if (t) {
                const seed = bucketTime(Math.floor(t.updated_at / 1000), timeframe);
                points = [{ time: seed, value: t.last }];
            }
        }

        if (this.state.symbol !== symbol || this.state.timeframe !== timeframe) {
            return [];
        }

        return this.normalizePoints(points);
    }

    async reloadChart() {
        if (this.destroyed || !this.state.symbol) return;
        this.ensureChart();
        if (!this.state.series) return;
        const symbol = this.state.symbol;
        const timeframe = this.state.timeframe;
        configureSeriesForSymbol(this.state.series, symbol);

        const key = this.chartKey();
        const points = await this.buildPoints(symbol, timeframe);
        if (this.destroyed || this.state.symbol !== symbol || this.state.timeframe !== timeframe) return;

        this.state.chartPoints.set(key, points);
        if (!points.length) return;

        const fit = () => this.state.chart?.timeScale().fitContent();
        if (typeof gsap !== 'undefined') {
            drawIn(this.state.series, points, this.el.chartHost, fit);
        } else {
            this.state.series.setData(points);
            fit();
        }
    }

    pushChartPoint(symbol, value, tsMs) {
        if (this.destroyed || !this.state.series || symbol !== this.state.symbol) return;
        if (!Number.isFinite(value) || !Number.isFinite(tsMs)) return;

        const time = bucketTime(Math.floor(tsMs / 1000), this.state.timeframe);
        const key = this.chartKey();
        const points = this.state.chartPoints.get(key) ?? [];
        const last = points[points.length - 1];

        if (last && time < last.time) return;

        if (last && last.time === time) {
            last.value = value;
        } else {
            points.push({ time, value });
            if (points.length > MAX_CHART_POINTS) points.shift();
        }

        this.state.chartPoints.set(key, points);

        try {
            this.state.series.update({ time, value });
        } catch (_) {
            this.state.series.setData(points);
        }
    }

    ensureChart() {
        if (!this.state.chart) {
            const built = createPriceChart(this.el.chartHost);
            if (built) {
                this.state.chart = built.chart;
                this.state.series = built.series;
            }
        }
    }

    /**
     * Reconcile the visible book instead of rebuilding it on every tick:
     * rows persist while their price level exists, so depth bars glide and
     * the pointer's hover state survives. New levels ease in, stale levels go.
     */
    renderSide(levels, side, container) {
        const rowCount = levels.length;
        const cumulative = [];
        let acc = 0;
        let max = 0;
        for (const level of levels) {
            acc += level.quantity;
            cumulative.push(acc);
            max = Math.max(max, acc);
        }
        max = max || 1;

        const used = new Set();
        const rows = [];
        const fresh = [];
        for (let i = 0; i < rowCount; i++) {
            const price = String(levels[i].price);
            used.add(price);
            let row = this.obRows[side].get(price);
            const isNew = !row;
            if (isNew) {
                row = document.createElement('div');
                row.className = `ob-row ${side}`;
                row.dataset.price = price;
                row.innerHTML = `
                    <span class="bar"></span>
                    <span class="price"></span>
                    <span class="qty"></span>
                    <span class="total"></span>
                `;
                this.obRows[side].set(price, row);
                fresh.push(row);
            }

            const sym = priceSymbol(this.state.symbol);
            const priceText = `${sym}${fmtPrice(price, this.state.symbol)}`;
            const qtyText = fmtQty(levels[i].quantity);
            const totalText = fmtQty(cumulative[i]);
            const priceCell = row.querySelector('.price');
            const qtyCell = row.querySelector('.qty');
            const totalCell = row.querySelector('.total');
            if (priceCell.textContent !== priceText) priceCell.textContent = priceText;
            if (qtyCell.textContent !== qtyText) qtyCell.textContent = qtyText;
            if (totalCell.textContent !== totalText) totalCell.textContent = totalText;
            row.style.setProperty('--depth', `${((cumulative[i] / max) * 100).toFixed(2)}%`);
            rows.push(row);
        }

        // Levels that left the active depth go away.
        for (const [price, row] of this.obRows[side]) {
            if (!used.has(price)) {
                if (row.isConnected) row.remove();
                this.obRows[side].delete(price);
            }
        }

        // Keep child order identical to book order, but only reorder when
        // needed so the pointer's hover state and paint run survive ticks.
        let inOrder = container.children.length === rows.length;
        if (inOrder) {
            for (let i = 0; i < rows.length; i++) {
                if (!container.children[i]?.isSameNode(rows[i])) { inOrder = false; break; }
            }
        }
        if (!inOrder) {
            for (const row of rows) container.appendChild(row);
        }

        if (fresh.length && typeof gsap !== 'undefined') {
            gsap.from(fresh, { opacity: 0, duration: 0.3, ease: 'power2.out' });
        }
    }

    renderOrderbook() {
        this.renderSide(this.state.asks.slice(0, 14), 'ask', this.el.asksList);
        this.renderSide(this.state.bids.slice(0, 14), 'bid', this.el.bidsList);

        const topBid = this.state.bids[0]?.price ?? null;
        const topAsk = this.state.asks[0]?.price ?? null;
        const spread = (topBid !== null && topAsk !== null) ? topAsk - topBid : null;

        const bidTxt = topBid !== null ? `${priceSymbol(this.state.symbol)}${fmtPrice(topBid, this.state.symbol)}` : '—';
        const askTxt = topAsk !== null ? `${priceSymbol(this.state.symbol)}${fmtPrice(topAsk, this.state.symbol)}` : '—';
        const spreadTxt = spread !== null ? `${priceSymbol(this.state.symbol)}${fmtPrice(spread, this.state.symbol)}` : '—';

        this.animateValue(this.el.statBid, bidTxt, topBid !== null ? 'up' : '', false);
        this.animateValue(this.el.statAsk, askTxt, topAsk !== null ? 'down' : '', false);
        this.animateValue(this.el.statSpread, spreadTxt, '', false);
        this.animateValue(this.el.obSpread, spreadTxt, '', false);

        const ticker = this.state.tickers.get(this.state.symbol);
        const displayLast = ticker?.last ?? this.state.lastPrice;
        const hasLast = displayLast !== null && displayLast !== undefined && Number.isFinite(Number(displayLast));

        if (hasLast) {
            const asNumber = Number(displayLast);
            let direction = null;
            if (this.state.lastShown !== null) {
                direction = asNumber > this.state.lastShown ? 'up'
                    : asNumber < this.state.lastShown ? 'down'
                    : null;
            }
            this.state.lastShown = asNumber;

            const txt = `${priceSymbol(this.state.symbol)}${fmtPrice(asNumber, this.state.symbol)}`;
            const flash = direction !== null;
            this.animateValue(this.el.obLast, txt, direction, flash);
            this.animateValue(this.el.statLast, txt, direction, flash);
            this.animateValue(this.el.chartPrice, txt, direction, flash);
        } else {
            this.el.obLast.textContent = '—';
            this.el.obLast.className = 'last';
            this.el.statLast.textContent = '—';
            this.el.statLast.className = 'value';
            this.el.chartPrice.textContent = '—';
            this.el.chartPrice.className = 'chart-price';
        }

        if (ticker && ticker.change_24h_pct !== undefined && ticker.change_24h_pct !== null) {
            const v = ticker.change_24h_pct;
            const sign = v > 0 ? '+' : '';
            const cls = v > 0 ? 'up' : v < 0 ? 'down' : '';
            const txt = `${sign}${v.toFixed(2)}% 24h`;
            this.animateValue(this.el.chartChange, txt, cls, true);
            this.animateValue(this.el.statChange, `${sign}${v.toFixed(2)}%`, cls, true);
        } else {
            this.el.chartChange.textContent = '—';
            this.el.chartChange.className = 'chart-change';
            this.el.statChange.textContent = '—';
            this.el.statChange.className = 'value';
        }
    }

    /**
     * Direction styling is applied by adding/removing `up`/`down`, never by
     * rewriting className — base classes (chart-price, last, value) survive.
     */
    animateValue(el, text, cls, flash = true) {
        if (!el) return;
        if (el.textContent === text && text !== '—') {
            this.annotate(el, cls);
            return;
        }
        el.textContent = text;
        this.annotate(el, cls);
        if (flash && typeof gsap !== 'undefined') {
            gsap.fromTo(el, { opacity: 0.35 }, { opacity: 1, duration: 0.35, ease: 'power2.out' });
        }
    }

    annotate(el, cls) {
        el.classList.toggle('up', cls === 'up');
        el.classList.toggle('down', cls === 'down');
    }

    tradeRowHtml(symbol, t) {
        const sym = priceSymbol(symbol);
        return `
            <div class="feed-row ${t.taker_side}">
                <span class="price">${sym}${fmtPrice(t.price, symbol)}</span>
                <span class="qty">${fmtQty(t.quantity)}</span>
                <span class="time">${fmtTime(t.timestamp)}</span>
            </div>
        `;
    }

    renderTrades() {
        if (!this.state.trades.length) {
            this.el.tradesList.innerHTML = '<div class="empty">No trades yet.</div>';
            this.tradesReset = false;
            return;
        }
        const sym = priceSymbol(this.state.symbol);
        this.el.tradesList.innerHTML = this.state.trades.slice(0, MAX_FEED_ROWS).map((t) => `
            <div class="feed-row ${t.taker_side}">
                <span class="price">${sym}${fmtPrice(t.price, this.state.symbol)}</span>
                <span class="qty">${fmtQty(t.quantity)}</span>
                <span class="time">${fmtTime(t.timestamp)}</span>
            </div>
        `).join('');
        this.tradesReset = false;
    }

    prependTrade(trade) {
        const list = this.el.tradesList;
        const empty = list.querySelector('.empty');
        if (empty) empty.remove();

        const sym = priceSymbol(this.state.symbol);
        const row = document.createElement('div');
        row.className = `feed-row ${trade.taker_side} fresh`;
        row.innerHTML = `
            <span class="price">${sym}${fmtPrice(trade.price, this.state.symbol)}</span>
            <span class="qty">${fmtQty(trade.quantity)}</span>
            <span class="time">${fmtTime(trade.timestamp)}</span>
        `;
        list.prepend(row);
        while (list.children.length > MAX_FEED_ROWS) list.lastElementChild.remove();

        if (typeof gsap !== 'undefined') {
            gsap.fromTo(row, { opacity: 0.15, y: -6 }, { opacity: 1, y: 0, duration: 0.45, ease: 'power2.out', clearProps: 'transform' });
        }
    }

    renderOrders() {
        const orders = this.state.myOrders;
        this.el.ordersMeta.textContent = orders.length ? `${orders.length} total` : '—';

        if (!orders.length) {
            this.el.ordersList.innerHTML = '<div class="empty">No orders yet.</div>';
            return;
        }

        this.el.ordersList.innerHTML = orders.slice(0, 60).map((o) => {
            const isOpen = o.status === 'open' || o.status === 'partially_filled';
            const sym = priceSymbol(o.symbol);
            return `
                <div class="order-row">
                    <div class="top">
                        <span><span class="side ${o.side}">${o.side}</span> <span class="symbol">${o.symbol}</span></span>
                        <span class="otype">${o.order_type}</span>
                    </div>
                    <div class="meta">
                        <span>${o.price ? `${sym}${fmtPrice(o.price, o.symbol)}` : 'mkt'} · ${fmtQty(o.remaining)}/${fmtQty(o.quantity)}</span>
                        <span class="status ${o.status}">${o.status.replace('_', ' ')}</span>
                    </div>
                    ${isOpen ? `<button class="cancel-btn" data-cancel="${o.id}" data-symbol="${o.symbol}">Cancel</button>` : ''}
                </div>
            `;
        }).join('');

        for (const btn of this.el.ordersList.querySelectorAll('.cancel-btn')) {
            btn.addEventListener('click', async () => {
                btn.disabled = true;
                try {
                    await api.cancelOrder(btn.dataset.symbol, btn.dataset.cancel);
                    await this.refreshMyOrders();
                } catch (e) {
                    this.showError(e.message);
                    btn.disabled = false;
                }
            });
        }
    }

    showError(msg) {
        this.el.formError.textContent = msg;
        this.el.formError.classList.add('show');
        this.el.formOk.classList.remove('show');
        if (typeof gsap !== 'undefined') {
            gsap.from(this.el.formError, { y: -8, opacity: 0, duration: 0.3, ease: 'power2.out' });
        }
        clearTimeout(this.errorTimer);
        this.errorTimer = setTimeout(() => this.el.formError.classList.remove('show'), 4500);
    }

    showOk(msg) {
        this.el.formOk.textContent = msg;
        this.el.formOk.classList.add('show');
        this.el.formError.classList.remove('show');
        if (typeof gsap !== 'undefined') {
            gsap.from(this.el.formOk, { y: -8, opacity: 0, duration: 0.3, ease: 'power2.out' });
        }
        clearTimeout(this.okTimer);
        this.okTimer = setTimeout(() => this.el.formOk.classList.remove('show'), 3500);
    }

    async handleOrderSubmit() {
        if (!this.state.symbol) {
            this.showError('Select a market first.');
            return;
        }

        const quantity = parseInt(this.el.qtyInput.value, 10);
        if (!Number.isFinite(quantity) || quantity <= 0) {
            this.showError('Quantity must be a positive whole number.');
            return;
        }

        const body = {
            symbol: this.state.symbol,
            side: this.state.side,
            type: this.state.orderType,
            quantity,
        };

        if (this.state.orderType !== 'market') {
            const price = parseInt(this.el.priceInput.value, 10);
            if (!Number.isFinite(price) || price <= 0) {
                this.showError('Price must be a positive whole number.');
                return;
            }
            body.price = price;
        }

        this.el.submitOrder.disabled = true;
        try {
            const result = await api.placeOrder(body);
            if (this.destroyed) return;
            const filled = result.trades.reduce((a, t) => a + t.quantity, 0);
            this.showOk(filled ? `Order #${result.order.id} placed, ${fmtQty(filled)} filled` : `Order #${result.order.id} on the book`);
            this.el.qtyInput.value = '';
            this.updateTotal();
            await this.refreshMyOrders();
        } catch (err) {
            if (this.destroyed) return;
            if (err.status === 401) {
                this.authStore.logout();
                window.navigate('/auth');
                return;
            }
            this.showError(err.message);
        } finally {
            if (!this.destroyed) this.el.submitOrder.disabled = false;
        }
    }

    async refreshMyOrders() {
        if (this.destroyed) return;
        try {
            const res = await api.myOrders(100);
            if (this.destroyed) return;
            this.state.myOrders = res.orders;
            this.renderOrders();
        } catch (e) {
            if (e.status === 401 && !this.destroyed) {
                this.authStore.logout();
                window.navigate('/auth');
            }
        }
    }

    async loadSnapshot(symbol) {
        if (this.destroyed) return;
        this.state.symbol = symbol;
        this.state.lastShown = null;
        this.tradesReset = true;
        this.obRows.ask.clear();
        this.obRows.bid.clear();
        // Clear the rendered rows too: clearing only the maps leaves the old
        // symbol's DOM rows behind and the next render appends duplicates.
        this.el.asksList.replaceChildren();
        this.el.bidsList.replaceChildren();
        this.el.obSymbol.textContent = symbol;
        this.el.formSymbol.textContent = symbol;
        this.el.chartSymbol.textContent = symbol;
        this.el.chartName.textContent = nameFor(symbol);
        const [ob, tr] = await Promise.all([
            api.orderbook(symbol, 20),
            api.trades(symbol, 60),
        ]);
        if (this.destroyed || this.state.symbol !== symbol) return;
        this.state.bids = ob.bids;
        this.state.asks = ob.asks;
        this.state.lastPrice = ob.last_price;
        this.state.trades = tr.trades;
        this.renderOrderbook();
        this.renderTrades();
        await this.reloadChart();
    }

    async loadTickers() {
        try {
            const res = await api.tickers();
            if (this.destroyed) return;
            this.ingestTickers(res.tickers);
            this.renderOrderbook();
        } catch (_) {}
    }

    ingestTickers(tickers) {
        for (const t of tickers) {
            this.state.tickers.set(t.symbol, t);
            const arr = this.state.tickerHistory.get(t.symbol) ?? [];
            arr.push({ time: Math.floor(t.updated_at / 1000), value: t.last });
            if (arr.length > 240) arr.shift();
            this.state.tickerHistory.set(t.symbol, arr);
        }
    }

    setWsStatus(live, text) {
        this.el.wsInd.classList.toggle('live', !!live);
        this.el.wsText.textContent = text;
    }

    connect() {
        if (this.destroyed) return;
        this.setWsStatus(false, 'connecting');
        const ws = connectWs();
        this.state.ws = ws;

        ws.addEventListener('open', () => {
            if (this.destroyed) return;
            this.setWsStatus(true, 'live');
            const token = getToken();
            if (token) ws.send(JSON.stringify({ action: 'auth', token }));
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'ticker' }));
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'me' }));
            if (this.state.symbol) {
                ws.send(JSON.stringify({ action: 'subscribe', channel: 'orderbook', symbol: this.state.symbol }));
                ws.send(JSON.stringify({ action: 'subscribe', channel: 'trades', symbol: this.state.symbol }));
            }
        });

        ws.addEventListener('message', (ev) => {
            if (this.destroyed) return;
            try {
                const msg = JSON.parse(ev.data);
                if (msg.channel === 'orderbook_update' && msg.symbol === this.state.symbol) {
                    this.state.bids = msg.bids;
                    this.state.asks = msg.asks;
                    this.state.lastPrice = msg.last_price;
                    this.renderOrderbook();
                } else if (msg.channel === 'trade' && msg.symbol === this.state.symbol) {
                    this.state.trades.unshift(msg.trade);
                    if (this.state.trades.length > 200) this.state.trades.length = 200;
                    if (this.tabTradesActive()) {
                        this.prependTrade(msg.trade);
                    }
                    this.pushChartPoint(this.state.symbol, msg.trade.price, msg.trade.timestamp);
                } else if (msg.channel === 'order_update') {
                    this.refreshMyOrders();
                } else if (msg.channel === 'ticker_update' && msg.ticker) {
                    this.ingestTickers([msg.ticker]);
                    if (msg.ticker.symbol === this.state.symbol) {
                        this.renderOrderbook();
                        this.pushChartPoint(this.state.symbol, msg.ticker.last, msg.ticker.updated_at);
                    }
                }
            } catch (_) {}
        });

        ws.addEventListener('close', () => {
            if (this.destroyed) return;
            this.state.ws = null;
            this.setWsStatus(false, 'reconnecting');
            if (this.reconnectTimer) clearTimeout(this.reconnectTimer);
            this.reconnectTimer = setTimeout(() => this.connect(), 1500);
        });

        ws.addEventListener('error', () => ws.close());
    }

    tabTradesActive() {
        return this.el.tabTrades?.classList.contains('active');
    }

    async bootstrap() {
        try {
            const { symbols } = await api.symbols();
            if (this.destroyed) return;
            if (!symbols.length) {
                this.showError('No markets configured');
                return;
            }
            this.state.symbols = symbols;
            this.el.symbolSelector.innerHTML = symbols.map((s) => `<option value="${s}">${s}</option>`).join('');
            this.el.symbolSelector.addEventListener('change', async () => {
                const next = this.el.symbolSelector.value;
                const live = this.state.ws && this.state.ws.readyState === WebSocket.OPEN;
                try {
                    if (live && this.state.symbol) {
                        this.state.ws.send(JSON.stringify({ action: 'unsubscribe', channel: 'orderbook', symbol: this.state.symbol }));
                        this.state.ws.send(JSON.stringify({ action: 'unsubscribe', channel: 'trades', symbol: this.state.symbol }));
                    }
                    await this.loadSnapshot(next);
                    if (live && this.state.ws && this.state.ws.readyState === WebSocket.OPEN) {
                        this.state.ws.send(JSON.stringify({ action: 'subscribe', channel: 'orderbook', symbol: next }));
                        this.state.ws.send(JSON.stringify({ action: 'subscribe', channel: 'trades', symbol: next }));
                    }
                } catch (e) {
                    this.showError(`Failed to load ${next}: ${e.message}`);
                }
            });

            await this.loadTickers();
            if (this.destroyed) return;
            await this.loadSnapshot(symbols[0]);
            if (this.destroyed) return;
            await this.refreshMyOrders();
            this.connect();
        } catch (e) {
            if (this.destroyed) return;
            if (e.status === 401) {
                this.authStore.logout();
                window.navigate('/auth');
                return;
            }
            this.showError(`Failed to load: ${e.message}`);
        }
    }

    destroy() {
        this.destroyed = true;
        if (this.reconnectTimer) {
            clearTimeout(this.reconnectTimer);
            this.reconnectTimer = null;
        }
        clearTimeout(this.errorTimer);
        clearTimeout(this.okTimer);
        if (typeof gsap !== 'undefined') {
            gsap.killTweensOf([this.root, this.el.chartHost]);
        }
        if (this.state.ws) {
            this.state.ws.close();
            this.state.ws = null;
        }
        if (this.state.chart) {
            this.state.chart.remove();
            this.state.chart = null;
            this.state.series = null;
        }
    }
}
