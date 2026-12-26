export interface Choice {
    label: string;
    url: string;
    selected: boolean;
}

/** A year and a month. */
export type Month = [number, number];

export interface PeriodChoices {
    legislatures: Choice[];
    periods: Choice[];
    label: string;
    isYear: boolean;
    isClosed: boolean;
    settledUntil: Month | null;
    /** Whether they are months chosen one by one. */
    isRange: boolean;
    /** Why a range has fewer months than it was asked for. */
    cut: string | null;
}

export interface MonthChoices {
    /** Settled months, such as `2025-03`. */
    options: string[];
    first: string;
    last: string;
    otherFields: [string, string][];
}
