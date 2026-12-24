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
}
