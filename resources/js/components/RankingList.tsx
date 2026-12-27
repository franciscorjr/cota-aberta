import { Link } from '@inertiajs/react';

import { money, percent } from '../lib/format';
import { QUOTA_LINE } from '../lib/quota';
import QuotaBar from './QuotaBar';

export type Measure = 'percentual' | 'total' | 'media';

export interface RankedDeputy {
    position: number;
    name: string;
    url: string;
    party: string;
    state: string;
    /** In tenths of a percentage point. A range of months has none. */
    share: number | null;
    usedCents: number;
    averageCents: number;
}

interface Props {
    deputies: RankedDeputy[];
    measure: Measure;
    /** The kind of expense the amounts are made of, if not all of them. */
    expense: string | null;
}

const isOver = (deputy: RankedDeputy) => (deputy.share ?? 0) > 1000;

function Table({ deputies, measure, expense }: Props) {
    const hasShares = deputies.some((deputy) => deputy.share !== null);
    const weight = (column: Measure) => (column === measure ? 'font-extrabold' : 'font-medium');
    const head = 'border-b-[1.5px] border-tx py-2.5 align-bottom text-sm';
    const cell = 'border-b border-line py-3.5 align-top';

    return (
        <table className="mt-4 w-full border-separate border-spacing-0 max-wide:hidden">
            <thead>
                <tr>
                    <th scope="col" className={`${head} w-[8%] text-left`}>
                        Lugar
                    </th>
                    <th scope="col" className={`${head} w-[31%] pr-3 text-left`}>
                        Deputado
                    </th>
                    {hasShares && (
                        <th scope="col" className={`${head} w-[22%] pr-3 text-left`}>
                            <span className="block pb-1">% da cota-base</span>
                            <span aria-hidden="true" className="relative block h-5 font-medium text-tx2">
                                <span className="absolute -translate-x-1/2" style={{ left: `${QUOTA_LINE}%` }}>
                                    100%
                                </span>
                            </span>
                        </th>
                    )}
                    <th scope="col" className={`${head} w-[20%] text-right`}>
                        {expense ? 'Total do tipo' : 'Total usado'}
                    </th>
                    <th scope="col" className={`${head} w-[19%] text-right`}>
                        Média por mês
                    </th>
                </tr>
            </thead>
            <tbody>
                {deputies.map((deputy) => (
                    <tr key={deputy.url}>
                        <td className={`${cell} font-bold`}>{deputy.position}º</td>
                        <th scope="row" className={`${cell} pr-3 text-left font-normal`}>
                            <Link href={deputy.url} className="font-bold">
                                {deputy.name}
                            </Link>
                            <div className="text-sm text-tx3">
                                {deputy.party}, {deputy.state}
                            </div>
                            {isOver(deputy) && (
                                <a href="#acima-de-100" className="text-[0.8125rem]">
                                    Acima de 100%: entenda por quê
                                </a>
                            )}
                        </th>
                        {deputy.share !== null && (
                            <td className={`${cell} pr-3`}>
                                <div className={`mb-1.5 ${weight('percentual')}`}>{percent(deputy.share)}</div>
                                <QuotaBar share={deputy.share} />
                            </td>
                        )}
                        <td className={`${cell} pl-3 text-right text-[0.9375rem] whitespace-nowrap ${weight('total')}`}>
                            {money(deputy.usedCents)}
                        </td>
                        <td className={`${cell} pl-3 text-right text-[0.9375rem] whitespace-nowrap ${weight('media')}`}>
                            {money(deputy.averageCents)}
                        </td>
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

function List({ deputies, measure, expense }: Props) {
    const texts = (deputy: RankedDeputy): Record<Measure, string | null> => ({
        percentual: deputy.share === null ? null : `${percent(deputy.share)} da cota-base`,
        total: `${money(deputy.usedCents)} ${expense ? 'nesse tipo' : 'no total'}`,
        media: `${money(deputy.averageCents)} por mês`,
    });
    const main = (deputy: RankedDeputy) =>
        measure === 'percentual' && deputy.share !== null
            ? percent(deputy.share)
            : money(measure === 'total' ? deputy.usedCents : deputy.averageCents);
    const others = (['percentual', 'total', 'media'] as const).filter((other) => other !== measure);

    return (
        <ul className="mt-2.5 wide:hidden">
            {deputies.map((deputy) => (
                <li
                    key={deputy.url}
                    className="grid grid-cols-1 gap-1.5 min-[18rem]:grid-cols-[2.875rem_minmax(0,1fr)] border-b border-line py-4"
                >
                    <div className="text-[1.0625rem] font-bold">{deputy.position}º</div>
                    <div>
                        <div
                            className={`amount-row items-baseline ${measure === 'percentual' ? '' : '*:first:basis-36'}`}
                        >
                            <Link href={deputy.url} className="text-[1.0625rem] leading-snug font-bold break-words">
                                {deputy.name}
                            </Link>
                            <div
                                className={`leading-tight font-extrabold tracking-tight whitespace-nowrap text-ac ${measure === 'percentual' ? 'text-2xl' : 'text-lg'}`}
                            >
                                {main(deputy)}
                            </div>
                        </div>
                        <div className="mb-2 text-sm text-tx3">
                            {deputy.party}, {deputy.state}
                        </div>
                        {deputy.share !== null && <QuotaBar share={deputy.share} />}
                        <div className="mt-2 text-sm text-tx2">
                            {others.map((other) => (
                                <div key={other}>{texts(deputy)[other]}</div>
                            ))}
                        </div>
                        {isOver(deputy) && (
                            <a href="#acima-de-100" className="mt-2 inline-block py-1 text-sm font-semibold">
                                Acima de 100%: entenda por quê
                            </a>
                        )}
                    </div>
                </li>
            ))}
        </ul>
    );
}

/** The same deputies in a table or in a list, of which CSS shows the one that fits the screen. */
export default function RankingList(props: Props) {
    return (
        <>
            <Table {...props} />
            <List {...props} />
        </>
    );
}
