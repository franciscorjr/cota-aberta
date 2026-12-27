import { Link, router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';

import Answer from '../components/Answer';
import Layout from '../components/Layout';
import QuestionField from '../components/QuestionField';
import {
    countQuestions,
    hasPersonalData,
    lastInterpretation,
    mayBeSentAgain,
    type Interpretation,
    type Item,
    type Reply,
    type Suggestion,
} from '../lib/ask';

interface Props {
    examples: Suggestion[];
    maxCharacters: number;
    maxQuestions: number;
    /** The answer to a form that a browser sent without JavaScript. */
    reply: Reply | null;
    unsent: Reply;
    unavailable: Reply;
}

/** Longer than the server takes to give up. */
const LONGEST_WAIT = 30_000;

/** The conversation is only here: nothing is stored, and it ends with the page. */
export default function Ask({ examples, maxCharacters, maxQuestions, reply, unsent, unavailable }: Props) {
    const [items, setItems] = useState<Item[]>([]);
    const [text, setText] = useState('');
    // Inertia keeps the data of the page in the history of the browser, so it lets go of the answer...
    const [first, setFirst] = useState(reply);
    useEffect(() => {
        if (reply) {
            router.replace({
                props: (props) => ({ ...props, reply: null }),
                preserveScroll: true,
                preserveState: true,
            });
        }
    }, [reply]);

    const field = useRef<HTMLTextAreaElement>(null);
    const restart = useRef<HTMLButtonElement>(null);
    const newest = useRef<HTMLElement>(null);
    const lastId = useRef(0);
    const request = useRef<AbortController | null>(null);
    useEffect(() => () => request.current?.abort(), []);

    const last = items.at(-1);
    const isWaiting = last?.reply === null;
    const isFull = countQuestions(items) >= maxQuestions;

    // The question goes to the top of the screen, and what comes under it is the answer.
    useEffect(() => {
        if (last) {
            newest.current?.scrollIntoView();
            (field.current ?? restart.current)?.focus({ preventScroll: true });
        }
    }, [last]);

    const ask = useCallback(
        async (question: string, interpretation?: Interpretation) => {
            const id = ++lastId.current;
            const answer = (reply: Reply | null) => {
                setItems((items) => [...items.filter((item) => item.id !== id), { id, question, reply }]);
            };
            if (!interpretation && hasPersonalData(question)) {
                answer(unsent);
                return;
            }

            const controller = new AbortController();
            request.current = controller;
            answer(null);
            const reply = await send(
                {
                    pergunta: interpretation ? undefined : question,
                    interpretacao: interpretation,
                    anterior: lastInterpretation(items),
                },
                controller.signal,
            );
            // Who cleared the conversation doesn't want the answer anymore...
            if (controller.signal.aborted) {
                return;
            }
            answer(reply ?? unavailable);
            if (!interpretation && mayBeSentAgain(reply ?? unavailable)) {
                setText((text) => text || question);
            }
        },
        [items, unsent, unavailable],
    );

    const write = () => {
        const question = text.trim();
        if (question && !isWaiting) {
            setText('');
            void ask(question);
        }
    };
    const choose = ({ question, interpretation }: Suggestion) => {
        if (!isWaiting) {
            void ask(question, interpretation);
        }
    };
    const clear = () => {
        request.current?.abort();
        // A full conversation has no field to focus until the page changes...
        flushSync(() => {
            setItems([]);
            setFirst(null);
            setText('');
        });
        field.current?.focus();
    };

    return (
        <Layout>
            <div className="wrap py-7 wide:grid wide:grid-cols-[18.75rem_minmax(0,45rem)] wide:items-start wide:gap-18 wide:py-12">
                <section>
                    <h1 className="text-[1.875rem] leading-[1.1] font-extrabold tracking-[-0.03em] wide:text-4xl">
                        Pergunte sobre a cota
                    </h1>
                    <p className="mt-2.5 text-tx2">Escreva do seu jeito, como em uma conversa.</p>
                    <div className="mt-6 border-t border-line pt-5 text-[0.9375rem] text-tx2 max-wide:hidden">
                        <h2 className="font-bold text-tx">Quem responde</h2>
                        <p className="mt-1.5">
                            Uma IA só interpreta a sua pergunta. Os números vêm dos dados oficiais da Câmara.
                        </p>
                        <HowItWorks />
                    </div>
                </section>
                <div className="min-w-0">
                    {items.length === 0 && !first && <Examples examples={examples} onAsk={choose} />}
                    {first && (
                        <article className="pb-7 max-wide:pt-6">
                            <h2 className="section-title">Resposta</h2>
                            <Answer reply={first} />
                        </article>
                    )}
                    <div role="log" aria-label="Conversa">
                        {items.map((item) => (
                            <article
                                key={item.id}
                                ref={item === last ? newest : undefined}
                                className="scroll-mt-2 pb-7 max-wide:pt-6 wide:not-first:pt-1"
                            >
                                <div className="flex justify-end">
                                    <h2 className="max-w-[85%] rounded-[14px] rounded-br-[3px] border border-tline bg-tint px-4 py-3 leading-[1.4] font-semibold break-words whitespace-pre-line">
                                        {item.reply?.kind === 'unsent' ? 'Pergunta não enviada' : item.question}
                                    </h2>
                                </div>
                                {item.reply ? (
                                    <Answer reply={item.reply} onAsk={isFull ? undefined : choose} />
                                ) : (
                                    <p className="mt-4.5 text-tx2">Procurando nos dados da Câmara…</p>
                                )}
                            </article>
                        ))}
                    </div>
                    {isFull ? (
                        <div className="rounded-md border border-tline bg-tint p-4.5">
                            <p>
                                <strong>Esta conversa chegou a {maxQuestions} perguntas.</strong> Comece outra para
                                continuar.
                            </p>
                            <button
                                ref={restart}
                                type="button"
                                onClick={clear}
                                className="mt-3.5 min-h-12 w-full rounded-md bg-btn px-4 font-bold text-onbtn"
                            >
                                Começar outra conversa
                            </button>
                        </div>
                    ) : (
                        <>
                            <QuestionField
                                label={items.length > 0 ? 'Continue a conversa' : 'Sua pergunta'}
                                text={text}
                                maxCharacters={maxCharacters}
                                isWaiting={isWaiting}
                                field={field}
                                onChange={setText}
                                onSend={write}
                            />
                            <p id="aviso" className="text-sm text-tx2">
                                <span className="wide:hidden">
                                    Uma IA só interpreta a pergunta. Os números vêm dos dados oficiais da Câmara.{' '}
                                </span>
                                <strong className="wide:font-normal">Não escreva dados pessoais.</strong>
                                <span className="max-wide:hidden"> A conversa some ao fechar a página.</span>
                            </p>
                            {items.length > 0 && (
                                <button type="button" onClick={clear} className="button-text">
                                    Limpar a conversa
                                </button>
                            )}
                        </>
                    )}
                </div>
            </div>
        </Layout>
    );
}

function HowItWorks() {
    return (
        <Link href="/metodologia#perguntas" className="inline-flex min-h-11 items-center font-semibold">
            Como funcionam as perguntas
        </Link>
    );
}

/** Without JavaScript, each button sends its number in a common form. */
function Examples({ examples, onAsk }: { examples: Suggestion[]; onAsk: (example: Suggestion) => void }) {
    return (
        <form method="post" action="/perguntar" className="pb-7 max-wide:pt-6">
            <h2 className="mb-2.5 font-bold">Toque em um exemplo</h2>
            <ul className="flex flex-col gap-2.5">
                {examples.map((example, index) => (
                    <li key={example.question}>
                        <button
                            type="submit"
                            name="exemplo"
                            value={index}
                            onClick={(event) => {
                                event.preventDefault();
                                onAsk(example);
                            }}
                            className="min-h-14 w-full rounded-md border border-tline bg-tint px-4 py-2.5 text-left font-semibold"
                        >
                            {example.question}
                        </button>
                    </li>
                ))}
            </ul>
        </form>
    );
}

/** The reply of the server, or nothing if it didn't come. */
async function send(body: Record<string, unknown>, signal: AbortSignal): Promise<Reply | null> {
    try {
        const response = await fetch('/perguntar', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
            body: JSON.stringify(body),
            signal: AbortSignal.any([signal, AbortSignal.timeout(LONGEST_WAIT)]),
        });

        return response.ok ? ((await response.json()) as Reply) : null;
    } catch {
        return null;
    }
}
