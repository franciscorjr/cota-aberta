import type { MouseEvent as ReactMouseEvent } from 'react';

const STORAGE_KEY = 'cota-tema';

type Theme = 'light' | 'dark';

/** The last theme that was asked for, which the browser may not have put on the page yet. */
let asked: Theme | null = null;

function save(theme: Theme) {
    try {
        localStorage.setItem(STORAGE_KEY, theme);
    } catch {
        // Without storage, the choice lasts until the page is loaded again.
    }
}

/** Where the circle of the new theme starts, and how far the most distant corner of the screen is. */
function placeCircle(button: HTMLElement) {
    const icon = [...button.querySelectorAll('svg')].find((svg) => svg.getBoundingClientRect().width > 0) ?? button;
    const { left, top, width, height } = icon.getBoundingClientRect();
    const [x, y] = [left + width / 2, top + height / 2];
    const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));

    const { style } = document.documentElement;
    style.setProperty('--theme-x', `${x}px`);
    style.setProperty('--theme-y', `${y}px`);
    style.setProperty('--theme-radius', `${radius}px`);
}

/** While the animation runs, the browser gives the clicks to the root, and not to what is under the pointer. */
function passClickOn(transition: ViewTransition) {
    const root = document.documentElement;
    const ended = new AbortController();
    const { signal } = ended;
    void transition.finished.finally(() => ended.abort());

    const keepFocus = (event: MouseEvent) => {
        if (event.target === root) {
            event.preventDefault();
        }
    };
    const passOn = (event: MouseEvent) => {
        if (event.target === root) {
            ended.abort();
            transition.skipTransition();
            document.elementFromPoint(event.clientX, event.clientY)?.dispatchEvent(new MouseEvent('click', event));
        }
    };
    document.addEventListener('mousedown', keepFocus, { signal });
    document.addEventListener('click', passOn, { signal });
}

function flip(event: ReactMouseEvent<HTMLButtonElement>) {
    const root = document.documentElement;
    const theme = (asked ?? root.dataset.theme) === 'dark' ? 'light' : 'dark';
    const apply = () => {
        root.dataset.theme = theme;
    };
    asked = theme;
    save(theme);

    if (!('startViewTransition' in document) || matchMedia('(prefers-reduced-motion: reduce)').matches) {
        apply();

        return;
    }

    placeCircle(event.currentTarget);
    // Another click ends this animation, and the browser still applies the themes in order...
    const transition = document.startViewTransition(apply);
    transition.ready.catch(() => {});
    passClickOn(transition);
}

/** The theme lives outside React, so this never has to know which one is active. */
export default function ThemeButton() {
    return (
        <button
            type="button"
            onClick={flip}
            className="flex h-11 items-center gap-2 px-2.5 wide:-mr-2.5 text-[0.9375rem] font-semibold"
        >
            <svg
                className="theme-moon"
                aria-hidden="true"
                width="21"
                height="21"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinejoin="round"
            >
                <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z" />
            </svg>
            <svg
                className="theme-sun"
                aria-hidden="true"
                width="22"
                height="22"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
            >
                <circle cx="12" cy="12" r="4.2" />
                <path d="M12 2.5v2.3M12 19.2v2.3M2.5 12h2.3M19.2 12h2.3M5.3 5.3l1.6 1.6M17.1 17.1l1.6 1.6M18.7 5.3l-1.6 1.6M6.9 17.1l-1.6 1.6" />
            </svg>
            <span className="max-wide:sr-only">Trocar tema</span>
        </button>
    );
}
