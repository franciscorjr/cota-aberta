/** A part of a total, from 0% to 100%. The number next to it shows values beyond both ends. */
export default function UsageBar({ share }: { share: number }) {
    const width = Math.min(Math.max(share, 0), 1000) / 10;

    return (
        <div aria-hidden="true" className="h-2 overflow-hidden rounded-xs bg-soft">
            <div className="h-full bg-ac" style={{ width: `${width}%` }} />
        </div>
    );
}
