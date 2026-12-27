import { router } from '@inertiajs/react';
import { useState } from 'react';

import type { Choice } from '../lib/types';
import { useVisit } from '../lib/visit';
import VisitStatus from './VisitStatus';

/** A field whose options are addresses. Choosing one opens it at once. */
export default function ChoiceSelect({ label, choices }: { label: string; choices: Choice[] }) {
    // What was chosen stays while the page doesn't come, and only then. If it fails, the page is still the old one.
    const [chosen, setChosen] = useState<string | null>(null);
    const { state, follow } = useVisit();
    const choose = (url: string) => {
        const { onFinish, ...callbacks } = follow();
        setChosen(url);
        router.visit(url, {
            preserveScroll: true,
            preserveState: true,
            ...callbacks,
            onFinish: () => {
                onFinish();
                setChosen((current) => (current === url ? null : current));
            },
        });
    };

    return (
        <div className="min-w-0">
            <label className="flex flex-col gap-1.5 text-sm font-bold">
                {label}
                <select
                    value={chosen ?? choices.find((choice) => choice.selected)?.url}
                    onChange={(event) => choose(event.target.value)}
                    className="min-h-12 w-full rounded-md border border-field bg-card px-2.5 text-base font-medium text-tx"
                >
                    {choices.map((choice) => (
                        <option key={choice.url} value={choice.url}>
                            {choice.label}
                        </option>
                    ))}
                </select>
            </label>
            <VisitStatus state={state} />
        </div>
    );
}
