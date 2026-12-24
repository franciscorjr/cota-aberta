import { Link } from '@inertiajs/react';

import { integer } from '../lib/format';

export interface Unranked {
    name: string;
    days: number;
    url: string;
}

/** People that a search found, but who were in office for too few days to have a position. */
export default function UnrankedList({ people, minDays }: { people: Unranked[]; minDays: number }) {
    if (people.length === 0) {
        return null;
    }

    return (
        <ul className="mt-5 flex flex-col gap-3 rounded-md bg-soft p-5">
            {people.map((person) => (
                <li key={person.url} className="break-words">
                    Fora do ranking:{' '}
                    <Link href={person.url} className="font-bold">
                        {person.name}
                    </Link>{' '}
                    ficou {integer(person.days)} {person.days === 1 ? 'dia' : 'dias'} no cargo em meses consolidados. O
                    mínimo é {minDays}.
                </li>
            ))}
        </ul>
    );
}
