/** A question that the server already understood. The page only sends it back. */
export type Interpretation = Record<string, unknown>;

export interface Suggestion {
    question: string;
    detail?: string;
    interpretation: Interpretation;
}

export interface Reply {
    kind: 'answer' | 'message' | 'notUnderstood' | 'unsent' | 'limited' | 'unavailable';
    /** What was looked up, such as `passagens aéreas, 2025, maior total`. */
    understood?: string;
    headline?: string;
    texts: string[];
    rows: { position?: number; name: string; url: string; detail: string; value: string; valueDetail?: string }[];
    parts: { name: string; value: string; share?: string }[];
    choices: Suggestion[];
    notes: string[];
    links: { label: string; url: string }[];
    suggestions: Suggestion[];
    /** Missing when there is no result to go on from. */
    interpretation?: Interpretation;
}

/** A question of the conversation. It has no reply while the answer doesn't come. */
export interface Item {
    id: number;
    question: string;
    reply: Reply | null;
}

/** Whatever got an answer counts. What wasn't sent or went wrong doesn't. */
export function countQuestions(items: Item[]): number {
    return items.filter(({ reply }) => reply && ['answer', 'message', 'notUnderstood'].includes(reply.kind)).length;
}

/** What the next question may go on from: the last one with a result, whatever came after it. */
export function lastInterpretation(items: Item[]): Interpretation | undefined {
    return items.findLast(({ reply }) => reply?.interpretation)?.reply?.interpretation;
}

/** Whether what was written goes back to the field, because the visitor may send it again. */
export function mayBeSentAgain(reply: Reply): boolean {
    return reply.kind === 'unavailable' || reply.kind === 'limited';
}

/** In tenths of a percent, from a text such as `29,8%`. */
export function shareOf(text: string): number {
    return Number(text.replace('.', '').replace(',', '.').replace('%', '')) * 10;
}

/** Longer than the server takes to give up. */
const LONGEST_WAIT = 30_000;

/**
 * The reply of the server, or nothing if it didn't come in time or was canceled. `AbortSignal.any` would
 * join the two reasons, but Safari only has it since 17.4.
 */
export async function send(
    body: Record<string, unknown>,
    controller: AbortController,
    longestWait = LONGEST_WAIT,
): Promise<Reply | null> {
    const timer = setTimeout(() => controller.abort(), longestWait);
    try {
        const response = await fetch('/perguntar', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(body),
            signal: controller.signal,
        });

        return response.ok ? ((await response.json()) as Reply) : null;
    } catch {
        return null;
    } finally {
        clearTimeout(timer);
    }
}

const EMAIL = /[\p{L}\d]\s?[@＠]\s?[\p{L}\d-]+\.[\p{L}\d]/u;
const WRITTEN_CPF = /(?<!\d[.\-/ ]?)\d{3}\.\d{3}\.\d{3}[-. ]?\d{2}(?![.\-/ ]?\d)/;
const DIGITS = /(?<!\d)\d{11}(?!\d)/g;
const PHONE = /\(\d{2}\)\s?9?\s?\d{4}[-\s]?\d{4}(?!\d)|(?<!\d)9\d{4}-\d{4}(?!\d)/;

/**
 * Finds the common forms of a CPF, a phone number or an e-mail address, so that they don't even leave the
 * browser. The server has the last word, and knows many more.
 */
export function hasPersonalData(text: string): boolean {
    return (
        EMAIL.test(text) ||
        WRITTEN_CPF.test(text) ||
        PHONE.test(text) ||
        (text.match(DIGITS) ?? []).some((digits) => isCpf(digits))
    );
}

function isCpf(text: string): boolean {
    const digits = Array.from(text, Number);
    const check = (length: number) => {
        const sum = digits.slice(0, length).reduce((total, digit, index) => total + digit * (length + 1 - index), 0);

        return ((sum * 10) % 11) % 10;
    };

    return new Set(digits).size > 1 && check(9) === digits[9] && check(10) === digits[10];
}
