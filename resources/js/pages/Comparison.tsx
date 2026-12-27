import { Link } from '@inertiajs/react';
import { useRef, useState } from 'react';

import CopyLink from '../components/CopyLink';
import Layout from '../components/Layout';
import PeriodPicker from '../components/PeriodPicker';
import QuotaBar from '../components/QuotaBar';
import SearchField from '../components/SearchField';
import SearchResults, { type Results } from '../components/SearchResults';
import UsageBar from '../components/UsageBar';
import { money, partOfPeriod, partyName, percent, settledText } from '../lib/format';
import { NOT_A_JUDGEMENT, OVER_QUOTA } from '../lib/texts';
import type { PeriodChoices } from '../lib/types';

interface Usage {
    /** In tenths of a percentage point, as are the ones of the categories. */
    share: number;
    usedCents: number;
    averageCents: number;
    baseQuotaCents: number;
    exerciseDays: number;
    /** In the order of the page's categories. */
    categories: { usedCents: number; share: number | null; url: string }[];
}

interface Deputy {
    name: string;
    party: string;
    state: string;
    url: string;
    removeUrl: string;
    status: 'settled' | 'unsettled' | 'absent';
    usage: Usage | null;
}

type ComparedDeputy = Deputy & { usage: Usage };

interface Props {
    deputies: Deputy[];
    minimum: number;
    maximum: number;
    period: PeriodChoices;
    /** How many days the settled months have. */
    periodDays: number | null;
    categories: string[];
    search: string;
    otherFields: [string, string][];
    results: Results | null;
    shareUrl: string;
}

const STATUS_TEXT = {
    settled: '',
    unsettled: 'Ainda não há mês consolidado neste período.',
    absent: 'Não ocupou o cargo neste período.',
};

const COLUMNS = 'grid grid-cols-1 gap-5 wide:grid-cols-[repeat(auto-fit,minmax(17.5rem,1fr))] wide:gap-10';
const CELLS = 'wide:grid wide:grid-cols-3 wide:gap-x-12';

function missingText(deputies: Deputy[]): string {
    return deputies.length === 0
        ? 'Escolha dois ou três deputados para ver a comparação.'
        : `Falta escolher mais um deputado para comparar com ${deputies[0].name}.`;
}

/** The deputies already chosen, and the search for the others. */
function Chooser(props: Props) {
    const { deputies, minimum, maximum } = props;
    const [text, setText] = useState(props.search);
    const answered = useRef<string | null>(null);
    const heading = useRef<HTMLHeadingElement>(null);
    // The link that was chosen is gone, so the reader goes on from the list that changed...
    const goToChosen = () => {
        answered.current = '';
        setText('');
        heading.current?.focus();
    };

    return (
        <div className="flex flex-col gap-4">
            <div>
                <h2 ref={heading} tabIndex={-1} className="mb-2 font-bold">
                    Escolhidos: {deputies.length} de {maximum}
                </h2>
                {deputies.length > 0 && (
                    <ul className="grid grid-cols-1 gap-2.5 wide:grid-cols-3 wide:gap-4">
                        {deputies.map((deputy) => (
                            <li
                                key={deputy.url}
                                className="amount-row items-center rounded-md border border-field bg-card py-1.5 pr-2 pl-3.5"
                            >
                                <div className="min-w-0">
                                    <div className="font-bold break-words">{deputy.name}</div>
                                    <div className="text-sm text-tx3">
                                        {partyName(deputy.party)}, {deputy.state}
                                    </div>
                                </div>
                                <Link
                                    href={deputy.removeUrl}
                                    preserveScroll
                                    preserveState
                                    onSuccess={goToChosen}
                                    className="flex min-h-11 flex-none items-center px-1.5 text-sm font-bold"
                                >
                                    Remover<span className="sr-only"> {deputy.name}</span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
            </div>
            {deputies.length < maximum && (
                <div className="max-w-[40rem]">
                    <SearchField
                        action="/comparar"
                        field="busca"
                        label={
                            deputies.length < minimum
                                ? 'Busque por nome, estado ou partido'
                                : 'Busque o terceiro por nome, estado ou partido'
                        }
                        value={props.search}
                        otherFields={props.otherFields}
                        text={text}
                        onChange={setText}
                        answered={answered}
                    />
                    <SearchResults results={props.results} action="Adicionar" onChoose={goToChosen} />
                </div>
            )}
            <div className="wide:max-w-[28.75rem]">
                <PeriodPicker period={props.period} />
            </div>
        </div>
    );
}

function Shares({ deputies, period, periodDays }: Props) {
    const partOf = (usage: Usage | null) => usage && partOfPeriod(usage.exerciseDays, periodDays);

    return (
        <section className="bg-tint px-5 py-6 max-wide:-mx-5 wide:rounded-lg wide:p-7">
            <h2 className="section-title">
                Percentual da cota-base{period.isYear ? ' em ' : ', '}
                {period.label}
            </h2>
            <div className={`mt-4.5 ${COLUMNS}`}>
                {deputies.map(({ name, party, state, url, status, usage }) => (
                    <div key={url} className="min-w-0">
                        <div className="amount-row items-end">
                            <div className="min-w-0">
                                <Link href={url} className="tap text-[1.0625rem] leading-snug font-bold break-words">
                                    {name}
                                </Link>
                                <div className="text-sm text-tx2">
                                    {partyName(party)}, {state}
                                </div>
                            </div>
                            {usage && (
                                <div className="text-4xl leading-none font-extrabold tracking-[-0.035em] text-ac">
                                    {percent(usage.share)}
                                </div>
                            )}
                        </div>
                        {usage ? (
                            <div className="mt-2">
                                <QuotaBar share={usage.share} large />
                            </div>
                        ) : (
                            <p className="mt-2">{STATUS_TEXT[status]}</p>
                        )}
                        {partOf(usage) && <p className="mt-2 text-sm font-bold">{partOf(usage)}</p>}
                    </div>
                ))}
            </div>
            <p className="mt-5 rounded-md bg-card p-3.5 font-bold">{NOT_A_JUDGEMENT}</p>
            {deputies.some(({ usage }) => usage) && (
                <p className="mt-3 text-sm text-tx2">
                    A linha em cada barra marca 100% da cota-base, o valor que a Câmara define para cada estado.{' '}
                    {settledText(period)}
                </p>
            )}
            {deputies.some(({ usage }) => usage && usage.share > 1000) && <p className="mt-3 text-sm">{OVER_QUOTA}</p>}
        </section>
    );
}

function Amounts({ deputies }: { deputies: ComparedDeputy[] }) {
    const measures: [string, (usage: Usage) => number][] = [
        ['Total usado', (usage) => usage.usedCents],
        ['Média por mês no cargo', (usage) => usage.averageCents],
        ['Cota-base do período', (usage) => usage.baseQuotaCents],
    ];
    const states = new Set(deputies.map(({ state }) => state));

    return (
        <section>
            <h2 className="section-title">Valores em reais</h2>
            <div className={CELLS}>
                {measures.map(([title, amount]) => (
                    <div key={title} className="border-b border-line py-4">
                        <h3 className="mb-2 font-bold">{title}</h3>
                        <ul>
                            {deputies.map(({ name, url, usage }) => (
                                <li key={url} className="amount-row py-1">
                                    <span className="min-w-0 break-words text-tx2">{name}</span>
                                    <strong className="whitespace-nowrap">{money(amount(usage))}</strong>
                                </li>
                            ))}
                        </ul>
                    </div>
                ))}
            </div>
            {states.size > 1 && (
                <p className="mt-4.5 rounded-md bg-soft p-3.5 text-[0.9375rem]">
                    <strong>Os estados são diferentes.</strong> A cota-base muda com o preço das passagens até Brasília.
                    Para comparar, prefira o percentual.
                </p>
            )}
        </section>
    );
}

function Categories({ deputies, labels }: { deputies: ComparedDeputy[]; labels: string[] }) {
    return (
        <section className="section-line">
            <h2 className="section-title">Em que cada um usou a cota</h2>
            <p className="mt-1.5 text-sm text-tx2">Parte do gasto de cada deputado.</p>
            <div className={CELLS}>
                {labels.map((label, index) => (
                    <div key={label} className="border-b border-line pt-4.5 pb-3.5">
                        <h3 className="mb-2 font-bold">{label}</h3>
                        <ul>
                            {deputies.map(({ name, url, usage }) => {
                                const part = usage.categories[index];

                                return (
                                    <li key={url} className="py-1.5 text-sm">
                                        <div className="amount-row">
                                            <span className="min-w-0 break-words">
                                                {part.usedCents === 0 ? (
                                                    <span className="text-tx2">{name}</span>
                                                ) : (
                                                    <Link href={part.url} className="tap">
                                                        {name}
                                                        <span className="sr-only">, despesas com {label}</span>
                                                    </Link>
                                                )}
                                            </span>
                                            <strong className="whitespace-nowrap">{money(part.usedCents)}</strong>
                                        </div>
                                        {part.share === null ? (
                                            <div className="text-tx2">Sem gasto no período</div>
                                        ) : (
                                            <div className="mt-1 flex items-center gap-2.5">
                                                <div className="flex-1">
                                                    <UsageBar share={part.share} />
                                                </div>
                                                <span className="w-14 text-right">{percent(part.share)}</span>
                                            </div>
                                        )}
                                    </li>
                                );
                            })}
                        </ul>
                    </div>
                ))}
            </div>
        </section>
    );
}

export default function Comparison(props: Props) {
    const { deputies, minimum } = props;
    const withUsage = deputies.filter((deputy): deputy is ComparedDeputy => deputy.usage !== null);

    return (
        <Layout>
            <div className="wrap flex flex-col gap-7 py-6 wide:gap-10 wide:pt-9 wide:pb-14">
                <div>
                    <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                        Comparar deputados
                    </h1>
                    <p className="mt-2 mb-4.5 text-tx2">
                        Escolha dois ou três. O período e a regra são iguais para todos.
                    </p>
                    <Chooser {...props} />
                </div>
                {deputies.length < minimum ? (
                    <p className="rounded-md bg-soft p-5">{missingText(deputies)}</p>
                ) : (
                    <>
                        <Shares {...props} />
                        {withUsage.length > 0 && (
                            <>
                                <Amounts deputies={withUsage} />
                                <Categories deputies={withUsage} labels={props.categories} />
                            </>
                        )}
                        <CopyLink
                            key={props.shareUrl}
                            url={props.shareUrl}
                            label="Copiar link desta comparação"
                            fieldLabel="Endereço desta comparação"
                        />
                    </>
                )}
            </div>
        </Layout>
    );
}
