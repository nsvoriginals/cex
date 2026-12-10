const listeners = new Set();
let currentPath = '/';

function normalizePath(path) {
    if (!path || path === '/') return '/';
    return path.startsWith('/') ? path : '/' + path;
}

function getPathFromHash() {
    const hash = window.location.hash.slice(1);
    return normalizePath(hash || '/');
}

function notifyListeners(path) {
    currentPath = path;
    listeners.forEach(fn => fn(path));
}

function handleHashChange() {
    const path = getPathFromHash();
    notifyListeners(path);
}

export function initRouter() {
    window.addEventListener('hashchange', handleHashChange);
    notifyListeners(getPathFromHash());
}

export function navigate(path) {
    const normalized = normalizePath(path);
    if (normalized !== currentPath) {
        window.location.hash = normalized;
    }
}

export function onNavigate(listener) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

export function getCurrentPath() {
    return currentPath;
}

export const router = { on: onNavigate, navigate, getCurrentPath };