import { Link } from '@inertiajs/react';

import { integer, partyName } from '../lib/format';

export interface Results {
    count: number;
    deputies: { name: string; party: string; state: string; url: string }[];
}

interface Props {
    /** Missing when nothing was searched for. */
    results: Results | null;
    /** What choosing someone does, when it isn't opening their page. */
    action?: string;
    onChoose?: () => void;
}

/** The place of the results always exists, so that screen readers notice when they change. */
export default function SearchResults({ results, action, onChoose }: Props) {
    return (
        <div aria-live="polite">
            {results && (
                <div className="mt-2 rounded-md border border-tline bg-card px-3.5">
                    {results.count === 0 ? (
                        <p className="py-4">Nenhum deputado encontrado. Confira o nome ou busque pelo estado.</p>
                    ) : (
                        <>
                            <ul>
                                {results.deputies.map((deputy) => (
                                    <li key={deputy.url} className="border-b border-line">
                                        <Link
                                            href={deputy.url}
                                            preserveScroll={action !== undefined}
                                            preserveState={action !== undefined}
                                            onSuccess={onChoose}
                                            className="flex min-h-14 flex-col justify-center py-1.5 no-underline"
                                        >
                                            <span className="font-bold underline">
                                                {action && <span className="sr-only">{action} </span>}
                                                {deputy.name}
                                            </span>
                                            <span className="text-sm text-tx3">
                                                {partyName(deputy.party)}, {deputy.state}
                                            </span>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                            <p className="py-3 text-sm text-tx2">{summary(results)}</p>
                        </>
                    )}
                </div>
            )}
        </div>
    );
}

function summary({ count, deputies }: Results): string {
    if (count > deputies.length) {
        return `Mostrando ${deputies.length} de ${integer(count)} deputados. Escreva mais para diminuir a lista.`;
    }

    return count === 1 ? '1 deputado encontrado.' : `${count} deputados encontrados.`;
}
