import { date } from '../lib/format';

/** A role, a party or a time in office, whose last day is missing while it goes on. */
export interface Days {
    name?: string;
    firstDay: string;
    lastDay: string | null;
}

export function daysText({ firstDay, lastDay }: Days): string {
    if (firstDay === lastDay) {
        return `em ${date(firstDay)}`;
    }

    return lastDay ? `de ${date(firstDay)} a ${date(lastDay)}` : `desde ${date(firstDay)}`;
}

interface Props {
    days: Days[];
    /** How many are always visible. */
    visible: number;
    moreLabel: string;
    /** Comes before the dates when there is no name. */
    prefix?: string;
}

export default function DaysList({ days, visible, moreLabel, prefix }: Props) {
    const list = (items: Days[]) => (
        <ul className="flex flex-col gap-1.5">
            {items.map((item) => (
                <li key={`${item.name}${item.firstDay}${item.lastDay}`}>
                    {item.name && <span className="font-semibold">{item.name}, </span>}
                    {prefix} {daysText(item)}
                </li>
            ))}
        </ul>
    );

    return (
        <>
            {list(days.slice(0, visible))}
            {days.length > visible && (
                <details>
                    <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                        {moreLabel}
                    </summary>
                    {list(days.slice(visible))}
                </details>
            )}
        </>
    );
}
