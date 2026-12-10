const HOVER_SELECTOR = [
    'a', 'button', '[data-link]', 'label', 'summary', '[role="button"]',
    '.ob-row', '.feed-row', '.order-row', '.tab', '.tf',
    '.side-toggle button', '.type-pills button', '.quick-fills button',
    '.cancel-btn', '.submit', '.symbol-selector', '.smooth-scroll',
].join(', ');
const TEXT_SELECTOR = 'input, textarea, [contenteditable="true"]';
const MEDIA_SELECTOR = '.chart-host, .chart-host canvas, canvas.spark';

/**
 * Custom cursor: an instant dot plus a lagging ring, both in `difference`
 * blend mode so they stay readable on cream and ink alike.
 *
 * Hover states are delegated at document level, so the cursor keeps working
 * across every view and every dynamically rendered row without re-binding.
 */
export class Cursor {
    constructor() {
        this.root = document.querySelector('.cursor');
        this.dot = this.root?.querySelector('.cursor-dot');
        this.ring = this.root?.querySelector('.cursor-ring');
        this.running = false;
        this.visible = false;
        this.raf = null;
        this.reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        this.finePointer = window.matchMedia('(pointer: fine)');

        if (!this.root || !this.dot || !this.ring || !this.finePointer.matches) {
            return;
        }

        this.target = { x: -100, y: -100 };
        this.dotPos = { x: -100, y: -100 };
        this.ringPos = { x: -100, y: -100 };

        this.handlers = {
            move: (e) => this.onMove(e),
            over: (e) => this.updateState(e),
            down: () => this.root.classList.add('press'),
            up: () => this.root.classList.remove('press'),
            enter: () => this.show(),
            leave: () => this.hide(),
            blur: () => this.postponeHide(),
        };

        document.addEventListener('mousemove', this.handlers.move, { passive: true });
        document.addEventListener('mouseover', this.handlers.over, { passive: true });
        document.addEventListener('mousedown', this.handlers.down, { passive: true });
        window.addEventListener('mouseup', this.handlers.up, { passive: true });
        document.addEventListener('mouseenter', this.handlers.enter, { passive: true });
        document.addEventListener('mouseleave', this.handlers.leave, { passive: true });
        window.addEventListener('blur', this.handlers.blur);

        this.hide();
        this.start();
    }

    onMove(e) {
        this.target.x = e.clientX;
        this.target.y = e.clientY;
        this.show();
    }

    updateState(e) {
        const target = e.target;
        if (!(target instanceof Element) || !this.root) return;
        this.root.classList.toggle('text', !!(target.closest(TEXT_SELECTOR) && !target.closest(MEDIA_SELECTOR)));
        this.root.classList.toggle('media', !!target.closest(MEDIA_SELECTOR));
        this.root.classList.toggle('hover', !!target.closest(HOVER_SELECTOR));
    }

    show() {
        if (this.visible || !this.root) return;
        this.visible = true;
        this.root.classList.remove('cursor-hidden');
    }

    hide() {
        if (!this.root) return;
        this.visible = false;
        this.root.classList.add('cursor-hidden');
    }

    postponeHide() {
        window.clearTimeout(this.hideTimer);
        this.hideTimer = window.setTimeout(() => this.hide(), 400);
    }

    start() {
        if (this.running) return;
        this.running = true;

        const easeDot = this.reducedMotion ? 1 : 0.85;
        const easeRing = this.reducedMotion ? 1 : 0.16;

        const loop = () => {
            if (!this.running) return;
            this.dotPos.x += (this.target.x - this.dotPos.x) * easeDot;
            this.dotPos.y += (this.target.y - this.dotPos.y) * easeDot;
            this.ringPos.x += (this.target.x - this.ringPos.x) * easeRing;
            this.ringPos.y += (this.target.y - this.ringPos.y) * easeRing;

            const dx = `translate3d(${Math.round(this.dotPos.x * 100) / 100}px, ${Math.round(this.dotPos.y * 100) / 100}px, 0)`;
            const rx = `translate3d(${Math.round(this.ringPos.x * 100) / 100}px, ${Math.round(this.ringPos.y * 100) / 100}px, 0)`;
            if (this.dot) this.dot.style.transform = dx;
            if (this.ring) this.ring.style.transform = rx;

            this.raf = requestAnimationFrame(loop);
        };
        loop();
    }

    /** Kept for view mounts; hover tracking is delegated, nothing to re-bind. */
    refresh() {}

    stop() {
        this.running = false;
        if (this.raf) cancelAnimationFrame(this.raf);
    }

    destroy() {
        this.stop();
        document.removeEventListener('mousemove', this.handlers.move);
        document.removeEventListener('mouseover', this.handlers.over);
        document.removeEventListener('mousedown', this.handlers.down);
        window.removeEventListener('mouseup', this.handlers.up);
        document.removeEventListener('mouseenter', this.handlers.enter);
        document.removeEventListener('mouseleave', this.handlers.leave);
        window.removeEventListener('blur', this.handlers.blur);
    }
}
