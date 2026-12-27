import assert from 'node:assert/strict';
import { test } from 'node:test';

import { QUOTA_LINE, quotaFill } from './quota.ts';

void test('the bar of the base quota goes from 0% to 150%', () => {
    for (const [share, expected] of [
        [-50, 0],
        [0, 0],
        [1000, QUOTA_LINE],
        [1369, 91.27],
        [1500, 100],
        [1600, 100],
    ]) {
        assert.ok(Math.abs(quotaFill(share) - expected) < 0.01, `${share}: ${quotaFill(share)}`);
    }
});

void test('the line of 100% is at two thirds of the bar', () => {
    assert.ok(Math.abs(QUOTA_LINE - 200 / 3) < 0.01);
});
