import { api } from '../api.js';

export class AuthView {
    constructor(authStore) {
        this.authStore = authStore;
        this.mode = 'login';
    }

    render() {
        return `
            <div class="auth-shell">
                <aside class="auth-side">
                    <a href="/" class="brand-link" data-link>
                        <span class="devanagari">दलाल</span>
                        <span>Street</span>
                    </a>
                    <h1>Welcome to<br><span class="devanagari">दलाल</span> Street</h1>
                    <p class="pitch">A spot exchange for INR pairs with an open order book. Sign in to place your first bid, or create an account if it's your first time.</p>
                    <div class="meta">
                        <span>Spot</span>
                        <span>INR pairs</span>
                        <span>Public book</span>
                    </div>
                </aside>

                <main class="auth-card">
                    <div class="tabs" id="tabs">
                        <button type="button" data-tab="login" class="${this.mode === 'login' ? 'active' : ''}">Sign in</button>
                        <button type="button" data-tab="register" class="${this.mode === 'register' ? 'active' : ''}">Create account</button>
                    </div>

                    <h2 id="title">${this.mode === 'login' ? 'Sign in.' : 'Create an account.'}</h2>
                    <p class="sub" id="sub">${this.mode === 'login' ? 'Pick up where you left off. Place a bid, lift an ask.' : 'Pick a username and a password. You will start with zero positions.'}</p>

                    <div class="error" id="error" role="alert"></div>

                    <form id="auth-form" novalidate>
                        <div class="field">
                            <label for="username">Username</label>
                            <input type="text" id="username" name="username" autocomplete="username" required minlength="3" maxlength="32" pattern="[A-Za-z0-9_\-]+" placeholder="rakesh_j">
                        </div>
                        <div class="field">
                            <label for="password">Password</label>
                            <input type="password" id="password" name="password" autocomplete="${this.mode === 'login' ? 'current-password' : 'new-password'}" required minlength="8" placeholder="at least 8 characters">
                        </div>
                        <button type="submit" class="btn solid submit" id="submit">
                            <span id="submit-label">${this.mode === 'login' ? 'Sign in' : 'Create account'}</span>
                        </button>
                    </form>

                    <p class="hint">
                        <span id="hint">${this.mode === 'login' ? 'New here? ' : 'Already have one? '}</span>
                        <a href="#" id="switch-link">${this.mode === 'login' ? 'Create an account' : 'Sign in'}</a>
                    </p>
                </main>
            </div>
        `;
    }

    mount(container) {
        this.bindEvents(container);
        this.animateIn();
    }

    animateIn() {
        if (typeof gsap === 'undefined') return;

        gsap.from('.auth-side .brand-link', { y: 30, opacity: 0, duration: 0.8, ease: 'expo.out', delay: 0.1 });
        gsap.from('.auth-side h1', { y: 40, opacity: 0, duration: 1, ease: 'expo.out', delay: 0.2 });
        gsap.from('.auth-side .pitch', { y: 20, opacity: 0, duration: 0.8, ease: 'expo.out', delay: 0.3 });
        gsap.from('.auth-side .meta span', { y: 20, opacity: 0, stagger: 0.1, duration: 0.6, delay: 0.4 });

        gsap.from('.auth-card .tabs', { y: 30, opacity: 0, duration: 0.8, ease: 'expo.out', delay: 0.2 });
        gsap.from('.auth-card h2', { y: 30, opacity: 0, duration: 0.8, ease: 'expo.out', delay: 0.3 });
        gsap.from('.auth-card .sub', { y: 20, opacity: 0, duration: 0.6, ease: 'expo.out', delay: 0.35 });
        gsap.from('.auth-card .field', { y: 20, opacity: 0, stagger: 0.1, duration: 0.6, ease: 'expo.out', delay: 0.4 });
        gsap.from('.auth-card .submit', { y: 20, opacity: 0, duration: 0.6, ease: 'expo.out', delay: 0.6 });
        gsap.from('.auth-card .hint', { y: 20, opacity: 0, duration: 0.6, ease: 'expo.out', delay: 0.7 });
    }

    bindEvents(container) {
        const tabs = container.querySelector('#tabs');
        const title = container.querySelector('#title');
        const sub = container.querySelector('#sub');
        const submitLabel = container.querySelector('#submit-label');
        const hint = container.querySelector('#hint');
        const switchLink = container.querySelector('#switch-link');
        const errorBox = container.querySelector('#error');
        const form = container.querySelector('#auth-form');
        const passwordField = container.querySelector('#password');
        const hasGsap = typeof gsap !== 'undefined';

        const setMode = (next) => {
            if (this.mode === next) return;
            this.mode = next;

            const applyTabState = () => {
                for (const btn of tabs.querySelectorAll('button')) {
                    btn.classList.toggle('active', btn.dataset.tab === this.mode);
                }
            };
            if (hasGsap) {
                gsap.to([...tabs.querySelectorAll('button')], {
                    duration: 0.3,
                    ease: 'power2.out',
                    onComplete: applyTabState
                });
            } else {
                applyTabState();
            }

            const configs = {
                login: {
                    title: 'Sign in.',
                    sub: 'Pick up where you left off. Place a bid, lift an ask.',
                    submitLabel: 'Sign in',
                    hint: 'New here? ',
                    switchLink: 'Create an account',
                    autocomplete: 'current-password'
                },
                register: {
                    title: 'Create an account.',
                    sub: 'Pick a username and a password. You will start with zero positions.',
                    submitLabel: 'Create account',
                    hint: 'Already have one? ',
                    switchLink: 'Sign in',
                    autocomplete: 'new-password'
                }
            };

            const cfg = configs[next];
            tabs.dataset.active = next;
            title.textContent = cfg.title;
            sub.textContent = cfg.sub;
            submitLabel.textContent = cfg.submitLabel;
            hint.textContent = cfg.hint;
            switchLink.textContent = cfg.switchLink;
            passwordField.setAttribute('autocomplete', cfg.autocomplete);
            errorBox.classList.remove('show');

            if (hasGsap) {
                gsap.fromTo(title, { opacity: 0, y: 10 }, { opacity: 1, y: 0, duration: 0.3, ease: 'expo.out' });
                gsap.fromTo(sub, { opacity: 0, y: 10 }, { opacity: 1, y: 0, duration: 0.3, ease: 'expo.out' });
                gsap.fromTo(hint, { opacity: 0 }, { opacity: 1, duration: 0.3 });
                gsap.fromTo(switchLink, { opacity: 0 }, { opacity: 1, duration: 0.3 });
            }
        };

        tabs.addEventListener('click', (e) => {
            const btn = e.target.closest('button[data-tab]');
            if (btn) setMode(btn.dataset.tab);
        });

        switchLink.addEventListener('click', (e) => {
            e.preventDefault();
            setMode(this.mode === 'login' ? 'register' : 'login');
        });

        const showError = (msg) => {
            errorBox.textContent = msg;
            errorBox.classList.add('show');
            if (hasGsap) gsap.from(errorBox, { y: -10, opacity: 0, duration: 0.3, ease: 'expo.out' });
        };

        form.addEventListener('submit', async (e) => {
            e.preventDefault();
            errorBox.classList.remove('show');
            const username = container.querySelector('#username').value.trim();
            const password = container.querySelector('#password').value;
            const submitBtn = container.querySelector('#submit');
            submitBtn.disabled = true;
            if (hasGsap) gsap.to(submitBtn, { scale: 0.98, duration: 0.1 });

            try {
                if (this.mode === 'login') {
                    await this.authStore.login(username, password);
                } else {
                    await this.authStore.register(username, password);
                }
                if (hasGsap) gsap.to(submitBtn, { scale: 1, duration: 0.3, ease: 'elastic.out(1, 0.5)' });
                window.navigate('/trade');
            } catch (err) {
                if (hasGsap) gsap.to(submitBtn, { scale: 1, duration: 0.2 });
                showError(err.message || 'Authentication failed');
            } finally {
                submitBtn.disabled = false;
            }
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

        // Input focus animations
        container.querySelectorAll('.field input').forEach(input => {
            input.addEventListener('focus', () => input.parentElement.classList.add('focused'));
            input.addEventListener('blur', () => input.parentElement.classList.remove('focused'));
        });
    }

    destroy() {}
}