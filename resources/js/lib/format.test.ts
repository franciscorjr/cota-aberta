import assert from 'node:assert/strict';
import { test } from 'node:test';

import { partOfPeriod, partyName } from './format.ts';

void test('only who was in office for a part of the period has the days', () => {
    // A year, a mandate and a range of months.
    assert.equal(partOfPeriod(120, 365), 'Ficou 120 de 365 dias no cargo');
    assert.equal(partOfPeriod(900, 1308), 'Ficou 900 de 1.308 dias no cargo');
    assert.equal(partOfPeriod(1, 61), 'Ficou 1 de 61 dias no cargo');
    assert.equal(partOfPeriod(365, 365), null);
    assert.equal(partOfPeriod(10, null), null);
});

void test('who has no party is named in full', () => {
    assert.equal(partyName('S.PART.'), 'Sem partido');
    assert.equal(partyName('PEX'), 'PEX');
});
