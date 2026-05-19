const cursor = document.querySelector('.cursor');
if (cursor) {
    let mx = window.innerWidth / 2;
    let my = window.innerHeight / 2;
    let cx = mx;
    let cy = my;

    document.addEventListener('mousemove', (e) => {
        mx = e.clientX;
        my = e.clientY;
    });

    function tick() {
        cx += (mx - cx) * 0.18;
        cy += (my - cy) * 0.18;
        cursor.style.transform = `translate(${cx}px, ${cy}px) translate(-50%, -50%)`;
        requestAnimationFrame(tick);
    }
    tick();

    document.addEventListener('mouseleave', () => {
        cursor.style.opacity = '0';
    });
    document.addEventListener('mouseenter', () => {
        cursor.style.opacity = '1';
    });
}

export function bindHoverImage(elements) {
    if (!cursor) return;
    for (const el of elements) {
        el.addEventListener('mouseenter', () => {
            const url = el.dataset.image;
            if (!url) return;
            cursor.classList.add('large');
            cursor.style.backgroundImage = `url(${url})`;
        });
        el.addEventListener('mouseleave', () => {
            cursor.classList.remove('large');
            cursor.style.backgroundImage = 'none';
        });
    }
}
