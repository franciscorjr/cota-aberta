import type { KeyboardEvent, Ref } from 'react';

interface Props {
    label: string;
    text: string;
    maxCharacters: number;
    isWaiting: boolean;
    field: Ref<HTMLTextAreaElement>;
    onChange: (text: string) => void;
    onSend: () => void;
}

/** Stays at the foot of the screen, unless the screen is too short to have it there. */
export default function QuestionField({ label, text, maxCharacters, isWaiting, field, onChange, onSend }: Props) {
    const sendWithEnter = (event: KeyboardEvent) => {
        // While a word is being composed, Enter only accepts it. Safari tells it by the code...
        const isComposing = event.nativeEvent.isComposing || event.keyCode === 229;
        if (event.key === 'Enter' && !event.shiftKey && !isComposing) {
            event.preventDefault();
            onSend();
        }
    };

    return (
        <form
            method="post"
            action="/perguntar"
            onSubmit={(event) => {
                event.preventDefault();
                onSend();
            }}
            className="border-t border-line bg-bg pt-3.5 pb-3 max-wide:-mx-5 max-wide:px-5 tall:sticky tall:bottom-0"
        >
            <div className="mb-1.5 flex flex-wrap items-baseline justify-between gap-x-3">
                <label htmlFor="pergunta" className="font-bold">
                    {label}
                </label>
                <span id="tamanho" className="text-sm text-tx3">
                    {text.length} de {maxCharacters}
                </span>
            </div>
            <div className="flex flex-wrap items-end gap-2.5 rounded-md border-2 border-tx bg-card p-2.5 has-[textarea:focus-visible]:outline-3 has-[textarea:focus-visible]:outline-offset-2 has-[textarea:focus-visible]:outline-ac">
                <textarea
                    ref={field}
                    id="pergunta"
                    name="pergunta"
                    rows={2}
                    required
                    maxLength={maxCharacters}
                    value={text}
                    onChange={(event) => onChange(event.target.value)}
                    onKeyDown={sendWithEnter}
                    autoComplete="off"
                    enterKeyHint="send"
                    aria-describedby="tamanho aviso"
                    className="min-w-0 flex-[1_1_7rem] resize-none bg-transparent px-1 py-0.5 text-[1.0625rem] leading-[1.4] text-tx outline-none"
                />
                <button
                    type="submit"
                    disabled={isWaiting}
                    className="ml-auto min-h-12 rounded-md bg-btn px-4.5 font-bold text-onbtn disabled:cursor-default disabled:opacity-60"
                >
                    Perguntar
                </button>
            </div>
        </form>
    );
}
