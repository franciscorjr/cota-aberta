/** A bar from 0% to 100%. The number next to it is the one that shows values beyond both ends. */
export default function UsageBar({ share, large = false }: { share: number; large?: boolean }) {
    const width = Math.min(Math.max(share, 0), 1000) / 10;

    return (
        <div
            aria-hidden="true"
            className={
                large ? 'h-3.5 overflow-hidden rounded-[3px] bg-track' : 'h-2 overflow-hidden rounded-xs bg-soft'
            }
        >
            <div className="h-full bg-ac" style={{ width: `${width}%` }} />
        </div>
    );
}
