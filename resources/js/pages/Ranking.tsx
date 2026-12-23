import { Link } from '@inertiajs/react';

type Period = '2025' | '2026';
type Direction = 'maior' | 'menor';

interface Props {
    periodo: Period;
    sentido: Direction;
    deputies: { name: string; used_cents: number }[];
}

const periods: Period[] = ['2025', '2026'];
const directions: { value: Direction; label: string }[] = [
    { value: 'maior', label: 'Maior uso' },
    { value: 'menor', label: 'Menor uso' },
];

const reais = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' });

function FilterLink({ href, active, children }: { href: string; active: boolean; children: string }) {
    return (
        <Link
            href={href}
            aria-current={active ? 'true' : undefined}
            className="rounded border px-3 py-1 aria-[current]:bg-black aria-[current]:text-white"
        >
            {children}
        </Link>
    );
}

export default function Ranking({ periodo, sentido, deputies }: Props) {
    return (
        <main className="mx-auto max-w-2xl px-6 py-12">
            <Link href="/" className="underline">
                Início
            </Link>
            <h1 className="mt-4 text-3xl font-bold">Ranking de {periodo}</h1>
            <p role="note" className="mt-4 rounded border border-amber-700 bg-amber-50 p-3 text-amber-950">
                Página de teste. Os nomes e os valores são fictícios.
            </p>
            <nav aria-label="Filtros" className="mt-6 flex flex-wrap gap-2">
                {periods.map((period) => (
                    <FilterLink
                        key={period}
                        href={`/ranking?periodo=${period}&sentido=${sentido}`}
                        active={period === periodo}
                    >
                        {period}
                    </FilterLink>
                ))}
                {directions.map(({ value, label }) => (
                    <FilterLink
                        key={value}
                        href={`/ranking?periodo=${periodo}&sentido=${value}`}
                        active={value === sentido}
                    >
                        {label}
                    </FilterLink>
                ))}
            </nav>
            <ol className="mt-6 divide-y">
                {deputies.map((deputy) => (
                    <li key={deputy.name} className="flex justify-between gap-4 py-2">
                        <span>{deputy.name}</span>
                        <span className="tabular-nums">{reais.format(deputy.used_cents / 100)}</span>
                    </li>
                ))}
            </ol>
        </main>
    );
}
