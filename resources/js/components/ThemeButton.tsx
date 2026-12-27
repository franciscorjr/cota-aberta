const STORAGE_KEY = 'cota-tema';

function flip() {
    const root = document.documentElement;
    const theme = root.dataset.theme === 'dark' ? 'light' : 'dark';
    root.dataset.theme = theme;

    try {
        localStorage.setItem(STORAGE_KEY, theme);
    } catch {
        // Without storage, the choice lasts until the page is loaded again.
    }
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
