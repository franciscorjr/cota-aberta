import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';

import {
    countQuestions,
    hasPersonalData,
    lastInterpretation,
    mayBeSentAgain,
    send,
    shareOf,
    type Interpretation,
    type Item,
    type Reply,
} from './ask.ts';

function reply(kind: Reply['kind'], interpretation?: Interpretation): Reply {
    return { kind, texts: [], rows: [], parts: [], choices: [], notes: [], links: [], suggestions: [], interpretation };
}

function items(...replies: (Reply | null)[]): Item[] {
    return replies.map((reply, id) => ({ id, question: 'q', reply }));
}

void test('only what got an answer counts', () => {
    const conversation = items(
        reply('answer'),
        reply('message'),
        reply('notUnderstood'),
        reply('unsent'),
        reply('limited'),
        reply('unavailable'),
        null,
    );

    assert.equal(countQuestions(conversation), 3);
});

void test('a refusal does not erase what the next question goes on from', () => {
    const conversation = items(
        reply('answer', { periodo: '2024' }),
        reply('answer', { periodo: '2025' }),
        reply('message'),
        reply('notUnderstood'),
    );

    assert.deepEqual(lastInterpretation(conversation), { periodo: '2025' });
    assert.equal(lastInterpretation(items(reply('message'))), undefined);
});

void test('a question that failed goes back to the field', () => {
    assert.ok(mayBeSentAgain(reply('unavailable')) && mayBeSentAgain(reply('limited')));
    assert.ok(!mayBeSentAgain(reply('unsent')) && !mayBeSentAgain(reply('answer')));
});

void test('a share is read from its text', () => {
    assert.equal(shareOf('29,8%'), 298);
    assert.equal(shareOf('-1,5%'), -15);
    assert.equal(shareOf('1.250,0%'), 12500);
});

void test('personal data does not leave the browser', () => {
    for (const text of [
        'o CPF 111.444.777-35 é de quem?',
        '11144477735',
        '111.444.777 35',
        'ligue para (92) 99123-4567',
        '(11) 3123-4567',
        '99123-4567',
        'fulana@example.com',
        'escreva a fulana @ example.com',
    ]) {
        assert.ok(hasPersonalData(text), text);
    }
});

void test('companies, years and amounts are not personal data', () => {
    for (const text of [
        '11.222.333/0001-81',
        '11222333000181',
        'quem gastou mais de R$ 1.234.567,89?',
        'de 2023 a 2027',
        '01/02/2025',
        '2025-03 a 2025-07',
        '12345678901',
        'quem passou de 100%?',
    ]) {
        assert.ok(!hasPersonalData(text), text);
    }
});

/** As Safari was until 17.4. */
function withoutNewSignals(context: TestContext) {
    for (const name of ['any', 'timeout'] as const) {
        const original = Object.getOwnPropertyDescriptor(AbortSignal, name);
        assert.ok(original);
        Reflect.deleteProperty(AbortSignal, name);
        context.after(() => Object.defineProperty(AbortSignal, name, original));
    }
    assert.ok(!('any' in AbortSignal));
}

/** A server that never answers, but notices that the browser gave up. */
function silence(_: unknown, init?: RequestInit): Promise<Response> {
    return new Promise((_, reject) => {
        init?.signal?.addEventListener('abort', () => reject(new Error('aborted')));
    });
}

void test('a question is sent by a browser without the new signals', async (context) => {
    withoutNewSignals(context);
    context.mock.method(globalThis, 'fetch', () => Promise.resolve(Response.json({ kind: 'answer' })));
    const controller = new AbortController();

    assert.deepEqual(await send({ pergunta: 'quanto?' }, controller, 10), { kind: 'answer' });
    // The limit doesn't outlive the answer.
    await new Promise((resolve) => setTimeout(resolve, 30));
    assert.ok(!controller.signal.aborted);
});

void test('a question that takes too long or is canceled has no reply', async (context) => {
    withoutNewSignals(context);
    context.mock.method(globalThis, 'fetch', silence);

    assert.equal(await send({}, new AbortController(), 10), null);
    const controller = new AbortController();
    const sent = send({}, controller);
    controller.abort();
    assert.equal(await sent, null);
});

void test('an error of the server is no reply', async (context) => {
    context.mock.method(globalThis, 'fetch', () => Promise.resolve(new Response('', { status: 503 })));

    assert.equal(await send({}, new AbortController()), null);
});
