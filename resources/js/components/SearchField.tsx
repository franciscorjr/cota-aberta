import { router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, type RefObject } from 'react';

interface Props {
    /** The page that answers, and its parameter for the text. */
    action: string;
    field: string;
    label: string;
    /** The text the page was made with. */
    value: string;
    /** The other parameters of the page, which the form keeps. */
    otherFields: [string, string][];
    text: string;
    onChange: (text: string) => void;
    /** The last text the server answered. It may have dropped it, so it isn't asked again. */
    answered: RefObject<string | null>;
    large?: boolean;
}

const DELAY = 300;

/** Searches while the visitor types. Without JavaScript, it is a common form. */
export default function SearchField({
    action,
    field,
    label,
    value,
    otherFields,
    text,
    onChange,
    answered,
    large = false,
}: Props) {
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
        if (wanted === value || wanted === answered.current || isOpeningOther.current) {
            return;
        }
        const data = Object.fromEntries(wanted ? [...otherFields, [field, wanted]] : otherFields);
        router.get(action, data, {
            replace: true,
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => {
                answered.current = wanted;
            },
        });
    }, [text, value, action, field, otherFields, answered]);

    // ...and their answer starts the wait again, now with the filters it brought.
    useEffect(() => {
        const timer = setTimeout(search, DELAY);

        return () => clearTimeout(timer);
    }, [search]);

    return (
        <form
            action={action}
            role="search"
            onSubmit={(event) => {
                event.preventDefault();
                search();
            }}
        >
            {otherFields.map(([name, value]) => (
                <input key={name} type="hidden" name={name} value={value} />
            ))}
            <label className={`flex min-w-0 flex-col gap-1.5 font-bold ${large ? '' : 'text-sm'}`}>
                {label}
                <input
                    type="search"
                    name={field}
                    value={text}
                    onChange={(event) => onChange(event.target.value)}
                    maxLength={60}
                    autoComplete="off"
                    spellCheck={false}
                    enterKeyHint="search"
                    className={`w-full rounded-md bg-card px-3 font-medium text-tx ${large ? 'min-h-14 border-2 border-tx text-[1.0625rem]' : 'min-h-12 border border-field text-base'}`}
                />
            </label>
        </form>
    );
}
