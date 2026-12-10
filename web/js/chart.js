const BINANCE_PAIRS = {
    'BTC-INR': 'BTCUSDT',
    'ETH-INR': 'ETHUSDT',
    'SOL-INR': 'SOLUSDT',
    'DOGE-INR': 'DOGEUSDT',
};

const TF_TO_BINANCE = {
    '1m': '1m',
    '5m': '5m',
    '15m': '15m',
    '1h': '1h',
};

const TF_TO_SECONDS = {
    '1m': 60,
    '5m': 300,
    '15m': 900,
    '1h': 3600,
};

export function createPriceChart(host) {
    if (typeof LightweightCharts === 'undefined') {
        host.innerHTML = '<div class="chart-empty">Chart library failed to load</div>';
        return null;
    }
    const chart = LightweightCharts.createChart(host, {
        layout: {
            background: { color: 'transparent' },
            textColor: '#6E665C',
            fontFamily: 'Manrope, system-ui, sans-serif',
        },
        grid: {
            vertLines: { color: 'rgba(15, 13, 13, 0.05)' },
            horzLines: { color: 'rgba(15, 13, 13, 0.05)' },
        },
        rightPriceScale: {
            borderVisible: false,
        },
        timeScale: {
            borderVisible: false,
            timeVisible: true,
            secondsVisible: false,
            rightOffset: 6,
        },
        crosshair: {
            mode: LightweightCharts.CrosshairMode.Normal,
            vertLine: { color: 'rgba(15, 13, 13, 0.25)', width: 1, style: 0 },
            horzLine: { color: 'rgba(15, 13, 13, 0.25)', width: 1, style: 0 },
        },
        autoSize: true,
    });

    const series = chart.addAreaSeries({
        topColor: 'rgba(27, 111, 69, 0.4)',
        bottomColor: 'rgba(27, 111, 69, 0.02)',
        lineColor: '#1B6F45',
        lineWidth: 2,
        priceLineVisible: true,
        priceLineWidth: 1,
        priceLineColor: '#0F0D0D',
        priceLineStyle: 2,
        priceFormat: { type: 'price', precision: 0, minMove: 1 },
    });

    return { chart, series };
}

/**
 * Reveal a data set with a left-to-right line-draw sweep instead of an
 * instant pop. The series data is applied progressively frame by frame.
 * Falls back to a plain setData when GSAP is unavailable.
 */
export function drawIn(series, points, host, onComplete) {
    if (typeof gsap === 'undefined' || !points.length) {
        series.setData(points);
        onComplete?.();
        return;
    }

    const proxy = { p: 0 };
    let lastCount = -1;
    gsap.killTweensOf(proxy);
    gsap.to(proxy, {
        p: 1,
        duration: 0.7,
        ease: 'power2.inOut',
        onUpdate: () => {
            const count = Math.max(2, Math.ceil(proxy.p * points.length));
            if (count === lastCount) return;
            lastCount = count;
            series.setData(points.slice(0, count));
        },
        onComplete: () => {
            series.setData(points);
            onComplete?.();
        },
    });

    if (host) {
        gsap.fromTo(host, { opacity: 0.25 }, { opacity: 1, duration: 0.5, ease: 'power2.out' });
    }
}

export async function loadCryptoCandles(symbol, timeframe) {
    const pair = BINANCE_PAIRS[symbol];
    const interval = TF_TO_BINANCE[timeframe] ?? '5m';
    if (!pair) return null;
    const url = `https://api.binance.com/api/v3/klines?symbol=${pair}&interval=${interval}&limit=300`;
    try {
        const res = await fetch(url);
        if (!res.ok) return null;
        const rows = await res.json();
        return rows
            .map((r) => ({
                time: Math.floor(r[0] / 1000),
                close: parseFloat(r[4]),
            }))
            .filter((c) => Number.isFinite(c.close) && Number.isFinite(c.time));
    } catch (_) {
        return null;
    }
}

export function bucketTime(ts, timeframe) {
    const secs = TF_TO_SECONDS[timeframe] ?? 300;
    return Math.floor(ts / secs) * secs;
}

export function isCryptoInr(symbol) {
    return symbol in BINANCE_PAIRS;
}

export function precisionFor(symbol) {
    const quote = (symbol || '').split('-')[1];
    if (quote === 'INR') return 0;
    if (quote === 'JPY') return 2;
    return 4;
}

export function configureSeriesForSymbol(series, symbol) {
    series.applyOptions({
        priceFormat: { type: 'price', precision: precisionFor(symbol), minMove: precisionFor(symbol) === 0 ? 1 : precisionFor(symbol) === 2 ? 0.25 : 0.0001 },
    });
}

export function sparklineDraw(canvas, points, progress = 1) {
    if (!points || points.length < 2) return;
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    if (w <= 0 || h <= 0) return;
    const ratio = window.devicePixelRatio || 1;
    if (canvas.width !== w * ratio || canvas.height !== h * ratio) {
        canvas.width = w * ratio;
        canvas.height = h * ratio;
    }
    const ctx = canvas.getContext('2d');
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, w, h);

    const min = Math.min(...points);
    const max = Math.max(...points);
    const range = max - min || 1;
    const stepX = w / (points.length - 1);
    const padY = 4;
    const yOf = (v) => h - padY - ((v - min) / range) * (h - padY * 2);

    const trend = points[points.length - 1] >= points[0] ? '#1B6F45' : '#DC2626';

    const drawProgress = Math.max(progress, 1 / (points.length - 1));
    const maxIdx = drawProgress * (points.length - 1);
    const xEnd = w * drawProgress;

    // Area fill up to the sweep head.
    ctx.fillStyle = trend === '#1B6F45' ? 'rgba(27,111,69,0.18)' : 'rgba(220,38,38,0.18)';
    ctx.beginPath();
    ctx.moveTo(0, h);
    for (let i = 0; i <= maxIdx; i++) {
        ctx.lineTo(i * stepX, yOf(points[i]));
    }
    const tailIdx = Math.min(Math.ceil(maxIdx), points.length - 1);
    ctx.lineTo(xEnd, yOf(points[tailIdx]));
    ctx.lineTo(xEnd, h);
    ctx.closePath();
    ctx.fill();

    ctx.strokeStyle = trend;
    ctx.lineWidth = 1.6;
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let i = 0; i <= tailIdx; i++) {
        if (i === 0) ctx.moveTo(0, yOf(points[i]));
        else if (i === tailIdx) {
            const frac = maxIdx - (tailIdx - 1);
            const x = (tailIdx - 1 + frac) * stepX;
            ctx.lineTo(x, yOf(points[i]));
        } else {
            ctx.lineTo(i * stepX, yOf(points[i]));
        }
    }
    ctx.stroke();
}
