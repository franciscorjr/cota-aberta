import { useEffect, useState } from 'react';

export interface SharedCard {
    imageUrl: string;
    alternativeText: string;
    width: number;
    height: number;
    fileName: string;
    message: string;
    whatsappUrl: string;
}

async function download({ imageUrl, fileName }: SharedCard): Promise<File | null> {
    try {
        const response = await fetch(imageUrl);

        return response.ok ? new File([await response.blob()], fileName, { type: 'image/png' }) : null;
    } catch {
        return null;
    }
}

/** Opens the device's own menu, in the browsers that have one. */
export default function ShareCard({ card, link }: { card: SharedCard; link: string }) {
    // Undefined until the image arrives, and null when it doesn't.
    const [file, setFile] = useState<File | null>();
    const [isSupported, setIsSupported] = useState(false);
    const [hasFailed, setHasFailed] = useState(false);

    // Safari only opens the menu right after the tap, so the image must already be here...
    useEffect(() => {
        if (typeof navigator.share !== 'function') {
            return;
        }

        let isCurrent = true;
        setIsSupported(true);
        void download(card).then((image) => isCurrent && setFile(image));

        return () => {
            isCurrent = false;
        };
    }, [card]);

    if (!isSupported) {
        return null;
    }

    const share = async () => {
        // Many apps ignore the link when there is an image, but keep the text...
        const withImage = file && { files: [file], text: `${card.message}\n${link}` };
        const canSendImage = withImage && navigator.canShare?.(withImage);

        try {
            setHasFailed(false);
            await navigator.share(canSendImage ? withImage : { text: card.message, url: link });
        } catch (error) {
            // Closing the menu without sending isn't an error.
            setHasFailed(!(error instanceof DOMException && error.name === 'AbortError'));
        }
    };

    return (
        <>
            <button
                type="button"
                onClick={share}
                disabled={file === undefined}
                className="min-h-12 rounded-md bg-btn px-4 font-bold text-onbtn disabled:opacity-60"
            >
                Enviar cartão
            </button>
            <p role="status" className="text-sm empty:hidden">
                {hasFailed && 'O navegador não abriu o menu de envio. Use um dos botões abaixo.'}
            </p>
        </>
    );
}
