// Numbers and dates are formatted by hand, because Intl may give the server and the browser
// different texts, and React would warn about it.

import type { PeriodChoices } from './types';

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

/** Formats tenths of a percentage point, such as `108,3%`. */
export function percent(tenths: number): string {
    const absolute = Math.abs(tenths);

    return `${tenths < 0 ? MINUS : ''}${integer(Math.floor(absolute / 10))},${absolute % 10}%`;
}

/** Formats a date such as `2025-03-04`. */
export function date(day: string): string {
    const [year, month, number] = day.split('-').map(Number);

    return `${number === 1 ? '1º' : number}/${month}/${year}`;
}

export function monthName(month: number): string {
    return MONTHS[month - 1];
}

/** Says which months of a period its totals are made of. */
export function settledText({ isClosed, settledUntil }: PeriodChoices): string {
    if (isClosed) {
        return 'Dados consolidados.';
    }
    if (!settledUntil) {
        return 'Ainda não há mês consolidado neste período.';
    }

    return `Conta só meses consolidados, até ${monthName(settledUntil[1])} de ${settledUntil[0]}.`;
}

/** Formats a month such as `2025-03` as `Março de 2025`. */
export function monthLabel(code: string): string {
    const [year, month] = code.split('-').map(Number);

    return `${capitalize(monthName(month))} de ${year}`;
}

export function capitalize(text: string): string {
    return text.charAt(0).toUpperCase() + text.slice(1);
}
