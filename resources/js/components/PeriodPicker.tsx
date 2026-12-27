import { Link } from '@inertiajs/react';

import type { Choice, PeriodChoices } from '../lib/types';

function Segments({ label, choices }: { label: string; choices: Choice[] }) {
    return (
        <nav aria-label={label} className="flex flex-wrap gap-0.5 rounded-lg bg-soft p-1">
            {choices.map((choice) => (
                <Link
                    key={choice.url}
                    href={choice.url}
                    preserveScroll
                    preserveState
                    aria-current={choice.selected ? 'true' : undefined}
                    className="flex min-h-11 flex-1 items-center justify-center rounded-[5px] px-1 text-sm font-bold text-tx no-underline first:flex-[1.45] aria-[current]:bg-seg aria-[current]:text-onseg"
                >
                    {choice.label}
                </Link>
            ))}
        </nav>
    );
}

export default function PeriodPicker({ period }: { period: PeriodChoices }) {
    return (
        <div className="flex flex-col gap-2">
            {period.legislatures.length > 0 && <Segments label="Legislatura" choices={period.legislatures} />}
            <Segments label="Período" choices={period.periods} />
        </div>
    );
}
