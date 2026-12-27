import assert from 'node:assert/strict';
import { test } from 'node:test';

import { initialBar, type Bar } from './chart.ts';

const bar = (month: number, changes: Partial<Bar> = {}): Bar => ({
    year: 2026,
    month,
    settledCents: 0,
    partialCents: 0,
    hasPartial: false,
    wasInOffice: true,
    baseQuotaCents: 4_000_000,
    ...changes,
});
const partial = { hasPartial: true, baseQuotaCents: 0 };
const out = { wasInOffice: false, baseQuotaCents: 0 };

void test('the chart opens in the last settled month in office, whatever the amounts', () => {
    const bars = [bar(1, { settledCents: 9_000_000 }), bar(2, { settledCents: -500 }), bar(3, partial)];

    assert.equal(initialBar(bars), 1);
    assert.equal(initialBar([...bars.slice(0, 2), bar(3, { ...out, settledCents: 100 })]), 1);
});

void test('without a settled month in office, it opens in the last one in office', () => {
    assert.equal(initialBar([bar(1, out), bar(2, partial), bar(3, { ...partial, wasInOffice: false })]), 1);
});

void test('with only adjustments, it opens in the last month', () => {
    assert.equal(initialBar([bar(1, { ...out, settledCents: 700 }), bar(2, out)]), 1);
});
