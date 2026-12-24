import { useEffect, useRef, useState } from 'react';

/** The photo comes from the Chamber's site. Without it, the initials take its place. */
export default function DeputyPhoto({ url, name, initials }: { url: string | null; name: string; initials: string }) {
    const [hasFailed, setHasFailed] = useState(url === null);
    const image = useRef<HTMLImageElement>(null);

    // The image may have failed before React took over the page, when nobody was listening.
    useEffect(() => {
        if (image.current?.complete && image.current.naturalWidth === 0) {
            setHasFailed(true);
        }
    }, []);

    return (
        <div className="flex h-26 w-21 flex-none items-center justify-center overflow-hidden rounded-md bg-soft">
            {hasFailed || url === null ? (
                <span aria-hidden="true" className="text-2xl font-extrabold text-tx3">
                    {initials}
                </span>
            ) : (
                <img
                    ref={image}
                    src={url}
                    alt={`Foto de ${name}`}
                    width="84"
                    height="104"
                    referrerPolicy="no-referrer"
                    onError={() => setHasFailed(true)}
                    className="h-full w-full object-cover object-top"
                />
            )}
        </div>
    );
}
