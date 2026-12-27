import { QUOTA_LINE, quotaFill } from '../lib/quota';

interface Props {
    /** In tenths of a percentage point. */
    share: number;
    /** The one of a panel, which has the background of the panel around its line. */
    large?: boolean;
}

/** The share of the base quota, from 0% to 150%, with a line at 100%. */
export default function QuotaBar({ share, large = false }: Props) {
    return (
        <div aria-hidden="true" className={`relative ${large ? 'h-3.5' : 'h-2'}`}>
            <div className={`h-full overflow-hidden ${large ? 'rounded-[3px] bg-track' : 'rounded-xs bg-soft'}`}>
                <div className="h-full bg-ac" style={{ width: `${quotaFill(share)}%` }} />
            </div>
            <div
                className={`absolute -inset-y-[3px] w-0.5 -translate-x-1/2 bg-tx ring-1 ${large ? 'ring-tint' : 'ring-bg'}`}
                style={{ left: `${QUOTA_LINE}%` }}
            />
        </div>
    );
}

/** What the start and the line of the bar mean, right below them. */
export function QuotaScale() {
    return (
        <div aria-hidden="true" className="relative mt-1.5 text-sm text-tx2">
            0%
            <span className="absolute -translate-x-1/2" style={{ left: `${QUOTA_LINE}%` }}>
                100%
            </span>
        </div>
    );
}
