import { Link } from '@inertiajs/react';

import ExternalLink from '../components/ExternalLink';
import Layout from '../components/Layout';
import Pagination from '../components/Pagination';
import PeriodPicker from '../components/PeriodPicker';
import UsageBar from '../components/UsageBar';
import { date, integer, money, monthName, percent, settledText } from '../lib/format';
import type { Choice, PeriodChoices } from '../lib/types';

interface Received {
    usedCents: number;
    deputies: number;
    onlyCategory: string | null;
}

interface Payer {
    name: string;
    url: string;
    expensesUrl: string;
    party: string;
    state: string;
    usedCents: number;
    /** In tenths of a percentage point, as is the bar of a year. */
    share: number | null;
}

interface Year {
    year: number;
    firstMonth: number;
    lastMonth: number;
    usedCents: number;
    bar: number | null;
    isChosen: boolean;
}

interface Payment {
    deputy: string;
    deputyUrl: string;
    kind: string;
    issuedOn: string | null;
    usedCents: number;
    invoiceUrl: string | null;
    isPartial: boolean;
}

interface Props {
    name: string;
    cnpj: string;
    otherNames: string[];
    otherNameCount: number;
    period: PeriodChoices;
    received: Received | null;
    payers: Payer[];
    page: number;
    pages: number;
    previousUrl: string | null;
    nextUrl: string | null;
    years: Year[];
    payments: Payment[];
    periodsReceived: Choice[];
}

const NOTICE =
    'Receber da cota não indica irregularidade. Deputados podem contratar empresas para serviços do mandato. Esta página não mostra outros contratos da empresa.';

function OtherNames({ names, count }: { names: string[]; count: number }) {
    const hidden = count - names.length;

    return (
        <details className="mt-1.5">
            <summary className="min-h-11 cursor-pointer py-2.5 font-semibold">
                Aparece com {count === 1 ? 'outro nome' : `outros ${integer(count)} nomes`}
            </summary>
            <ul className="list-disc pl-5">
                {names.map((name) => (
                    <li key={name} className="break-words">
                        {name}
                    </li>
                ))}
            </ul>
            {hidden > 0 && (
                <p className="mt-1.5">
                    E mais {integer(hidden)} {hidden === 1 ? 'nome' : 'nomes'}.
                </p>
            )}
            <p className="mt-1.5 text-sm text-tx2">Somamos tudo pelo CNPJ.</p>
        </details>
    );
}

function Total({ received, period }: { received: Received | null; period: PeriodChoices }) {
    const hasSettled = period.isClosed || period.settledUntil !== null;

    return (
        <section className="bg-tint px-5 py-6 max-wide:-mx-5 wide:rounded-lg wide:p-7">
            <h2 className="font-bold">
                Recebeu da cota parlamentar{period.isYear ? ' em ' : ', '}
                {period.label}
            </h2>
            {received ? (
                <>
                    <div className="mt-2 text-[27px] leading-tight font-extrabold tracking-tight min-[360px]:text-[32px] wide:text-[34px]">
                        {money(received.usedCents)}
                    </div>
                    <p className="mt-2">
                        Pago por {integer(received.deputies)} {received.deputies === 1 ? 'deputado' : 'deputados'}
                        {received.onlyCategory && (
                            <>
                                , tudo em <strong>{received.onlyCategory}</strong>
                            </>
                        )}
                        .
                    </p>
                    <p className="mt-2 text-sm text-tx2">{settledText(period)}</p>
                </>
            ) : (
                <p className="mt-2">
                    {hasSettled ? 'Nenhum pagamento nos meses consolidados deste período.' : settledText(period)}
                </p>
            )}
            <p className="mt-4.5 rounded-md bg-card p-3.5 text-sm">{NOTICE}</p>
        </section>
    );
}

function Payers(props: Props) {
    return (
        <section>
            <h2 id="contratantes" tabIndex={-1} className="section-title">
                Quem contratou
            </h2>
            <p className="mt-1.5 text-sm text-tx2">Do maior para o menor valor no período.</p>
            <ul>
                {props.payers.map(({ name, url, expensesUrl, party, state, usedCents, share }) => (
                    <li key={url} className="border-b border-line pt-3.5 pb-1.5">
                        <div className="flex justify-between gap-3">
                            <div className="min-w-0">
                                <Link href={url} className="font-bold break-words">
                                    {name}
                                </Link>
                                <div className="text-sm text-tx2">
                                    {party}, {state}
                                </div>
                            </div>
                            <strong className="whitespace-nowrap">{money(usedCents)}</strong>
                        </div>
                        {share !== null && (
                            <>
                                <div className="mt-2">
                                    <UsageBar share={share} />
                                </div>
                                <p className="mt-1 text-sm text-tx2">
                                    {percent(share)} do que a empresa recebeu da cota
                                </p>
                            </>
                        )}
                        <Link href={expensesUrl} className="inline-flex min-h-11 items-center text-sm font-semibold">
                            Ver as despesas<span className="sr-only"> de {name} com este fornecedor</span>
                        </Link>
                    </li>
                ))}
            </ul>
            <Pagination {...props} headingId="contratantes" />
        </section>
    );
}

function yearLabel({ year, firstMonth, lastMonth }: Year): string {
    if (firstMonth === lastMonth) {
        return `${year}, só ${monthName(firstMonth)}`;
    }
    const since = firstMonth > 1 ? `, desde ${monthName(firstMonth)}` : '';
    const until = lastMonth < 12 ? `, até ${monthName(lastMonth)}` : '';

    return `${year}${since}${until}`;
}

function Years({ years }: { years: Year[] }) {
    return (
        <section className="section-line max-wide:order-1">
            <h2 className="section-title mb-4">Valor recebido por ano</h2>
            <ul className="flex flex-col gap-3.5">
                {years.map((year) => (
                    <li key={year.year}>
                        <div className="flex justify-between gap-3">
                            <span className={year.isChosen ? 'font-bold' : ''}>{yearLabel(year)}</span>
                            <strong className="whitespace-nowrap">{money(year.usedCents)}</strong>
                        </div>
                        {year.bar !== null && (
                            <div className="mt-1.5">
                                <UsageBar share={year.bar} />
                            </div>
                        )}
                    </li>
                ))}
            </ul>
        </section>
    );
}

function Payments({ payments }: { payments: Payment[] }) {
    return (
        <section className="section-line max-wide:order-2">
            <h2 className="section-title mb-2">Pagamentos mais recentes</h2>
            <ul>
                {payments.map((payment, index) => (
                    <li key={index} className="flex justify-between gap-3 border-b border-line pt-3.5 pb-1.5">
                        <div className="min-w-0">
                            <Link href={payment.deputyUrl} className="font-semibold break-words">
                                {payment.deputy}
                            </Link>
                            <div className="text-sm text-tx2">{payment.kind}</div>
                            <div className="text-sm text-tx3">
                                {payment.issuedOn ? date(payment.issuedOn) : 'Sem data'}
                            </div>
                            {payment.isPartial && <div className="text-sm text-tx2">Mês parcial</div>}
                            {payment.usedCents < 0 && (
                                <div className="text-sm text-tx2">Crédito ou estorno, reduz o total</div>
                            )}
                            {payment.invoiceUrl ? (
                                <ExternalLink
                                    href={payment.invoiceUrl}
                                    className="inline-flex min-h-11 items-center text-sm font-semibold"
                                >
                                    Ver nota na Câmara
                                </ExternalLink>
                            ) : (
                                <div className="flex min-h-11 items-center text-sm text-tx3">Sem nota publicada</div>
                            )}
                        </div>
                        <div className="font-bold whitespace-nowrap">{money(payment.usedCents)}</div>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function NothingReceived({ periods }: { periods: Choice[] }) {
    return (
        <section className="rounded-md bg-soft p-5">
            <p>Não recebeu da cota neste período.</p>
            {periods.length > 0 && (
                <>
                    <p className="mt-3 font-bold">Recebeu em:</p>
                    <ul className="flex flex-wrap gap-x-5">
                        {periods.map(({ label, url }) => (
                            <li key={url}>
                                <Link href={url} className="inline-flex min-h-11 items-center font-semibold">
                                    {label}
                                </Link>
                            </li>
                        ))}
                    </ul>
                </>
            )}
            <p className="mt-3 text-sm text-tx2">{NOTICE}</p>
        </section>
    );
}

export default function Supplier(props: Props) {
    const { name, period, received, payers, years, payments } = props;
    const isEmpty = !received && payments.length === 0;

    return (
        <Layout note="Só CNPJ tem página. Pessoas físicas aparecem nas despesas com o CPF oculto.">
            <div className="wrap flex flex-col gap-6 py-6 wide:gap-9 wide:pt-9 wide:pb-14">
                <div>
                    <p className="text-sm font-bold text-tx2">Fornecedor</p>
                    <h1 className="text-[27px] leading-tight font-extrabold tracking-tight break-words wide:text-4xl">
                        {name || 'Fornecedor não informado'}
                    </h1>
                    <p className="mt-1.5 text-tx2">CNPJ {props.cnpj}</p>
                    {props.otherNameCount > 0 && <OtherNames names={props.otherNames} count={props.otherNameCount} />}
                    <div className="mt-4 wide:max-w-[460px]">
                        <PeriodPicker period={period} />
                    </div>
                </div>
                {isEmpty ? (
                    <NothingReceived periods={props.periodsReceived} />
                ) : (
                    // Each column is a stack, whose sections are in a single one in narrow screens...
                    <div className="flex flex-col gap-7 wide:grid wide:grid-cols-[420px_minmax(0,1fr)] wide:items-start wide:gap-14">
                        <div className="flex min-w-0 flex-col gap-9 max-wide:contents">
                            <Total received={received} period={period} />
                            {years.some(({ usedCents }) => usedCents !== 0) && <Years years={years} />}
                        </div>
                        <div className="flex min-w-0 flex-col gap-9 max-wide:contents">
                            {payers.length > 0 && <Payers {...props} />}
                            {payments.length > 0 && <Payments payments={payments} />}
                        </div>
                    </div>
                )}
            </div>
        </Layout>
    );
}
