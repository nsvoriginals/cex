import { router, navigate, initRouter } from './router.js';
import { AuthStore } from './stores/auth.js';
import { LandingView } from './views/landing.js';
import { AuthView } from './views/auth.js';
import { TradeView } from './views/trade.js';
import { Cursor } from './cursor.js';

const authStore = new AuthStore();
const cursor = new Cursor();

const views = {
    '/': () => new LandingView(),
    '/auth': () => new AuthView(authStore),
    '/trade': () => new TradeView(authStore),
};

const titles = {
    '/': 'दलाल Street',
    '/auth': 'Sign in · दलाल Street',
    '/trade': 'Trade · दलाल Street',
};

const COVER_MS = 620;
const REVEAL_MS = 620;

let currentView = null;
let currentPath = '';
let isTransitioning = false;
let pendingPath = null;
let coverTimer = null;
let revealTimer = null;

const overlay = document.querySelector('.page-transition');

function renderView(path) {
    // A queued transition to the route already on screen needs no remount.
    if (path === currentPath && currentView) return;

    const app = document.getElementById('app');
    const factory = views[path];

    if (!factory) {
        navigate('/');
        return;
    }

    if (currentView && currentView.destroy) {
        currentView.destroy();
    }

    currentView = factory();
    currentPath = path;

    document.body.className = path === '/' ? 'landing' : path.slice(1);
    document.title = titles[path] ?? titles['/'];

    app.innerHTML = currentView.render();
    currentView.mount(app);

    cursor.refresh();
    window.scrollTo(0, 0);
}

/**
 * Slide the ink overlay up, swap the view beneath it, then slide away.
 * One choreography for every in-app navigation, so route changes feel
 * identical from the landing page, the auth screen and the terminal.
 */
function transitionTo(path) {
    if (!overlay) {
        renderView(path);
        return;
    }
    if (path === currentPath && currentView && !isTransitioning) return;

    pendingPath = path;
    isTransitioning = true;
    overlay.classList.add('active');

    // Rapid navigation replaces the queued destination instead of stacking
    // timers that would render several views in a row.
    if (coverTimer) clearTimeout(coverTimer);
    if (revealTimer) clearTimeout(revealTimer);

    coverTimer = setTimeout(() => {
        const target = pendingPath ?? path;
        pendingPath = null;
        // Release the gate BEFORE rendering so the callback can mount the view.
        isTransitioning = false;
        renderView(target);
        overlay.classList.remove('active');
        revealTimer = setTimeout(() => { isTransitioning = false; }, REVEAL_MS);
    }, COVER_MS);
}

function requireAuth(path) {
    if (path === '/trade' && !authStore.isAuthenticated()) {
        isTransitioning = false;
        navigate('/auth');
        return false;
    }
    if (path === '/auth' && authStore.isAuthenticated()) {
        isTransitioning = false;
        navigate('/trade');
        return false;
    }
    return true;
}

router.on((path) => {
    if (requireAuth(path)) {
        transitionTo(path);
    }
});

authStore.onAuthChange(() => {
    if (currentPath === '/auth' && authStore.isAuthenticated()) {
        navigate('/trade');
    } else if (currentPath === '/trade' && !authStore.isAuthenticated()) {
        navigate('/auth');
    }
});

initRouter();

// `initRouter` already routes the first hash through the auth guard. Only
// paint the initial view directly when that guard allows it, so a deep link
// to `/trade` never flashes the terminal before redirecting to `/auth`.
const initialPath = router.getCurrentPath();
const initialAllowed =
    !(initialPath === '/trade' && !authStore.isAuthenticated()) &&
    !(initialPath === '/auth' && authStore.isAuthenticated());
if (initialAllowed) {
    renderView(initialPath);
}

window.navigate = navigate;
