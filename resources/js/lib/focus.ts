import { router } from '@inertiajs/react';

/**
 * Moves the focus to the title of each new page, as a browser would start over without Inertia.
 * Filters, periods and searches keep the path, so they keep the focus where it was.
 */
export function focusTitleOfNewPages() {
    let path = window.location.pathname;

    router.on('navigate', ({ detail }) => {
        const { pathname, hash } = new URL(detail.page.url, window.location.origin);
        const isSamePage = pathname === path;
        path = pathname;
        if (isSamePage || hash || detail.type === 'initial') {
            return;
        }

        const title = document.querySelector('h1');
        title?.setAttribute('tabindex', '-1');
        title?.focus({ preventScroll: true });
    });
}
