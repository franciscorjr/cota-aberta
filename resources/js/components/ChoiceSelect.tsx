import { router } from '@inertiajs/react';

import type { Choice } from '../lib/types';

/** A field whose options are addresses. Choosing one opens it at once. */
export default function ChoiceSelect({ label, choices }: { label: string; choices: Choice[] }) {
    return (
        <label className="flex min-w-0 flex-col gap-1.5 text-sm font-bold">
            {label}
            <select
                value={choices.find((choice) => choice.selected)?.url}
                onChange={(event) => router.visit(event.target.value, { preserveScroll: true, preserveState: true })}
                className="min-h-12 w-full rounded-md border border-field bg-card px-2.5 text-base font-medium text-tx"
            >
                {choices.map((choice) => (
                    <option key={choice.url} value={choice.url}>
                        {choice.label}
                    </option>
                ))}
            </select>
        </label>
    );
}
