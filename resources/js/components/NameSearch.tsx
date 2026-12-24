import { router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, type RefObject } from 'react';

export interface NameFilter {
    name: string;
    /** The other filters, which the form keeps. */
    otherFields: [string, string][];
}

interface Props {
    filter: NameFilter;
    text: string;
    onChange: (text: string) => void;
    /** The last text the server answered. It may have dropped it, so it isn't asked again. */
    answered: RefObject<string | null>;
}

const DELAY = 300;

/** Filters the ranking while the visitor types. Without JavaScript, it is a common form. */
export default function NameSearch({ filter, text, onChange, answered }: Props) {
    const { name, otherFields } = filter;
    const isOpeningOther = useRef(false);

    // Visits that aren't from this field, such as another filter, must not be interrupted by it...
    useEffect(() => {
        const stopStart = router.on('start', ({ detail }) => {
            isOpeningOther.current = !detail.visit.replace;
        });
        const stopFinish = router.on('finish', () => {
            isOpeningOther.current = false;
        });

        return () => {
            stopStart();
            stopFinish();
        };
    }, []);

    const search = useCallback(() => {
        const wanted = text.trim();
        if (wanted === name || wanted === answered.current || isOpeningOther.current) {
            return;
        }
        const data = Object.fromEntries(wanted ? [...otherFields, ['nome', wanted]] : otherFields);
        router.get('/ranking', data, {
            replace: true,
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                answered.current = wanted;
            },
        });
    }, [text, name, otherFields, answered]);

    // ...and their answer starts the wait again, now with the filters it brought.
    useEffect(() => {
        const timer = setTimeout(search, DELAY);

        return () => clearTimeout(timer);
    }, [search]);

    return (
        <form
            action="/ranking"
            role="search"
            onSubmit={(event) => {
                event.preventDefault();
                search();
            }}
        >
            {otherFields.map(([field, value]) => (
                <input key={field} type="hidden" name={field} value={value} />
            ))}
            <label className="flex min-w-0 flex-col gap-1.5 text-sm font-bold">
                Nome do deputado
                <input
                    type="search"
                    name="nome"
                    value={text}
                    onChange={(event) => onChange(event.target.value)}
                    maxLength={60}
                    autoComplete="off"
                    spellCheck={false}
                    enterKeyHint="search"
                    className="min-h-12 w-full rounded-md border border-field bg-card px-3 text-base font-medium text-tx"
                />
            </label>
        </form>
    );
}
