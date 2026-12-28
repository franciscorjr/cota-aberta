import { Link } from '@inertiajs/react';

import ChoiceSelect from '../components/ChoiceSelect';
import ExpenseRow, { type Expense } from '../components/ExpenseRow';
import InvoiceNotes from '../components/InvoiceNotes';
import Layout from '../components/Layout';
import Pagination from '../components/Pagination';
import PeriodPicker from '../components/PeriodPicker';
import { capitalize, integer, money, monthLabel, monthName, settledText } from '../lib/format';
import { CHOOSE_ANOTHER_PERIOD, NOT_LISTED, ONLY_ADJUSTMENTS } from '../lib/texts';
import type { Choice, PeriodChoices } from '../lib/types';

interface Props {
    name: string;
    profileUrl: string;
    period: PeriodChoices;
    months: Choice[];
    categories: Choice[];
    supplier: { name: string; removeUrl: string } | null;
    clearUrl: string | null;
    /** In the months shown. */
    wasInOffice: boolean;
    /** Whether the Chamber still listed the deputy when the months started. */
    wasListed: boolean;
    hasSettled: boolean;
    hasPartial: boolean;
    settledCents: number;
    partialCents: number;
    count: number;
    page: number;
    pages: number;
    previousUrl: string | null;
    nextUrl: string | null;
    expenses: Expense[];
}

/** Joins the expenses of the same month, which already come together. */
function byMonth(expenses: Expense[]): Expense[][] {
    const groups: Expense[][] = [];
    for (const expense of expenses) {
        const group = groups.at(-1);
        if (group && group[0].year === expense.year && group[0].month === expense.month) {
            group.push(expense);
        } else {
            groups.push([expense]);
        }
    }

    return groups;
}

export default function DeputyExpenses(props: Props) {
    const { name, period, wasInOffice, count, supplier, clearUrl } = props;
    const isEmptyOutOfOffice = !wasInOffice && count === 0;
    const hasSettled = props.hasSettled && !isEmptyOutOfOffice;
    const hasPartial = props.hasPartial && !isEmptyOutOfOffice;
    const chosenMonth = props.months.slice(1).find((month) => month.selected);
    const when = chosenMonth ? monthLabel(chosenMonth.label).toLowerCase() : period.label;
    const hasOtherFilters = supplier !== null || !props.categories[0].selected;
    const [allMonths, ...months] = props.months;
    const row = 'amount-row items-baseline [&+&]:border-t [&+&]:border-line [&+&]:pt-3';

    return (
        <Layout>
            <div className="wrap grid grid-cols-1 gap-6 py-6 wide:grid-cols-[20rem_minmax(0,1fr)] wide:items-start wide:gap-14 wide:pt-8 wide:pb-14">
                <div className="flex min-w-0 flex-col gap-4 wide:gap-8">
                    <div className="flex flex-col gap-4">
                        <div>
                            <Link href={props.profileUrl} className="inline-flex min-h-11 items-center font-semibold">
                                Voltar ao perfil
                            </Link>
                            <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight break-words wide:text-4xl">
                                Despesas de {name}
                            </h1>
                        </div>
                        <PeriodPicker period={period} />
                    </div>
                    <section
                        aria-label="Filtros"
                        className="flex flex-col gap-3.5 bg-tint px-5 py-5 max-wide:-mx-5 wide:rounded-lg wide:p-7"
                    >
                        {!period.isRange && (
                            <ChoiceSelect
                                label="Mês"
                                choices={[
                                    allMonths,
                                    ...months.map((month) => ({ ...month, label: monthLabel(month.label) })),
                                ]}
                            />
                        )}
                        <ChoiceSelect label="Tipo de despesa" choices={props.categories} />
                        {supplier && (
                            <div>
                                <p className="break-words">
                                    Só pagamentos a <strong>{supplier.name || 'fornecedor não informado'}</strong>
                                </p>
                                <Link
                                    href={supplier.removeUrl}
                                    preserveScroll
                                    preserveState
                                    className="inline-flex min-h-11 items-center font-bold"
                                >
                                    Remover este filtro
                                </Link>
                            </div>
                        )}
                        {clearUrl && (
                            <Link
                                href={clearUrl}
                                preserveScroll
                                preserveState
                                className="flex min-h-11 items-center self-start font-bold"
                            >
                                Limpar filtros
                            </Link>
                        )}
                    </section>
                </div>
                <section className="min-w-0">
                    <div aria-live="polite">
                        <h2 id="despesas" tabIndex={-1} className="section-title mb-4">
                            {isEmptyOutOfOffice
                                ? `Não ocupou o cargo ${when.includes(' a ') ? 'de' : 'em'} ${when}`
                                : `${integer(count)} ${count === 1 ? 'despesa' : 'despesas'} ${period.isYear ? 'em' : 'de'} ${period.label}`}
                        </h2>
                        <div className="flex flex-col gap-3">
                            {hasSettled && (
                                <p className={row}>
                                    <span>
                                        {period.isRange ? 'Total do intervalo' : 'Total dos meses consolidados'}
                                    </span>
                                    <strong className="text-lg whitespace-nowrap min-[22.5rem]:text-xl">
                                        {money(props.settledCents)}
                                    </strong>
                                </p>
                            )}
                            {hasPartial && (
                                <p className={row}>
                                    <span>Total dos meses parciais</span>
                                    <strong className="text-lg whitespace-nowrap min-[22.5rem]:text-xl">
                                        {money(props.partialCents)}
                                    </strong>
                                </p>
                            )}
                        </div>
                        {period.isRange && <p className="mt-3 text-sm text-tx2">{settledText(period)}</p>}
                        {hasPartial && (
                            <p className="mt-3 text-sm text-tx2">
                                Meses parciais ainda podem receber notas e não entram no percentual do perfil.
                            </p>
                        )}
                    </div>
                    {!wasInOffice && count > 0 && (
                        <p className="mt-5 rounded-md bg-soft p-5">{props.wasListed ? ONLY_ADJUSTMENTS : NOT_LISTED}</p>
                    )}
                    {isEmptyOutOfOffice && !hasOtherFilters && <p className="mt-3">{CHOOSE_ANOTHER_PERIOD}</p>}
                    {count === 0 && (wasInOffice || hasOtherFilters) && (
                        <p className="mt-5 rounded-md bg-soft p-5">
                            {clearUrl ? 'Nenhuma despesa combina com esses filtros.' : 'Nenhuma despesa neste período.'}
                        </p>
                    )}
                    {byMonth(props.expenses).map((expenses) => {
                        const { year, month, isPartial } = expenses[0];

                        return (
                            <section key={`${year}-${month}`} className="mt-8">
                                <h3 className="border-b-[1.5px] border-tx pb-2 font-bold">
                                    {capitalize(monthName(month))} de {year}
                                    {isPartial && <span className="font-medium text-tx2">, mês parcial</span>}
                                </h3>
                                <ul>
                                    {expenses.map((expense, index) => (
                                        <ExpenseRow key={index} expense={expense} />
                                    ))}
                                </ul>
                            </section>
                        );
                    })}
                    <InvoiceNotes expenses={props.expenses} />
                    <Pagination {...props} headingId="despesas" />
                </section>
            </div>
        </Layout>
    );
}
