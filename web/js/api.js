const TOKEN_KEY = 'cex.token';
const USER_KEY = 'cex.user';

export function getToken() { return localStorage.getItem(TOKEN_KEY); }
export function getUser() {
    const raw = localStorage.getItem(USER_KEY);
    if (!raw) return null;
    try {
        return JSON.parse(raw);
    } catch (_) {
        localStorage.removeItem(USER_KEY);
        return null;
    }
}
export function setSession(token, user) {
    localStorage.setItem(TOKEN_KEY, token);
    localStorage.setItem(USER_KEY, JSON.stringify(user));
}
export function clearSession() {
    localStorage.removeItem(TOKEN_KEY);
    localStorage.removeItem(USER_KEY);
}

async function request(path, { method = 'GET', body, auth = false } = {}) {
    const headers = { 'content-type': 'application/json' };
    if (auth) {
        const token = getToken();
        if (!token) throw new ApiError('not authenticated', 401);
        headers.authorization = `Bearer ${token}`;
    }

    let res;
    try {
        res = await fetch(path, {
            method,
            headers,
            body: body ? JSON.stringify(body) : undefined,
        });
    } catch (_) {
        throw new ApiError('network error - is the server running?', 0);
    }

    const text = await res.text();
    let json = null;
    if (text) {
        try {
            json = JSON.parse(text);
        } catch (_) {
            json = null;
        }
    }

    if (!res.ok) {
        throw new ApiError(json?.error || res.statusText || `request failed (${res.status})`, res.status);
    }
    return json;
}

export class ApiError extends Error {
    constructor(message, status) { super(message); this.status = status; }
}

export const api = {
    register: (username, password) => request('/auth/register', { method: 'POST', body: { username, password } }),
    login: (username, password) => request('/auth/login', { method: 'POST', body: { username, password } }),
    symbols: () => request('/v1/symbols'),
    tickers: () => request('/v1/ticker'),
    orderbook: (symbol, depth = 20) => request(`/v1/orderbook/${encodeURIComponent(symbol)}?depth=${depth}`),
    trades: (symbol, limit = 50) => request(`/v1/trades/${encodeURIComponent(symbol)}?limit=${limit}`),
    placeOrder: (order) => request('/v1/orders', { method: 'POST', body: order, auth: true }),
    cancelOrder: (symbol, orderId) => request(`/v1/orders/${encodeURIComponent(symbol)}/${orderId}`, { method: 'DELETE', auth: true }),
    myOrders: (limit = 100) => request(`/v1/me/orders?limit=${limit}`, { auth: true }),
};

export function connectWs() {
    const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
    return new WebSocket(`${proto}//${location.host}/ws`);
}

const inrFmt = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 2 });
const usdFmt = new Intl.NumberFormat('en-US', { maximumFractionDigits: 4 });
const intFmt = new Intl.NumberFormat('en-IN');

export function fmtPrice(p, symbol) {
    if (p === null || p === undefined) return '—';
    const quote = symbol ? symbol.split('-')[1] : 'INR';
    return quote === 'INR' ? inrFmt.format(p) : usdFmt.format(p);
}

export function fmtQty(q) {
    if (q === null || q === undefined) return '—';
    return intFmt.format(q);
}

export function fmtTime(ms) {
    return new Date(ms).toLocaleTimeString('en-IN', { hour12: false });
}

export function priceSymbol(symbol) {
    const quote = (symbol || '').split('-')[1] || '';
    if (quote === 'INR') return '₹';
    if (quote === 'USD') return '$';
    if (quote === 'JPY') return '¥';
    if (quote === 'GBP') return '£';
    if (quote === 'EUR') return '€';
    return '';
}

export function nameFor(symbol) {
    const map = {
        'BTC-INR': 'Bitcoin',
        'ETH-INR': 'Ethereum',
        'SOL-INR': 'Solana',
        'DOGE-INR': 'Dogecoin',
        'USDT-INR': 'Tether',
        'EUR-USD': 'Euro · Dollar',
        'GBP-USD': 'Pound · Dollar',
        'USD-JPY': 'Dollar · Yen',
    };
    return map[symbol] ?? symbol;
}
