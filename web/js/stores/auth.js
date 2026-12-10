import { api, getToken, getUser, setSession, clearSession } from '../api.js';

const listeners = new Set();

export class AuthStore {
    constructor() {
        this.token = getToken();
        this.user = getUser();
    }

    isAuthenticated() {
        return !!this.token;
    }

    getToken() {
        return this.token;
    }

    getUser() {
        return this.user;
    }

    async login(username, password) {
        const result = await api.login(username, password);
        this.setSession(result.token, { user_id: result.user_id, username: result.username });
        return result;
    }

    async register(username, password) {
        const result = await api.register(username, password);
        this.setSession(result.token, { user_id: result.user_id, username: result.username });
        return result;
    }

    logout() {
        clearSession();
        this.token = null;
        this.user = null;
        this.notify();
    }

    setSession(token, user) {
        setSession(token, user);
        this.token = token;
        this.user = user;
        this.notify();
    }

    onAuthChange(listener) {
        listeners.add(listener);
        return () => listeners.delete(listener);
    }

    notify() {
        listeners.forEach(fn => fn(this.isAuthenticated()));
    }
}
