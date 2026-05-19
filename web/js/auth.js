import { api, setSession, getToken } from '/js/api.js';

if (getToken()) location.replace('/trade.html');

const tabs = document.getElementById('tabs');
const title = document.getElementById('title');
const sub = document.getElementById('sub');
const submitLabel = document.getElementById('submit-label');
const hint = document.getElementById('hint');
const switchLink = document.getElementById('switch-link');
const errorBox = document.getElementById('error');
const form = document.getElementById('auth-form');
const passwordField = document.getElementById('password');

let mode = 'login';

function setMode(next) {
    mode = next;
    for (const btn of tabs.querySelectorAll('button')) {
        btn.classList.toggle('active', btn.dataset.tab === mode);
    }
    if (mode === 'login') {
        title.textContent = 'Sign in.';
        sub.textContent = 'Pick up where you left off. Place a bid, lift an ask.';
        submitLabel.textContent = 'Sign in';
        hint.textContent = 'New here? ';
        switchLink.textContent = 'Create an account';
        passwordField.setAttribute('autocomplete', 'current-password');
    } else {
        title.textContent = 'Create an account.';
        sub.textContent = 'Pick a username and a password. You will start with zero positions.';
        submitLabel.textContent = 'Create account';
        hint.textContent = 'Already have one? ';
        switchLink.textContent = 'Sign in';
        passwordField.setAttribute('autocomplete', 'new-password');
    }
    errorBox.classList.remove('show');
}

tabs.addEventListener('click', (e) => {
    const btn = e.target.closest('button[data-tab]');
    if (btn) setMode(btn.dataset.tab);
});

switchLink.addEventListener('click', (e) => {
    e.preventDefault();
    setMode(mode === 'login' ? 'register' : 'login');
});

function showError(msg) {
    errorBox.textContent = msg;
    errorBox.classList.add('show');
}

form.addEventListener('submit', async (e) => {
    e.preventDefault();
    errorBox.classList.remove('show');
    const username = document.getElementById('username').value.trim();
    const password = document.getElementById('password').value;
    const submitBtn = document.getElementById('submit');
    submitBtn.disabled = true;
    try {
        const result = mode === 'login'
            ? await api.login(username, password)
            : await api.register(username, password);
        setSession(result.token, { user_id: result.user_id, username: result.username });
        location.replace('/trade.html');
    } catch (err) {
        showError(err.message || 'Authentication failed');
    } finally {
        submitBtn.disabled = false;
    }
});
