// Numbers and dates are formatted by hand, because Intl may give the server and the browser
// different texts, and React would warn about it.

import type { PeriodChoices } from './types';

const SETTLED = 'Dados consolidados.';
const NBSP = '\u00a0';
const MINUS = '−';

const MONTHS = [
    'janeiro',
    'fevereiro',
    'março',
    'abril',
    'maio',
    'junho',
    'julho',
    'agosto',
    'setembro',
    'outubro',
    'novembro',
    'dezembro',
];

export function integer(value: number): string {
    return String(Math.abs(value)).replace(/\B(?=(\d{3})+$)/g, '.');
}

/** Formats integer cents, such as `R$ 1.234,56`. */
export function money(cents: number): string {
    const absolute = Math.abs(cents);
    const fraction = String(absolute % 100).padStart(2, '0');

    return `${cents < 0 ? MINUS : ''}R$${NBSP}${integer(Math.floor(absolute / 100))},${fraction}`;
}

/** Formats a sum of millions with a decimal, such as `R$ 920,4 milhões`, and a smaller one in full. The unit may go to
 * the next line, because with large letters the whole amount is wider than a small screen. */
export function largeMoney(cents: number): string {
    const tenths = Math.round(Math.abs(cents) / 10_000_000);
    if (tenths < 10) {
        return money(cents);
    }

    return `${cents < 0 ? MINUS : ''}R$${NBSP}${decimal(tenths)} ${tenths < 20 ? 'milhão' : 'milhões'}`;
}

function decimal(tenths: number): string {
    return `${integer(Math.floor(tenths / 10))},${tenths % 10}`;
}

/** Formats tenths of a percentage point, such as `108,3%`. */
export function percent(tenths: number): string {
    return `${tenths < 0 ? MINUS : ''}${decimal(Math.abs(tenths))}%`;
}

/** Formats a date such as `2025-03-04`. */
export function date(day: string): string {
    const [year, month, number] = day.split('-').map(Number);

    return `${number === 1 ? '1º' : number}/${month}/${year}`;
}

export function monthName(month: number): string {
    return MONTHS[month - 1];
}

/** Says how long someone was in office, only when it wasn't the whole period. */
export function partOfPeriod(days: number, periodDays: number | null): string | null {
    if (periodDays === null || days >= periodDays) {
        return null;
    }

    return `Ficou ${integer(days)} de ${integer(periodDays)} dias no cargo`;
}

/** The Chamber writes `S.PART.` for who has no party. The addresses keep its code. */
export function partyName(party: string): string {
    return party === 'S.PART.' ? 'Sem partido' : party;
}

/** Says which months of a period its totals are made of. */
export function settledText({ isClosed, settledUntil, cut }: PeriodChoices): string {
    if (cut) {
        return cut;
    }
    if (isClosed) {
        return `${SETTLED} O prazo para entregar notas já terminou.`;
    }
    if (!settledUntil) {
        return 'Ainda não há mês consolidado neste período.';
    }

    return `Conta só meses consolidados, até ${monthName(settledUntil[1])} de ${settledUntil[0]}. O prazo para entregar notas desses meses já terminou.`;
}

/** Formats a month such as `2025-03` as `Março de 2025`. */
export function monthLabel(code: string): string {
    const [year, month] = code.split('-').map(Number);

    return `${capitalize(monthName(month))} de ${year}`;
}

export function capitalize(text: string): string {
    return text.charAt(0).toUpperCase() + text.slice(1);
}
