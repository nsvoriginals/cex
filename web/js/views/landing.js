import { api, connectWs, fmtPrice, nameFor, priceSymbol } from '../api.js';
import { sparklineDraw, isCryptoInr, loadCryptoCandles } from '../chart.js';

export class LandingView {
    constructor() {
        this.tickerMap = new Map();
        this.sparkMap = new Map();
        this.sparkAnimated = new Set();
        this.sparkedOnce = new Set();
        this.ws = null;
        this.reconnectTimer = null;
        this.destroyed = false;
        this.ROW_ORDER = ['BTC-INR', 'ETH-INR', 'SOL-INR', 'DOGE-INR', 'USDT-INR', 'EUR-USD', 'GBP-USD', 'USD-JPY'];
        this.scrollTriggers = [];
        this.onResize = () => this.drawAllSparks();
    }

    render() {
        return `
            <nav class="top" data-nav>
                <a href="/" class="brand" data-link>
                    <span class="devanagari">दलाल</span>
                    <span>Street</span>
                </a>
                <div class="links">
                    <a href="#about" class="smooth-scroll">About</a>
                    <a href="#markets" class="smooth-scroll">Markets</a>
                    <a href="/auth" data-link>Sign in</a>
                </div>
                <div class="dot"></div>
            </nav>

            <main class="main">
                <section class="page1" id="hero">
                    <div class="eyebrow">Open order book</div>
                    <h1 class="line-one"><span class="devanagari">दलाल</span> street</h1>
                    <h2 class="line-two">in motion</h2>
                    <p class="lead">Real prices. Real depth. Trade INR pairs and global forex on one screen.</p>
                    <div class="meta-row">
                        <div class="left">
                            <span>5 spot pairs</span>
                            <span>3 forex feeds</span>
                            <span>Live book</span>
                        </div>
                        <span class="scroll-cue">
                            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                                <path d="M12 5v14M19 12l-7 7-7-7"/>
                            </svg>
                        </span>
                    </div>
                </section>

                <section class="marquee" id="marquee-section">
                    <div class="track" id="marquee-track"></div>
                </section>

                <section class="page2" id="about">
                    <div class="label">— What it is</div>
                    <div class="grid">
                        <h2>An open book. No dark pools.</h2>
                        <div class="right">
                            <p>Every bid. Every ask. In the open.</p>
                            <p>Limit, market, IOC, FOK, post-only — match against live order books on five INR-quoted spot pairs, with reference prices for global forex.</p>
                            <div class="actions">
                                <a href="/auth" class="btn solid" data-link>Open account</a>
                                <a href="#markets" class="btn smooth-scroll">See markets</a>
                            </div>
                        </div>
                    </div>
                </section>

                <section class="page3" id="markets">
                    <div class="head">
                        <h2>Live markets.</h2>
                        <p class="note">Real prices from Binance &amp; ECB-calibrated FX. Updated continuously.</p>
                    </div>
                    <div class="rows" id="markets-rows">
                        <div class="row"><span class="name">Loading…</span></div>
                    </div>
                </section>

                <section class="page4" id="cta">
                    <div class="label">— Begin</div>
                    <h2>Place your first order on <span class="accent devanagari">दलाल</span> Street.</h2>
                    <div class="cta">
                        <a href="/auth" class="btn solid" data-link>Sign up</a>
                        <a href="/auth" class="btn" data-link>Sign in</a>
                    </div>
                </section>

                <footer class="bottom">
                    <div class="brand-mark">
                        <span class="devanagari">दलाल</span>
                        <span>Street</span>
                    </div>
                    <div>Made with &#10084; by nsvoriginals</div>
                    <div>Built for learning. Not for real money.</div>
                </footer>
            </main>
        `;
    }

    mount(container) {
        this.container = container;
        this.transitionEl = document.querySelector('.page-transition');
        this.initSmoothScroll();
        this.initAnimations();
        this.loadInitial();
        this.subscribeWs();
        this.bindNavigation(container);
        window.addEventListener('resize', this.onResize);
    }

    initSmoothScroll() {
        document.querySelectorAll('a.smooth-scroll').forEach(link => {
            link.addEventListener('click', (e) => {
                e.preventDefault();
                const target = link.getAttribute('href');
                if (!target || !target.startsWith('#')) return;
                const el = document.querySelector(target);
                if (el) {
                    el.scrollIntoView({ behavior: 'smooth', block: 'start' });
                }
            });
        });
    }

    initAnimations() {
        if (typeof gsap === 'undefined' || typeof ScrollTrigger === 'undefined') return;

        gsap.registerPlugin(ScrollTrigger);

        // Hero entrance — explicit values, no CSS pre-seeding.
        const heroTl = gsap.timeline({ defaults: { ease: 'expo.out' } });
        heroTl
            .from('.eyebrow', { y: 24, opacity: 0, duration: 0.8, delay: 0.15 })
            .from('.line-one', { y: 70, opacity: 0, rotate: 3, duration: 1.1 }, '-=0.5')
            .from('.line-two', { y: 70, opacity: 0, rotate: -3, duration: 1.1 }, '-=0.95')
            .from('.lead', { y: 24, opacity: 0, duration: 0.8 }, '-=0.7')
            .from('.meta-row .left span', { y: 18, opacity: 0, stagger: 0.08, duration: 0.6 }, '-=0.5')
            .from('.scroll-cue', { y: 18, opacity: 0, duration: 0.6 }, '-=0.3');

        // Scroll reveals play once — no vanishing content on scroll back.
        const sections = [
            { trigger: '#about', elements: ['.page2 .label', '.page2 h2', '.page2 .right p', '.page2 .actions'] },
            { trigger: '#markets', elements: ['.page3 .head h2', '.page3 .note'] },
            { trigger: '#cta', elements: ['.page4 .label', '.page4 h2', '.page4 .cta'] }
        ];

        sections.forEach(({ trigger, elements }) => {
            const tl = gsap.timeline({
                scrollTrigger: {
                    trigger,
                    start: 'top 80%',
                    toggleActions: 'play none none none'
                },
                defaults: { ease: 'expo.out' }
            });

            elements.forEach((selector, i) => {
                tl.from(selector, { y: 36, opacity: 0, duration: 0.9, stagger: 0.08 }, i * 0.08);
            });

            this.scrollTriggers.push(tl.scrollTrigger);
        });

        // Idle pulse on the nav dot.
        gsap.to('.dot', {
            scale: 1.35,
            opacity: 0.55,
            duration: 1.4,
            ease: 'sine.inOut',
            yoyo: true,
            repeat: -1
        });
    }

    deltaText(t) {
        if (!t || t.change_24h_pct === undefined || t.change_24h_pct === null) return { txt: '—', cls: '' };
        const v = t.change_24h_pct;
        const sign = v > 0 ? '+' : '';
        const cls = v > 0 ? 'up' : v < 0 ? 'down' : '';
        return { txt: `${sign}${v.toFixed(2)}%`, cls };
    }

    rowHtml(symbol) {
        const t = this.tickerMap.get(symbol);
        const name = nameFor(symbol);
        const sym = priceSymbol(symbol);
        const px = t ? `${sym}${fmtPrice(t.last, symbol)}` : '—';
        const d = this.deltaText(t);
        return `
            <a href="/auth" class="row" data-symbol="${symbol}" data-link>
                <div class="row-left">
                    <div class="name">${name}</div>
                    <div class="symbol-mini">${symbol}</div>
                </div>
                <canvas class="spark" data-symbol="${symbol}" aria-hidden="true"></canvas>
                <div class="quote">
                    <span class="price">${px}</span>
                    <div class="delta ${d.cls}">${d.txt} <span class="delta-label">24h</span></div>
                </div>
            </a>
        `;
    }

    renderRows() {
        const rowsEl = document.getElementById('markets-rows');
        if (!rowsEl) return;
        rowsEl.innerHTML = this.ROW_ORDER.map(s => this.rowHtml(s)).join('');
        this.bindNavigation(rowsEl);
        this.drawAllSparks();
        this.animateRowsIn();
    }

    animateRowsIn() {
        if (typeof gsap === 'undefined') return;
        const rows = document.querySelectorAll('#markets-rows .row');
        gsap.from(rows, {
            y: 28,
            opacity: 0,
            duration: 0.7,
            stagger: 0.06,
            ease: 'expo.out',
            clearProps: 'transform,opacity',
            scrollTrigger: {
                trigger: '#markets-rows',
                start: 'top 92%',
                toggleActions: 'play none none none'
            }
        });
    }

    updateRow(symbol) {
        const row = document.querySelector(`#markets-rows .row[data-symbol="${symbol}"]`);
        if (!row) return;
        const t = this.tickerMap.get(symbol);
        if (!t) return;
        const sym = priceSymbol(symbol);
        const d = this.deltaText(t);
        const priceEl = row.querySelector('.price');
        const deltaEl = row.querySelector('.delta');
        if (priceEl) {
            const next = `${sym}${fmtPrice(t.last, symbol)}`;
            if (priceEl.textContent !== next) {
                const prev = parseFloat(row.dataset.px ?? '0');
                priceEl.textContent = next;
                row.dataset.px = String(t.last);
                if (gsap && this.sparkedOnce.has(symbol)) {
                    gsap.fromTo(priceEl, { opacity: 0.45 }, { opacity: 1, duration: 0.35, ease: 'power2.out' });
                }
                row.classList.toggle('ticked', prev !== 0);
            }
        }
        if (deltaEl) {
            deltaEl.innerHTML = `${d.txt} <span class="delta-label">24h</span>`;
            deltaEl.className = `delta ${d.cls}`;
        }
    }

    drawAllSparks() {
        const rowsEl = document.getElementById('markets-rows');
        if (!rowsEl) return;
        for (const canvas of rowsEl.querySelectorAll('canvas.spark')) {
            const sym = canvas.dataset.symbol;
            const data = this.sparkMap.get(sym);
            if (data && data.length > 1) this.paintSpark(sym, canvas, data);
        }
    }

    paintSpark(symbol, canvas, data) {
        const sweep = !this.sparkAnimated.has(symbol) && typeof gsap !== 'undefined';
        if (sweep) {
            this.sparkAnimated.add(symbol);
            const proxy = { p: 0 };
            gsap.to(proxy, {
                p: 1,
                duration: 0.9,
                ease: 'power2.inOut',
                onUpdate: () => sparklineDraw(canvas, data, proxy.p),
                onComplete: () => sparklineDraw(canvas, data, 1)
            });
        } else {
            sparklineDraw(canvas, data, 1);
        }
    }

    drawSpark(symbol) {
        const canvas = document.querySelector(`#markets-rows canvas.spark[data-symbol="${symbol}"]`);
        if (!canvas) return;
        const data = this.sparkMap.get(symbol);
        if (data && data.length > 1) {
            this.sparkedOnce.add(symbol);
            this.paintSpark(symbol, canvas, data);
        }
    }

    renderMarquee() {
        const trackEl = document.getElementById('marquee-track');
        if (!trackEl) return;
        // Two identical groups -> a seamless -50% keyframe loop.
        const groupHtml = `<div class="group">${this.ROW_ORDER.map((s) => this.marqueeItemHtml(s)).join('')}</div>`;
        trackEl.innerHTML = groupHtml + groupHtml;
        this.applyMarqueePrices();
    }

    marqueeItemHtml(symbol) {
        const sym = priceSymbol(symbol);
        const t = this.tickerMap.get(symbol);
        const px = t ? `${sym}${fmtPrice(t.last, symbol)}` : '—';
        const d = this.deltaText(t);
        return `<span class="item" data-symbol="${symbol}"><span class="sym">${symbol}</span><span class="star" aria-hidden="true"></span><span class="px">${px}</span><span class="delta ${d.cls}">${d.txt}</span></span>`;
    }

    applyMarqueePrices() {
        const trackEl = document.getElementById('marquee-track');
        if (!trackEl) return;
        for (const s of this.ROW_ORDER) {
            const t = this.tickerMap.get(s);
            if (!t) continue;
            const sym = priceSymbol(s);
            const d = this.deltaText(t);
            for (const item of trackEl.querySelectorAll(`.item[data-symbol="${CSS.escape(s)}"]`)) {
                const px = item.querySelector('.px');
                const delta = item.querySelector('.delta');
                if (px) px.textContent = `${sym}${fmtPrice(t.last, s)}`;
                if (delta) {
                    delta.textContent = d.txt;
                    delta.className = `delta ${d.cls}`;
                }
            }
        }
    }

    updateMarquee(symbol) {
        const t = this.tickerMap.get(symbol);
        if (!t) return;
        this.applyMarqueePrices();
    }

    pushSparkPoint(symbol, value) {
        const arr = this.sparkMap.get(symbol) ?? [];
        arr.push(value);
        if (arr.length > 60) arr.shift();
        this.sparkMap.set(symbol, arr);
    }

    applyTicker(t) {
        this.tickerMap.set(t.symbol, t);
        this.pushSparkPoint(t.symbol, t.last);
        this.updateRow(t.symbol);
        this.updateMarquee(t.symbol);
        this.drawSpark(t.symbol);
    }

    async loadInitial() {
        try {
            const [{ symbols }, { tickers }] = await Promise.all([api.symbols(), api.tickers()]);
            if (this.destroyed) return;

            if (symbols && symbols.length) this.ROW_ORDER = symbols;
            for (const t of tickers) {
                this.tickerMap.set(t.symbol, t);
                this.pushSparkPoint(t.symbol, t.last);
            }

            this.renderRows();
            this.renderMarquee();

            await Promise.all(this.ROW_ORDER.map(async (sym) => {
                if (!isCryptoInr(sym)) return;
                const candles = await loadCryptoCandles(sym, '15m');
                if (this.destroyed) return;
                if (candles && candles.length) {
                    const usdInr = this.tickerMap.get('USDT-INR')?.last ?? 87.5;
                    this.sparkMap.set(sym, candles.slice(-40).map((c) => c.close * usdInr));
                }
            }));
            if (this.destroyed) return;

            this.drawAllSparks();
            if (typeof ScrollTrigger !== 'undefined') ScrollTrigger.refresh();
        } catch (e) {
            const rowsEl = document.getElementById('markets-rows');
            if (rowsEl) {
                rowsEl.innerHTML = `<div class="row"><span class="name" style="color: var(--red);">Failed to load: ${e.message}</span></div>`;
            }
        }
    }

    subscribeWs() {
        if (this.destroyed) return;
        const ws = connectWs();
        this.ws = ws;

        ws.addEventListener('open', () => {
            if (this.destroyed) return;
            ws.send(JSON.stringify({ action: 'subscribe', channel: 'ticker' }));
        });

        ws.addEventListener('message', (ev) => {
            if (this.destroyed) return;
            try {
                const msg = JSON.parse(ev.data);
                if (msg.channel === 'ticker_update' && msg.ticker) {
                    this.applyTicker(msg.ticker);
                }
            } catch (_) {}
        });

        ws.addEventListener('close', () => {
            if (this.destroyed) return;
            this.reconnectTimer = setTimeout(() => this.subscribeWs(), 2000);
        });

        ws.addEventListener('error', () => ws.close());
    }

    bindNavigation(container) {
        container.querySelectorAll('[data-link]').forEach(link => {
            if (link.dataset.bound === '1') return;
            link.dataset.bound = '1';
            link.addEventListener('click', (e) => {
                const href = link.getAttribute('href');
                if (href && href.startsWith('/')) {
                    e.preventDefault();
                    this.navigateWithTransition(href);
                }
            });
        });
    }

    navigateWithTransition(href) {
        // The ink-overlay choreography lives in app.js; every view opts in
        // through `window.navigate`, so route changes feel identical everywhere.
        window.navigate(href);
    }

    destroy() {
        this.destroyed = true;
        window.removeEventListener('resize', this.onResize);
        if (this.reconnectTimer) {
            clearTimeout(this.reconnectTimer);
            this.reconnectTimer = null;
        }
        if (this.ws) {
            this.ws.close();
            this.ws = null;
        }
        this.scrollTriggers.forEach(st => st.kill());
        this.scrollTriggers = [];
        if (typeof ScrollTrigger !== 'undefined' && typeof gsap !== 'undefined') {
            ScrollTrigger.getAll().forEach(t => { t.kill(); });
        }
    }
}
