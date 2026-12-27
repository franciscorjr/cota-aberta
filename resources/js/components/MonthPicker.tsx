import { router } from '@inertiajs/react';
import { useState } from 'react';

import { monthLabel } from '../lib/format';
import type { MonthChoices } from '../lib/types';
import { useVisit } from '../lib/visit';
import VisitStatus from './VisitStatus';

interface Props {
    /** The page that answers. */
    action: string;
    months: MonthChoices;
    /** Whether the page already shows a range. */
    isRange: boolean;
}

/** Chooses the first and the last month of a range. Without JavaScript, it is a common form. */
export default function MonthPicker({ action, months, isRange }: Props) {
    const [first, setFirst] = useState(months.first);
    const [last, setLast] = useState(months.last);
    const { state, follow } = useVisit();
    const [isInverted, setIsInverted] = useState(false);
    const select = (name: string, label: string, value: string, onChange: (value: string) => void) => (
        <label className="flex min-w-0 flex-col gap-1.5 text-sm font-bold">
            {label}
            <select
                name={name}
                value={value}
                onChange={(event) => {
                    setIsInverted(false);
                    onChange(event.target.value);
                }}
                aria-describedby={isInverted ? 'meses-invertidos' : undefined}
                className="min-h-12 w-full rounded-md border border-field bg-card px-2.5 text-base font-medium text-tx"
            >
                {months.options.map((month) => (
                    <option key={month} value={month}>
                        {monthLabel(month)}
                    </option>
                ))}
            </select>
        </label>
    );

    return (
        <details open={isRange}>
            <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                Escolher meses
            </summary>
            <form
                action={action}
                aria-label="Meses"
                onSubmit={(event) => {
                    event.preventDefault();
                    // Codes such as `2025-03` are in the order of the months...
                    if (first > last) {
                        setIsInverted(true);
                        return;
                    }
                    router.get(
                        action,
                        { de: first, ate: last, ...Object.fromEntries(months.otherFields) },
                        { preserveScroll: true, preserveState: true, ...follow() },
                    );
                }}
                className="mt-1 flex flex-col gap-2.5"
            >
                {select('de', 'De', first, setFirst)}
                {select('ate', 'Até', last, setLast)}
                {months.otherFields.map(([name, value]) => (
                    <input key={name} type="hidden" name={name} value={value} />
                ))}
                <p id="meses-invertidos" role="alert" className="text-sm font-bold empty:hidden">
                    {isInverted && 'O primeiro mês precisa vir antes do último.'}
                </p>
                <button type="submit" className="button-link">
                    Comparar esses meses
                </button>
                <VisitStatus state={state} />
            </form>
        </details>
    );
}
