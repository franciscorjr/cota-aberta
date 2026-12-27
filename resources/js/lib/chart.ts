export interface Bar {
    year: number;
    /** Missing in the bars of a whole year. */
    month: number | null;
    settledCents: number;
    partialCents: number;
    hasPartial: boolean;
    wasInOffice: boolean;
    /** Of the settled months in office, so it's zero without any. */
    baseQuotaCents: number;
}

/** The bar the chart opens with: the last one with a settled month in office, or the last one in office,
 * or the last one. The amounts never matter, so nobody opens in the month that stands out. */
export function initialBar(bars: Bar[]): number {
    const settled = bars.findLastIndex((bar) => bar.baseQuotaCents > 0);
    const inOffice = bars.findLastIndex((bar) => bar.wasInOffice);

    return [settled, inOffice].find((index) => index >= 0) ?? bars.length - 1;
}
