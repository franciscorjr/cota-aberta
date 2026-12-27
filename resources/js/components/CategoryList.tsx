import { Link } from '@inertiajs/react';

import { money, percent } from '../lib/format';
import UsageBar from './UsageBar';

export interface CategoryUse {
    label: string;
    usedCents: number;
    /** In tenths of a percentage point. Missing when the total isn't positive. */
    share: number | null;
    /** The expenses of a deputy that add up to it. */
    url?: string;
}

interface Props {
    categories: CategoryUse[];
    format?: (cents: number) => string;
}

export function CategoryRows({ categories, format = money }: Props) {
    return (
        <ul className="flex flex-col gap-4">
            {categories.map(({ label, usedCents, share, url }) => (
                <li key={label}>
                    <div className="amount-row items-baseline">
                        <span className="font-semibold break-words">
                            {url ? (
                                <Link href={url} className="tap">
                                    {label}
                                </Link>
                            ) : (
                                label
                            )}
                        </span>
                        <span className="font-bold whitespace-nowrap">{format(usedCents)}</span>
                    </div>
                    {share !== null && (
                        <div className="mt-1.5 flex items-center gap-2.5">
                            <div className="flex-1">
                                <UsageBar share={share} />
                            </div>
                            <span className="w-14 text-right text-sm text-tx3">{percent(share)}</span>
                        </div>
                    )}
                </li>
            ))}
        </ul>
    );
}

export default function CategoryList({ categories }: { categories: CategoryUse[] }) {
    return (
        <section className="section-line">
            <h2 className="section-title mb-4">Em que a cota foi usada</h2>
            <CategoryRows categories={categories} />
        </section>
    );
}
