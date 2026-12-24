import type { ReactNode } from 'react';

/** A question that opens its answer. A link to `id` opens it too, because the target is inside. */
export default function Explanation({ title, id, children }: { title: string; id?: string; children: ReactNode }) {
    return (
        <details className="group border-b border-line">
            <summary className="flex min-h-13 list-none items-center justify-between gap-3 font-bold text-ac [&::-webkit-details-marker]:hidden">
                <span>{title}</span>
                <Chevron className="group-open:rotate-180" />
            </summary>
            <p id={id} className="scroll-mt-20 pb-4">
                {children}
            </p>
        </details>
    );
}

export function Chevron({ className = '' }: { className?: string }) {
    return (
        <svg
            className={`flex-none ${className}`}
            aria-hidden="true"
            width="20"
            height="20"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeLinejoin="round"
        >
            <path d="M6 9l6 6 6-6" />
        </svg>
    );
}
