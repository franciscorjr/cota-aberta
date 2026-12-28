import { Link } from '@inertiajs/react';

import CategoryList, { type CategoryUse } from '../components/CategoryList';
import DaysList, { type Days } from '../components/DaysList';
import DeputyPhoto from '../components/DeputyPhoto';
import ExpenseRow, { documentText, SupplierName, type Expense } from '../components/ExpenseRow';
import ExternalLink from '../components/ExternalLink';
import InvoiceNotes from '../components/InvoiceNotes';
import Layout from '../components/Layout';
import PeriodPicker from '../components/PeriodPicker';
import QuotaBar, { QuotaScale } from '../components/QuotaBar';
import UsageChart from '../components/UsageChart';
import type { Bar } from '../lib/chart';
import { date, integer, money, partyName, percent, settledText } from '../lib/format';
import { NOT_A_JUDGEMENT, NOT_LISTED, ONLY_ADJUSTMENTS, OVER_QUOTA } from '../lib/texts';
import type { Choice, PeriodChoices } from '../lib/types';

interface Usage {
    /** In tenths of a percentage point. */
    share: number;
    isAboveQuota: boolean;
    usedCents: number;
    baseQuotaCents: number;
    averageCents: number;
    exerciseDays: number;
    minExerciseDays: number;
    position: number | null;
    compared: number;
}

interface Supplier {
    name: string;
    url: string | null;
    document: string | null;
    usedCents: number;
}

interface Props {
    name: string;
    party: string;
    state: string;
    ofState: string;
    photoUrl: string | null;
    initials: string;
    terms: Days[];
    period: PeriodChoices;
    status: 'settled' | 'unsettled' | 'adjustments' | 'absent';
    usage: Usage | null;
    usedCents: number | null;
    /** Only of who the Chamber stopped listing. */
    lastListedOn: string | null;
    /** The part of the total after that day. */
    laterCents: number;
    rankingUrl: string;
    compareUrl: string;
    sharingUrl: string | null;
    roles: Days[];
    bars: Bar[];
    categories: CategoryUse[];
    suppliers: Supplier[];
    expenses: Expense[];
    expensesUrl: string;
    parties: Days[];
    periodsInOffice: Choice[];
    chamberUrl: string;
}

const STATUS_TEXT = {
    unsettled: 'Ainda não há mês consolidado neste período.',
    adjustments: ONLY_ADJUSTMENTS,
    absent: 'Não ocupou o cargo neste período.',
};

function Heading(props: Props) {
    return (
        <div className="flex flex-col gap-5 pt-6 pb-5 wide:flex-row wide:items-center wide:justify-between wide:gap-8 wide:pt-9 wide:pb-1">
            <div className="flex min-w-0 items-center gap-4">
                <DeputyPhoto key={props.photoUrl} url={props.photoUrl} name={props.name} initials={props.initials} />
                <div className="flex min-w-0 flex-col gap-1">
                    <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight break-words wide:text-4xl">
                        {props.name}
                    </h1>
                    <div className="font-semibold">
                        {partyName(props.party)}, {props.state}
                    </div>
                    {props.terms.length > 0 && (
                        <div className="text-sm text-tx3">
                            <DaysList
                                days={props.terms}
                                visible={2}
                                prefix="No cargo"
                                moreLabel="Ver todos os períodos no cargo"
                            />
                        </div>
                    )}
                </div>
            </div>
            <div className="wide:w-100 wide:flex-none">
                <PeriodPicker period={props.period} />
            </div>
        </div>
    );
}

function NotListed({ day, laterCents, usedCents }: { day: string; laterCents: number; usedCents: number | null }) {
    return (
        <div className="flex flex-col gap-2 rounded-md bg-card p-3.5 text-sm">
            <p>
                <strong>A Câmara deixou de listar este deputado.</strong> Os dias no cargo contam até {date(day)}, a
                última verificação com esse nome na lista.
            </p>
            {laterCents !== 0 && (
                <p>
                    As despesas dos meses seguintes somam {money(laterCents)}. Elas entram no total
                    {usedCents !== null && `, de ${money(usedCents)}`}, mas não no percentual, na média nem no ranking.
                </p>
            )}
        </div>
    );
}

function Summary(props: Props) {
    const { usage, period, status, usedCents, ofState, roles, periodsInOffice, lastListedOn, laterCents } = props;

    return (
        <section className="flex flex-col gap-4 bg-tint px-5 py-6 max-wide:-mx-5 wide:rounded-lg wide:p-7">
            <h2 className="font-bold">
                Uso da cota parlamentar {period.isYear ? 'em' : 'de'} {period.label}
            </h2>
            {usage && (
                <>
                    <div>
                        <div className="text-[min(4.25rem,21.25vw)] leading-none font-extrabold tracking-[-0.045em] text-ac">
                            {percent(usage.share)}
                        </div>
                        <div className="mt-1.5 text-lg font-semibold">da cota-base {ofState}</div>
                    </div>
                    <div>
                        <QuotaBar share={usage.share} large />
                        <QuotaScale />
                    </div>
                    <p>
                        Usou <strong>{money(usage.usedCents)}</strong> de uma cota-base de {money(usage.baseQuotaCents)}
                        .
                    </p>
                    {usage.isAboveQuota && <p className="rounded-md bg-card p-3.5 text-sm">{OVER_QUOTA}</p>}
                    <p className="text-sm text-tx2">{settledText(period)}</p>
                </>
            )}
            {status !== 'settled' && (
                <>
                    <p>{status === 'adjustments' && laterCents !== 0 ? NOT_LISTED : STATUS_TEXT[status]}</p>
                    {usedCents !== null && (
                        <p>
                            Total usado: <strong>{money(usedCents)}</strong>
                        </p>
                    )}
                </>
            )}
            {lastListedOn && <NotListed day={lastListedOn} laterCents={laterCents} usedCents={usedCents} />}
            {periodsInOffice.length > 0 && (
                <div>
                    <p className="text-sm text-tx2">Períodos com exercício:</p>
                    <ul className="flex flex-wrap gap-x-5">
                        {periodsInOffice.map((choice) => (
                            <li key={choice.url}>
                                <Link href={choice.url} className="flex min-h-11 items-center font-bold">
                                    {choice.label}
                                </Link>
                            </li>
                        ))}
                    </ul>
                </div>
            )}
            <div className="text-sm">
                <p>A cota-base é o valor que a Câmara define para cada estado.</p>
                <p className="mt-1.5">{NOT_A_JUDGEMENT}</p>
            </div>
            <details className="border-t border-tline">
                <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                    Entenda este número
                </summary>
                <p>
                    A cota paga despesas do mandato, como passagens, combustível e escritório. A cota-base é um valor
                    mensal.
                </p>
                <Link href="/metodologia#conta" className="inline-flex min-h-11 items-center font-bold">
                    Ver como fazemos a conta
                </Link>
            </details>
            {roles.length > 0 && (
                <div className="flex flex-col gap-2 rounded-md border border-tline bg-card p-3.5 text-sm">
                    <h3 className="font-bold">Cargos que podem aumentar a cota</h3>
                    <DaysList days={roles} visible={5} moreLabel="Ver todos os cargos" />
                    <p className="text-tx2">
                        O percentual não inclui esse adicional. Os dados públicos não mostram quem o recebeu em todos os
                        casos.
                    </p>
                    <Link href="/metodologia#casos" className="inline-flex min-h-11 items-center self-start font-bold">
                        Entenda os casos especiais
                    </Link>
                </div>
            )}
        </section>
    );
}

function Measures({ usage, rankingUrl }: { usage: Usage; rankingUrl: string }) {
    const { position, exerciseDays } = usage;
    const row = 'amount-row items-baseline border-line [&+&]:border-t [&+&]:pt-3.5';

    return (
        <section className="flex flex-col gap-3.5">
            <div className={row}>
                <span>Média por mês no cargo</span>
                <strong className="text-xl whitespace-nowrap">{money(usage.averageCents)}</strong>
            </div>
            {position !== null && (
                <div className={row}>
                    <span>Posição no ranking</span>
                    <strong className="text-xl whitespace-nowrap">
                        {integer(position)}º de {integer(usage.compared)}
                    </strong>
                </div>
            )}
            <p className={position === null ? 'border-t border-line pt-3.5' : 'text-sm text-tx3'}>
                {position === null
                    ? `Fora do ranking: ficou ${exerciseDays} ${exerciseDays === 1 ? 'dia' : 'dias'} no cargo em meses consolidados. O mínimo é ${usage.minExerciseDays}. `
                    : 'Do maior para o menor uso. '}
                <Link href={rankingUrl}>Ver o ranking</Link>
            </p>
        </section>
    );
}

function Suppliers({ suppliers }: { suppliers: Supplier[] }) {
    return (
        <section className="section-line">
            <h2 className="section-title mb-2">Quem mais recebeu</h2>
            <ol>
                {suppliers.map((supplier) => (
                    <li key={`${supplier.document}${supplier.name}`} className="border-b border-line py-3.5">
                        <div className="amount-row">
                            <span className="min-w-0 font-semibold break-words">
                                <SupplierName name={supplier.name} url={supplier.url} />
                            </span>
                            <span className="font-bold whitespace-nowrap">{money(supplier.usedCents)}</span>
                        </div>
                        <div className="text-sm text-tx3">{documentText(supplier.document)}</div>
                    </li>
                ))}
            </ol>
        </section>
    );
}

export default function Profile(props: Props) {
    const { usage, period, bars, categories, suppliers, expenses, parties } = props;

    return (
        <Layout>
            <div className="wrap pb-10 wide:pb-14">
                <Heading {...props} />
                <div className="grid grid-cols-1 gap-7 wide:grid-cols-[23.75rem_minmax(0,1fr)] wide:items-start wide:gap-14 wide:pt-8">
                    <div className="flex min-w-0 flex-col gap-6 wide:gap-8">
                        <Summary {...props} />
                        {usage && <Measures usage={usage} rankingUrl={props.rankingUrl} />}
                        <div className="flex flex-wrap gap-3">
                            <Link href={props.compareUrl} className="button-link flex-1">
                                Comparar
                            </Link>
                            {props.sharingUrl && (
                                <Link href={props.sharingUrl} className="button-link flex-1">
                                    Compartilhar
                                </Link>
                            )}
                        </div>
                    </div>
                    <div className="flex min-w-0 flex-col gap-7 wide:gap-11">
                        {bars.length > 0 && (
                            <UsageChart key={`${props.name}${period.label}`} bars={bars} isYear={period.isYear} />
                        )}
                        {categories.length > 0 && (
                            <div className="grid grid-cols-1 gap-7 wide:grid-cols-2 wide:gap-11">
                                <CategoryList categories={categories} />
                                {suppliers.length > 0 && <Suppliers suppliers={suppliers} />}
                            </div>
                        )}
                        {expenses.length > 0 && (
                            <section className="section-line">
                                <h2 className="section-title mb-2">Despesas mais recentes</h2>
                                <ul>
                                    {expenses.map((expense, index) => (
                                        <ExpenseRow key={index} expense={expense} showPartial />
                                    ))}
                                </ul>
                                <InvoiceNotes expenses={expenses} />
                                <Link href={props.expensesUrl} className="button-link mt-4">
                                    Ver todas as despesas
                                </Link>
                            </section>
                        )}
                        {parties.length > 0 && (
                            <section className="section-line">
                                <h2 className="section-title mb-3">Partidos na legislatura</h2>
                                <DaysList
                                    days={parties.map((party) => ({ ...party, name: partyName(party.name ?? '') }))}
                                    visible={parties.length}
                                    moreLabel=""
                                />
                            </section>
                        )}
                        <p className="section-line">
                            <ExternalLink
                                href={props.chamberUrl}
                                className="inline-flex min-h-11 items-center font-bold"
                            >
                                Conferir na página da Câmara
                            </ExternalLink>
                        </p>
                    </div>
                </div>
            </div>
        </Layout>
    );
}
