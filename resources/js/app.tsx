import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

import { focusTitleOfNewPages } from './lib/focus';

void createInertiaApp({
    serverHead: true,
    progress: {
        // The style is in app.css, because the site doesn't allow inline ones.
        includeCSS: false,
    },
});

if (typeof document !== 'undefined') {
    focusTitleOfNewPages();
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
