import { Link } from '@inertiajs/react';
import { useRef, type FocusEvent, type KeyboardEvent } from 'react';

const LINKS = [
    { href: '/', label: 'Início' },
    { href: '/ranking', label: 'Ranking' },
    { href: '/comparar', label: 'Comparar' },
    { href: '/perguntar', label: 'Perguntar' },
    { href: '/metodologia', label: 'Metodologia' },
];

interface Props {
    path: string;
    /** Whether the site answers questions. */
    asks: boolean;
}

function Links({ path, asks, className, onChoose }: Props & { className: string; onChoose?: () => void }) {
    return LINKS.filter(({ href }) => asks || href !== '/perguntar').map(({ href, label }) => (
        <Link
            key={href}
            href={href}
            onClick={onChoose}
            aria-current={path === href ? 'page' : undefined}
            className={`flex min-h-11 items-center font-semibold aria-[current]:underline aria-[current]:decoration-2 aria-[current]:underline-offset-4 ${className}`}
        >
            {label}
        </Link>
    ));
}

/** The same links side by side or, in narrow screens, behind a button that needs no JavaScript to open. */
export default function Menu({ path, asks }: Props) {
    const details = useRef<HTMLDetailsElement>(null);
    const close = () => {
        details.current?.removeAttribute('open');
    };
    const closeWithEscape = (event: KeyboardEvent) => {
        if (event.key === 'Escape' && details.current?.open) {
            close();
            details.current.querySelector('summary')?.focus();
        }
    };
    // The open menu covers the page, so it never stays open over what has the focus...
    const closeWhenLeft = (event: FocusEvent) => {
        if (event.relatedTarget && !details.current?.contains(event.relatedTarget)) {
            close();
        }
    };

    return (
        <>
            <nav aria-label="Principal" className="ml-auto flex gap-7 max-wide:hidden">
                <Links path={path} asks={asks} className="" />
            </nav>
            <details
                ref={details}
                onKeyDown={closeWithEscape}
                onBlur={closeWhenLeft}
                className="group ml-auto wide:hidden"
            >
                <summary className="flex min-h-11 list-none items-center gap-2 px-1.5 text-[0.9375rem] font-semibold [&::-webkit-details-marker]:hidden">
                    <svg
                        aria-hidden="true"
                        width="20"
                        height="20"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2.2"
                        strokeLinecap="round"
                    >
                        <path className="group-open:hidden" d="M4 7h16M4 12h16M4 17h16" />
                        <path className="hidden group-open:inline" d="M6 6l12 12M18 6L6 18" />
                    </svg>
                    <span className="group-open:hidden">Abrir menu</span>
                    <span className="hidden group-open:inline">Fechar menu</span>
                </summary>
                <nav
                    aria-label="Principal"
                    className="absolute inset-x-0 top-full z-10 border-y border-line bg-bg shadow-lg"
                >
                    <div className="wrap flex flex-col py-2">
                        <Links
                            path={path}
                            asks={asks}
                            className="min-h-13 border-line text-lg not-last:border-b"
                            onChoose={close}
                        />
                    </div>
                </nav>
            </details>
        </>
    );
}
