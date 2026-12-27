import { useState } from 'react';

import { capitalize, money, monthName } from '../lib/format';

export interface Bar {
    year: number;
    /** Missing in the bars of a whole year. */
    month: number | null;
    settledCents: number;
    partialCents: number;
    hasPartial: boolean;
    wasInOffice: boolean;
    baseQuotaCents: number;
}

const HEIGHT = 170;

const barName = (bar: Bar) =>
    bar.month === null ? String(bar.year) : `${capitalize(monthName(bar.month))} de ${bar.year}`;
const total = (bar: Bar) => bar.settledCents + bar.partialCents;
const above = (bar: Bar) => Math.max(bar.settledCents, 0) + Math.max(bar.partialCents, 0);
const below = (bar: Bar) => Math.max(-bar.settledCents, 0) + Math.max(-bar.partialCents, 0);

function note(bar: Bar): string {
    if (!bar.wasInOffice) {
        return bar.month === null ? 'Não estava no cargo neste ano' : 'Não estava no cargo neste mês';
    }
    if (bar.month === null) {
        return bar.hasPartial
            ? `Consolidado: ${money(bar.settledCents)}. Parcial: ${money(bar.partialCents)}`
            : `Cota-base do ano: ${money(bar.baseQuotaCents)}`;
    }

    return bar.hasPartial ? 'Parcial: ainda pode receber notas' : `Cota-base do mês: ${money(bar.baseQuotaCents)}`;
}

/** The bar the chart opens with: the highest, or the lowest when none is positive. Without any
 * amount, it's the last one in office. */
function mostRelevant(bars: Bar[]): number {
    const totals = bars.map(total);
    const highest = Math.max(...totals);
    const lowest = Math.min(...totals);
    if (highest <= 0 && lowest === 0) {
        return Math.max(
            bars.findLastIndex((bar) => bar.wasInOffice),
            0,
        );
    }

    return totals.indexOf(highest > 0 ? highest : lowest);
}

/** The settled part next to the zero line, and the partial one, dashed, beyond it. */
function Parts({ bar, scale, isSelected, side }: { bar: Bar; scale: number; isSelected: boolean; side: 1 | -1 }) {
    const settled = Math.max(bar.settledCents * side, 0) * scale;
    const partial = Math.max(bar.partialCents * side, 0) * scale;

    return (
        <span
            className={`flex w-full overflow-hidden ${side === 1 ? 'flex-col-reverse rounded-t-[3px]' : 'flex-col rounded-b-[3px]'}`}
        >
            <span className={isSelected ? 'bg-ac' : 'bg-ac2'} style={{ height: settled }} />
            {partial > 0 && (
                <span
                    className={`border-[1.5px] border-dashed border-ac ${isSelected ? 'bg-track' : 'bg-bg'}`}
                    style={{ height: partial }}
                />
            )}
        </span>
    );
}

function Values({ bars, isYear }: { bars: Bar[]; isYear: boolean }) {
    const cell = 'border-b border-line py-2 text-right whitespace-nowrap';

    return (
        <details className="mt-3">
            <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                Ver os valores
            </summary>
            <table className="w-full text-[0.9375rem]">
                <thead>
                    <tr className="text-sm">
                        <th scope="col" className="border-b border-tx py-2 text-left">
                            {isYear ? 'Mês' : 'Ano'}
                        </th>
                        <th scope="col" className="border-b border-tx py-2 text-right">
                            Consolidado
                        </th>
                        <th scope="col" className="border-b border-tx py-2 text-right">
                            Parcial
                        </th>
                    </tr>
                </thead>
                <tbody>
                    {bars.map((bar) => {
                        const isWhollyPartial = bar.month !== null && bar.hasPartial;

                        return (
                            <tr key={barName(bar)}>
                                <th scope="row" className="border-b border-line py-2 pr-2 text-left font-normal">
                                    {bar.month === null ? bar.year : capitalize(monthName(bar.month))}
                                    {!bar.wasInOffice && <span className="text-sm text-tx3"> (fora do cargo)</span>}
                                </th>
                                <td className={cell}>{isWhollyPartial ? '–' : money(bar.settledCents)}</td>
                                <td className={cell}>{bar.hasPartial ? money(bar.partialCents) : '–'}</td>
                            </tr>
                        );
                    })}
                </tbody>
            </table>
        </details>
    );
}

export default function UsageChart({ bars, isYear }: { bars: Bar[]; isYear: boolean }) {
    const [selected, setSelected] = useState(() => mostRelevant(bars));
    const up = Math.max(...bars.map(above));
    const down = Math.max(...bars.map(below));
    const scale = up + down > 0 ? HEIGHT / (up + down) : 0;
    const zero = up + down > 0 ? up * scale : HEIGHT;
    const current = bars[selected];
    const notes = [
        isYear ? 'Escolha um mês para ver o valor.' : 'Escolha um ano para ver o valor.',
        bars.some((bar) => bar.hasPartial) &&
            (isYear
                ? 'Barras tracejadas são meses parciais e não entram no percentual.'
                : 'A parte tracejada é de meses parciais e não entra no percentual.'),
        bars.some((bar) => !bar.wasInOffice) && 'O fundo listrado marca quando não estava no cargo.',
        isYear &&
            bars.some((bar) => bar.wasInOffice) &&
            'O que sobra em um mês pode ser usado nos seguintes do mesmo ano.',
    ].filter(Boolean);

    return (
        <section className="section-line">
            <h2 className="section-title mb-1">{isYear ? 'Uso mês a mês' : 'Uso ano a ano'}</h2>
            <p aria-live="polite" className="min-h-12 text-[0.9375rem] text-tx2">
                <strong className="text-tx">
                    {barName(current)}: {money(total(current))}
                </strong>
                <br />
                {note(current)}
            </p>
            <div className="relative mt-3.5 flex gap-1" style={{ height: HEIGHT }}>
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-x-0 z-1 border-t-[1.5px] border-tx"
                    style={{ top: zero }}
                />
                {bars.map((bar, index) => (
                    <button
                        key={barName(bar)}
                        type="button"
                        aria-pressed={index === selected}
                        aria-label={`${barName(bar)}: ${money(total(bar))}. ${note(bar)}`}
                        onClick={() => setSelected(index)}
                        className={`relative min-w-0 flex-1 ${bar.wasInOffice ? '' : 'striped'}`}
                    >
                        <span className="absolute inset-x-0" style={{ bottom: HEIGHT - zero }}>
                            <Parts bar={bar} scale={scale} isSelected={index === selected} side={1} />
                        </span>
                        <span className="absolute inset-x-0" style={{ top: zero }}>
                            <Parts bar={bar} scale={scale} isSelected={index === selected} side={-1} />
                        </span>
                    </button>
                ))}
            </div>
            <div aria-hidden="true" className="mt-1.5 flex gap-1">
                {bars.map((bar, index) => (
                    <div
                        key={barName(bar)}
                        className={`min-w-0 flex-1 text-center text-xs text-tx2 ${index === selected ? 'font-extrabold' : 'font-medium'}`}
                    >
                        {bar.month === null ? bar.year : monthName(bar.month).charAt(0).toUpperCase()}
                    </div>
                ))}
            </div>
            <p className="mt-3.5 text-sm text-tx3">{notes.join(' ')}</p>
            <Values bars={bars} isYear={isYear} />
        </section>
    );
}
