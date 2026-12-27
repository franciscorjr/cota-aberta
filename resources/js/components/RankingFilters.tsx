import { Link } from '@inertiajs/react';
import { useRef, useState } from 'react';

import type { Choice } from '../lib/types';
import ChoiceSelect from './ChoiceSelect';
import { Chevron } from './Explanation';
import SearchField from './SearchField';

export interface Filters {
    name: string;
    /** The filters other than the name. */
    otherFields: [string, string][];
    measures: Choice[];
    states: Choice[];
    parties: Choice[];
    expenses: Choice[];
    /** Counts the order too, when it is not the default one. */
    filterCount: number;
    clearUrl: string | null;
}

export default function RankingFilters({ filters }: { filters: Filters }) {
    const [isOpen, setIsOpen] = useState(false);
    const { filterCount, clearUrl } = filters;
    const [name, setName] = useState(filters.name);
    const answeredName = useRef<string | null>(null);

    return (
        <section
            aria-label="Filtros"
            className="flex flex-col gap-3.5 bg-tint px-5 pt-5 pb-3 max-wide:-mx-5 wide:rounded-lg wide:p-7"
        >
            <SearchField
                action="/ranking"
                field="nome"
                label="Nome do deputado"
                value={filters.name}
                otherFields={filters.otherFields}
                text={name}
                onChange={setName}
                answered={answeredName}
            />
            <button
                type="button"
                aria-expanded={isOpen}
                aria-controls="filtros"
                onClick={() => setIsOpen(!isOpen)}
                className="flex min-h-11 items-center justify-between gap-3 text-left font-bold text-ac wide:hidden"
            >
                <span>Mais filtros e ordem{filterCount > 0 && ` (${filterCount})`}</span>
                <Chevron className={isOpen ? 'rotate-180' : ''} />
            </button>
            <div id="filtros" className={`flex-col gap-3.5 wide:flex ${isOpen ? 'flex' : 'hidden'}`}>
                <ChoiceSelect label="Ordenar por" choices={filters.measures} />
                <div className="grid grid-cols-[repeat(auto-fit,minmax(7.5rem,1fr))] gap-2.5">
                    <ChoiceSelect label="Estado" choices={filters.states} />
                    <ChoiceSelect label="Partido" choices={filters.parties} />
                </div>
                <ChoiceSelect label="Tipo de despesa" choices={filters.expenses} />
            </div>
            {clearUrl && (
                <Link
                    href={clearUrl}
                    onClick={() => {
                        answeredName.current = '';
                        setName('');
                    }}
                    preserveScroll
                    preserveState
                    className="flex min-h-11 items-center self-start font-bold"
                >
                    Limpar filtros
                </Link>
            )}
        </section>
    );
}
