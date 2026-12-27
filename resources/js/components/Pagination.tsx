import { Link } from '@inertiajs/react';

interface Props {
    page: number;
    pages: number;
    previousUrl: string | null;
    nextUrl: string | null;
    /** The heading of the list, where the reader goes on after changing the page. */
    headingId: string;
}

export default function Pagination({ page, pages, previousUrl, nextUrl, headingId }: Props) {
    if (pages <= 1) {
        return null;
    }

    const goToList = () => {
        const heading = document.getElementById(headingId);
        heading?.scrollIntoView();
        heading?.focus({ preventScroll: true });
    };
    const link = (href: string | null, label: string) =>
        href ? (
            <Link
                href={href}
                preserveScroll
                preserveState
                onSuccess={goToList}
                className="button-link min-w-24 min-[22.5rem]:min-w-28"
            >
                {label}
            </Link>
        ) : (
            <span className="min-w-24 min-[22.5rem]:min-w-28" />
        );

    return (
        <nav aria-label="Páginas" className="mt-6 flex flex-wrap items-center justify-between gap-3">
            {link(previousUrl, 'Anterior')}
            <span className="text-center text-sm text-tx2">
                Página {page} de {pages}
            </span>
            {link(nextUrl, 'Próxima')}
        </nav>
    );
}
