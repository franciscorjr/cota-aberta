import { shareOf, type Reply, type Suggestion } from '../lib/ask';
import ExternalLink from './ExternalLink';
import UsageBar from './UsageBar';

interface Props {
    reply: Reply;
    /** Missing when the conversation can't go on, as without JavaScript. */
    onAsk?: (suggestion: Suggestion) => void;
}

/** Every link opens a new tab, because the conversation ends with the page. */
export default function Answer({ reply, onAsk }: Props) {
    return (
        <div>
            {reply.understood && (
                <p className="mt-2.5 text-sm text-tx2">
                    Entendi assim: <strong className="text-tx">{reply.understood}</strong>
                </p>
            )}
            {reply.headline && (
                <p className="mt-2.5 text-[1.1875rem] leading-snug font-bold tracking-[-0.01em] break-words">
                    {reply.headline}
                </p>
            )}
            {reply.texts.map((text) => (
                <p key={text} className="mt-2.5 break-words">
                    {text}
                </p>
            ))}
            {reply.rows.length > 0 && <Rows rows={reply.rows} />}
            {reply.parts.length > 0 && <Parts parts={reply.parts} />}
            {reply.choices.length > 0 && <Choices choices={reply.choices} onAsk={onAsk} />}
            {reply.notes.length > 0 && (
                <p className="mt-3.5 text-sm leading-normal text-tx2">{reply.notes.join(' ')}</p>
            )}
            {reply.links.length > 0 && (
                <ul className="mt-4 flex flex-col gap-2.5">
                    {reply.links.map(({ label, url }) => (
                        <li key={url}>
                            <ExternalLink href={url} className="button-link">
                                {label}
                            </ExternalLink>
                        </li>
                    ))}
                </ul>
            )}
            {reply.suggestions.length > 0 && <Suggestions reply={reply} onAsk={onAsk} />}
        </div>
    );
}

function Rows({ rows }: { rows: Reply['rows'] }) {
    return (
        <ol className="mt-3 border-t-[1.5px] border-tx">
            {rows.map(({ position, name, url, detail, value, valueDetail }) => (
                <li key={url} className="flex items-start gap-2 border-b border-line py-2.5">
                    {position !== undefined && <span className="w-10 flex-none font-bold">{position}º</span>}
                    <span className="amount-row min-w-0 flex-1 items-start">
                        <span>
                            <ExternalLink href={url} className="tap font-bold break-words">
                                {name}
                            </ExternalLink>
                            <span className="block text-sm text-tx3">{detail}</span>
                        </span>
                        <span className="text-right">
                            <span className="block font-bold whitespace-nowrap">{value}</span>
                            {valueDetail && <span className="block text-sm text-tx3">{valueDetail}</span>}
                        </span>
                    </span>
                </li>
            ))}
        </ol>
    );
}

function Parts({ parts }: { parts: Reply['parts'] }) {
    return (
        <ul className="mt-4 flex flex-col gap-3">
            {parts.map(({ name, value, share }) => (
                <li key={name}>
                    <div className="amount-row items-baseline">
                        <span className="font-semibold break-words">{name}</span>
                        <span className="font-bold whitespace-nowrap">{value}</span>
                    </div>
                    {share && (
                        <div className="mt-1 flex items-center gap-2.5">
                            <div className="flex-1">
                                <UsageBar share={shareOf(share)} />
                            </div>
                            <span className="min-w-12 text-right text-sm text-tx3">{share}</span>
                        </div>
                    )}
                </li>
            ))}
        </ul>
    );
}

function Choices({ choices, onAsk }: { choices: Suggestion[]; onAsk: Props['onAsk'] }) {
    return (
        <ul className="mt-3.5 flex flex-col gap-2.5">
            {choices.map((choice) => {
                const text = (
                    <>
                        <span className="block font-bold break-words">{choice.question}</span>
                        <span className="block text-sm text-tx3">{choice.detail}</span>
                    </>
                );

                return (
                    <li key={`${choice.question} ${choice.detail}`}>
                        {onAsk ? (
                            <button
                                type="button"
                                onClick={() => onAsk(choice)}
                                className="min-h-14 w-full rounded-md border-[1.5px] border-tx px-4 py-2 text-left"
                            >
                                {text}
                            </button>
                        ) : (
                            text
                        )}
                    </li>
                );
            })}
        </ul>
    );
}

function Suggestions({ reply, onAsk }: { reply: Reply; onAsk: Props['onAsk'] }) {
    if (!onAsk) {
        // They are part of the sentence before them...
        return (
            reply.kind === 'notUnderstood' && (
                <ul className="mt-2.5 list-disc pl-5">
                    {reply.suggestions.map(({ question }) => (
                        <li key={question}>{question}</li>
                    ))}
                </ul>
            )
        );
    }

    return (
        <ul className="mt-1.5 flex flex-wrap gap-x-5">
            {reply.suggestions.map((suggestion) => (
                <li key={suggestion.question}>
                    <button type="button" onClick={() => onAsk(suggestion)} className="button-text">
                        {suggestion.question}
                    </button>
                </li>
            ))}
        </ul>
    );
}
