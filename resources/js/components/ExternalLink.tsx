import type { ReactNode } from 'react';

interface Props {
    href: string;
    className?: string;
    children: ReactNode;
}

/** The only way out of the site, and of a conversation that would end. It always opens a new tab, and says so. */
export default function ExternalLink({ href, className, children }: Props) {
    return (
        <a href={href} target="_blank" rel="noopener noreferrer" className={className}>
            {/* The text keeps the room of the icon, so the icon never goes to a line of its own. */}
            <span className="min-w-0 pr-[19px]">{children}</span>
            <svg
                className="-ml-[13px] inline-block flex-none opacity-70"
                aria-hidden="true"
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.5"
                strokeLinecap="round"
                strokeLinejoin="round"
            >
                <path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6" />
            </svg>
            <span className="sr-only"> (abre em nova guia)</span>
        </a>
    );
}
