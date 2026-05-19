import { api, connectWs, fmtPrice, nameFor, priceSymbol } from '/js/api.js';
import { sparklineDraw, isCryptoInr, loadCryptoCandles } from '/js/chart.js';

const locoScroll = new LocomotiveScroll({
    el: document.querySelector('.main'),
    smooth: true,
    lerp: 0.08,
});

gsap.registerPlugin(ScrollTrigger);
locoScroll.on('scroll', ScrollTrigger.update);
ScrollTrigger.scrollerProxy('.main', {
    scrollTop(value) {
        return arguments.length ? locoScroll.scrollTo(value, 0, 0) : locoScroll.scroll.instance.scroll.y;
    },
    getBoundingClientRect() {
        return { top: 0, left: 0, width: window.innerWidth, height: window.innerHeight };
    },
    pinType: document.querySelector('.main').style.transform ? 'transform' : 'fixed',
});

gsap.from('.page1 h1.line-one, .page1 h2.line-two', {
    y: 60,
    opacity: 0,
    rotate: 4,
    duration: 1.1,
    ease: 'expo.out',
    stagger: 0.12,
});

gsap.from('.page1 .lead, .page1 .meta-row', {
    y: 24,
    opacity: 0,
    duration: 0.9,
    delay: 0.4,
    ease: 'expo.out',
    stagger: 0.1,
});

const tl = gsap.timeline({
    scrollTrigger: {
        trigger: '.page1 h1.line-one',
        scroller: '.main',
        start: 'top 22%',
        end: 'top -20%',
        scrub: 2,
    },
});
tl.to('.page1 h1.line-one', { x: -80 }, 'a');
tl.to('.page1 h2.line-two', { x: 80 }, 'a');

const markersFloor = ['.page2 h2', '.page3 .head h2', '.page4 h2'];
markersFloor.forEach((sel) => {
    gsap.from(sel, {
        scrollTrigger: { trigger: sel, scroller: '.main', start: 'top 80%' },
        y: 40,
        opacity: 0,
        duration: 1,
        ease: 'expo.out',
    });
});

ScrollTrigger.addEventListener('refresh', () => locoScroll.update());
ScrollTrigger.refresh();

const ROW_ORDER = ['BTC-INR', 'ETH-INR', 'SOL-INR', 'DOGE-INR', 'USDT-INR', 'EUR-USD', 'GBP-USD', 'USD-JPY'];
const tickerMap = new Map();
const sparkMap = new Map();
const rowsEl = document.getElementById('markets-rows');
const trackEl = document.getElementById('marquee-track');

function deltaText(t) {
    if (!t || t.change_24h_pct === undefined || t.change_24h_pct === null) return { txt: '—', cls: '' };
    const v = t.change_24h_pct;
    const sign = v > 0 ? '+' : '';
    const cls = v > 0 ? 'up' : v < 0 ? 'down' : '';
    return { txt: `${sign}${v.toFixed(2)}%`, cls };
}

function rowHtml(symbol) {
    const t = tickerMap.get(symbol);
    const name = nameFor(symbol);
    const sym = priceSymbol(symbol);
    const px = t ? `${sym}${fmtPrice(t.last, symbol)}` : '—';
    const d = deltaText(t);
    return `
        <a href="/auth.html" class="row" data-symbol="${symbol}">
            <div>
                <div class="name">${name}</div>
                <div class="symbol-mini">${symbol}</div>
            </div>
            <canvas class="spark" data-symbol="${symbol}"></canvas>
            <div class="quote">
                <span class="price">${px}</span>
                <div class="delta ${d.cls}">${d.txt} 24h</div>
            </div>
        </a>
    `;
}

function renderRows() {
    rowsEl.innerHTML = ROW_ORDER.map(rowHtml).join('');
    drawAllSparks();
}

function drawAllSparks() {
    for (const canvas of rowsEl.querySelectorAll('canvas.spark')) {
        const sym = canvas.dataset.symbol;
        const data = sparkMap.get(sym);
        if (data && data.length > 1) sparklineDraw(canvas, data);
    }
}

function renderMarquee() {
    const items = ROW_ORDER.map((s) => {
        const t = tickerMap.get(s);
        const sym = priceSymbol(s);
        const px = t ? `${sym}${fmtPrice(t.last, s)}` : '—';
        const d = deltaText(t);
        return `<span class="item"><span class="sym">${s}</span> <span class="star"></span> <span class="px">${px}</span> <span class="delta ${d.cls}">${d.txt}</span></span>`;
    }).join('');
    trackEl.innerHTML = items + items + items;
}

function pushSparkPoint(symbol, value) {
    const arr = sparkMap.get(symbol) ?? [];
    arr.push(value);
    if (arr.length > 60) arr.shift();
    sparkMap.set(symbol, arr);
}

async function loadInitial() {
    try {
        const { tickers } = await api.tickers();
        for (const t of tickers) tickerMap.set(t.symbol, t);
        renderRows();
        renderMarquee();

        await Promise.all(ROW_ORDER.map(async (sym) => {
            if (isCryptoInr(sym)) {
                const candles = await loadCryptoCandles(sym, '15m');
                if (candles && candles.length) {
                    const usdInr = tickerMap.get('USDT-INR')?.last ?? 83.5;
                    sparkMap.set(sym, candles.slice(-40).map((c) => c.close * usdInr));
                }
            }
        }));
        drawAllSparks();

        ScrollTrigger.refresh();
        locoScroll.update();
    } catch (e) {
        rowsEl.innerHTML = `<div class="row"><span class="name" style="color: var(--red);">Failed to load: ${e.message}</span></div>`;
    }
}

function subscribe() {
    const ws = connectWs();
    ws.addEventListener('open', () => {
        ws.send(JSON.stringify({ action: 'subscribe', channel: 'ticker' }));
    });
    ws.addEventListener('message', (ev) => {
        try {
            const msg = JSON.parse(ev.data);
            if (msg.channel === 'ticker_update' && msg.ticker) {
                const t = msg.ticker;
                tickerMap.set(t.symbol, t);
                pushSparkPoint(t.symbol, t.last);
                renderRows();
                renderMarquee();
            }
        } catch (_) {}
    });
    ws.addEventListener('close', () => setTimeout(subscribe, 2000));
}

window.addEventListener('resize', drawAllSparks);

loadInitial();
subscribe();
