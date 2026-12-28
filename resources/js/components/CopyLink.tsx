import { useRef, useState } from 'react';

interface FieldProps {
    label: string;
    url: string;
    focus?: (field: HTMLInputElement | null) => void;
}

function AddressField({ label, url, focus }: FieldProps) {
    return (
        <label className="flex flex-col gap-1.5 text-sm font-bold">
            {label}
            <input
                ref={focus}
                type="text"
                readOnly
                value={url}
                onFocus={(event) => event.target.select()}
                className="min-h-12 w-full rounded-md border border-field bg-card px-3 text-base font-medium text-tx"
            />
        </label>
    );
}

interface Props {
    url: string;
    label: string;
    fieldLabel: string;
    copiedText?: string;
    /** Whether this is the main button of the page. */
    isMain?: boolean;
    /** Whether the address is shown before anyone copies it. */
    isAddressVisible?: boolean;
}

/** Copies an address. When the browser doesn't allow it, the address can be selected. */
export default function CopyLink(props: Props) {
    const { url, label, fieldLabel, copiedText = 'Link copiado.', isMain = true, isAddressVisible = false } = props;
    const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');
    const wasFocused = useRef(false);
    const copy = async () => {
        try {
            await navigator.clipboard.writeText(url);
            setState('copied');
        } catch {
            wasFocused.current = false;
            setState('failed');
        }
    };
    const focusOnce = (field: HTMLInputElement | null) => {
        if (field && !wasFocused.current) {
            wasFocused.current = true;
            field.focus();
        }
    };

    return (
        <div className="flex flex-col gap-3 wide:max-w-[26.25rem]">
            {isAddressVisible && (
                <AddressField label={fieldLabel} url={url} focus={state === 'failed' ? focusOnce : undefined} />
            )}
            <button
                type="button"
                onClick={copy}
                className={`noscript:hidden ${isMain ? 'min-h-12 rounded-md bg-btn px-4 font-bold text-onbtn' : 'button-link'}`}
            >
                {label}
            </button>
            <p role="status" className="text-sm empty:hidden">
                {state === 'copied' && copiedText}
                {state === 'failed' &&
                    `O navegador não permitiu copiar. Copie o endereço ${isAddressVisible ? 'acima' : 'abaixo'}.`}
            </p>
            {!isAddressVisible && (
                <>
                    {state === 'failed' && <AddressField label={fieldLabel} url={url} focus={focusOnce} />}
                    <noscript>
                        <AddressField label={fieldLabel} url={url} />
                    </noscript>
                </>
            )}
        </div>
    );
}
