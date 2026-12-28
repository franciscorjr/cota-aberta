import { Link } from '@inertiajs/react';

import Explanation from '../components/Explanation';
import Layout from '../components/Layout';
import Pagination from '../components/Pagination';
import MonthPicker from '../components/MonthPicker';
import PeriodPicker from '../components/PeriodPicker';
import RankingFilters, { type Filters } from '../components/RankingFilters';
import RankingList, { type Measure, type RankedDeputy } from '../components/RankingList';
import UnrankedList, { type Unranked } from '../components/UnrankedList';
import { integer, money, settledText } from '../lib/format';
import { NOT_A_JUDGEMENT } from '../lib/texts';
import type { Choice, MonthChoices, PeriodChoices } from '../lib/types';

interface Props extends Filters {
    period: PeriodChoices;
    /** Missing without a settled month. */
    months: MonthChoices | null;
    /** Why a range has no share, and what limits its reading. Empty in a period. */
    rangeNotes: string[];
    directions: Choice[];
    measure: Measure;
    expense: string | null;
    isScoped: boolean;
    compared: number;
    /** Why the months are too few to compare anyone. */
    whyNobody: string | null;
    shown: number;
    page: number;
    pages: number;
    previousUrl: string | null;
    nextUrl: string | null;
    deputies: RankedDeputy[];
    /** Who the name matches, but was in office for too few days. */
    unranked: Unranked[];
    /** Who is out of the comparison, but used more than the first place of a range. */
    above: { name: string; days: number; usedCents: number; url: string }[];
    /** What every deputy used, compared or not. Missing with a state, a party or a name. */
    totalCents: number | null;
    minExerciseDays: number;
    /** How many days the settled months have. */
    periodDays: number | null;
}

/** The common minimum, of which a shorter range needs every day. */
const FULL_MINIMUM = 90;

function deputies(count: number): string {
    return `${integer(count)} ${count === 1 ? 'deputado' : 'deputados'}`;
}

export default function Ranking(props: Props) {
    const { period, months, directions, expense, isScoped, compared, shown, minExerciseDays } = props;
    const [noShare, ...limits] = props.rangeNotes;
    const needsEveryDay = minExerciseDays < FULL_MINIMUM;
    const direction = directions.find((choice) => choice.selected)?.label;
    const kind = expense?.toLowerCase();
    const scope = isScoped
        ? `Mostrando ${integer(shown)} de ${deputies(compared)}. A posição é a do país inteiro.`
        : `${deputies(compared)} ${compared === 1 ? 'comparado' : 'comparados'}.`;
    const summary = props.whyNobody ? `Ninguém entrou na comparação. ${props.whyNobody}` : scope;

    return (
        <Layout>
            <div className="wrap grid grid-cols-1 gap-6 py-6 wide:grid-cols-[20rem_minmax(0,1fr)] wide:items-start wide:gap-9 min-[62.5rem]:gap-14 wide:pt-8 wide:pb-14">
                <div className="flex min-w-0 flex-col gap-4 wide:gap-8">
                    <div className="flex flex-col gap-4">
                        <div>
                            <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                                Ranking da cota parlamentar
                            </h1>
                            <p className="mt-2 text-tx2">
                                {noShare
                                    ? 'Compara quanto cada deputado usou. Não avalia a qualidade do mandato.'
                                    : 'Compara o uso com a cota-base, o valor que a Câmara define para cada estado. Não avalia o mandato.'}
                            </p>
                            {noShare && (
                                <p className="mt-3.5 rounded-md bg-soft px-3.5 py-3 text-[0.9375rem]">{noShare}</p>
                            )}
                        </div>
                        <div className="flex flex-col gap-1">
                            <PeriodPicker period={period} />
                            {months && (
                                <MonthPicker
                                    key={`${months.first} ${months.last} ${period.isRange}`}
                                    action="/ranking"
                                    months={months}
                                    isRange={period.isRange}
                                />
                            )}
                        </div>
                        <nav
                            aria-label="Ordem"
                            className="grid grid-cols-[repeat(auto-fit,minmax(7.5rem,1fr))] gap-2.5"
                        >
                            {directions.map((choice) => (
                                <Link
                                    key={choice.url}
                                    href={choice.url}
                                    preserveScroll
                                    preserveState
                                    aria-current={choice.selected ? 'true' : undefined}
                                    className="button-link aria-[current]:bg-seg aria-[current]:text-onseg"
                                >
                                    {choice.label}
                                </Link>
                            ))}
                        </nav>
                    </div>
                    <RankingFilters filters={props} />
                </div>
                <div className="flex min-w-0 flex-col gap-8">
                    <section>
                        <div aria-live="polite">
                            <h2 id="resultado" tabIndex={-1} className="section-title">
                                {direction}
                                {kind && ` com ${kind}`}
                                {period.isYear ? ` em ${period.label}` : `, ${period.label}`}
                            </h2>
                            <p className="mt-1.5 text-sm text-tx2">
                                {summary} {settledText(period)}
                                {needsEveryDay &&
                                    ` Entra quem ficou no cargo em todos os ${minExerciseDays} dias do intervalo.`}
                            </p>
                            {limits.map((limit) => (
                                <p key={limit} className="mt-1.5 text-sm font-bold">
                                    {limit}
                                </p>
                            ))}
                            {kind && (
                                <p className="mt-1.5 text-sm text-tx2">
                                    Os valores são só os desse tipo de despesa.
                                    {!noShare && ' O percentual é esse valor dividido pela cota-base inteira.'}
                                </p>
                            )}
                        </div>
                        {props.deputies.some(({ share }) => (share ?? 0) > 1000) && (
                            <p className="mt-3 rounded-md bg-soft px-3.5 py-2.5 text-[0.9375rem]">
                                Passar de 100% não indica irregularidade.{' '}
                                <a href="#acima-de-100" className="inline-block">
                                    Entenda como acontece
                                </a>
                            </p>
                        )}
                        {props.above.length > 0 && (
                            <ul className="mt-5 flex flex-col gap-3 rounded-md bg-soft p-5">
                                {props.above.map((person) => (
                                    <li key={person.url} className="break-words">
                                        <Link href={person.url} className="font-bold">
                                            {person.name}
                                        </Link>{' '}
                                        usou mais que o primeiro colocado, {money(person.usedCents)}, mas está fora da
                                        comparação: ficou {integer(person.days)} {person.days === 1 ? 'dia' : 'dias'} no
                                        cargo. O mínimo é {minExerciseDays}.
                                    </li>
                                ))}
                            </ul>
                        )}
                        {props.deputies.length > 0 ? (
                            <>
                                <RankingList
                                    deputies={props.deputies}
                                    measure={props.measure}
                                    expense={expense}
                                    periodDays={props.periodDays}
                                />
                                <p className="mt-4 text-sm text-tx2">
                                    {!noShare && 'A linha em cada barra marca 100% da cota-base. '}A posição usa o valor
                                    exato, com mais casas do que a tela mostra.
                                </p>
                            </>
                        ) : (
                            (compared > 0 || props.name) &&
                            props.unranked.length === 0 && (
                                <p className="mt-5 rounded-md bg-soft p-5">
                                    Nenhum deputado combina com esses filtros.
                                    {props.name && ' Confira o nome ou mude os outros filtros.'}
                                </p>
                            )
                        )}
                        <UnrankedList people={props.unranked} minDays={minExerciseDays} />
                        <Pagination {...props} headingId="resultado" />
                        <div aria-live="polite">
                            {props.totalCents !== null && (
                                <p className="mt-6 border-y border-line py-3">
                                    Total de todos os deputados do período{kind && `, com ${kind}`}:{' '}
                                    <strong className="whitespace-nowrap">{money(props.totalCents)}</strong>
                                    <span className="block text-sm text-tx2">
                                        Inclui quem ficou fora da comparação.
                                    </span>
                                </p>
                            )}
                        </div>
                    </section>
                    <section className="section-line">
                        <h2 className="section-title mb-2">Como ler o ranking</h2>
                        {noShare ? (
                            <Explanation title="O que o total não mostra?">
                                A cota é maior em estados mais distantes de Brasília, por causa das passagens. O total e
                                a média não levam essa diferença em conta. Para comparar pelo percentual, escolha um ano
                                ou o mandato.
                            </Explanation>
                        ) : (
                            <>
                                <Explanation title="Por que usar o percentual?">
                                    A cota é maior em estados mais distantes de Brasília, por causa das passagens. O
                                    percentual compara cada deputado com o valor do próprio estado.
                                </Explanation>
                                <Explanation title="Como alguém passa de 100%?" id="acima-de-100">
                                    Alguns cargos dão direito a um adicional, que não entra na cota-base. O gasto também
                                    pode passar do teto, e o excedente é descontado da remuneração.
                                </Explanation>
                            </>
                        )}
                        <Explanation title="Quem fica fora?">
                            {needsEveryDay
                                ? 'Quem não ficou no cargo em todos os dias do intervalo.'
                                : `Quem ficou menos de ${minExerciseDays} dias no cargo no período, contando só meses consolidados.`}{' '}
                            Essas pessoas têm perfil próprio, sem posição.
                        </Explanation>
                        <p className="mt-4 text-sm text-tx2">{NOT_A_JUDGEMENT}</p>
                        <ul className="mt-2 flex flex-wrap gap-x-6">
                            <li>
                                <Link
                                    href="/metodologia#ranking"
                                    className="inline-flex min-h-11 items-center font-bold"
                                >
                                    Quem entra no ranking
                                </Link>
                            </li>
                            <li>
                                <Link
                                    href="/metodologia#cota-base"
                                    className="inline-flex min-h-11 items-center font-bold"
                                >
                                    Cota-base de cada estado
                                </Link>
                            </li>
                        </ul>
                    </section>
                </div>
            </div>
        </Layout>
    );
}
