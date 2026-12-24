import { Link } from '@inertiajs/react';

import Explanation from '../components/Explanation';
import Layout from '../components/Layout';
import Pagination from '../components/Pagination';
import PeriodPicker from '../components/PeriodPicker';
import RankingFilters, { type Filters } from '../components/RankingFilters';
import RankingList, { type Measure, type RankedDeputy } from '../components/RankingList';
import UnrankedList, { type Unranked } from '../components/UnrankedList';
import { integer, settledText } from '../lib/format';
import { NOT_A_JUDGEMENT, OVER_QUOTA } from '../lib/texts';
import type { Choice, PeriodChoices } from '../lib/types';

interface Props extends Filters {
    period: PeriodChoices;
    directions: Choice[];
    measure: Measure;
    expense: string | null;
    isScoped: boolean;
    compared: number;
    shown: number;
    page: number;
    pages: number;
    previousUrl: string | null;
    nextUrl: string | null;
    deputies: RankedDeputy[];
    /** Who the name matches, but was in office for too few days. */
    unranked: Unranked[];
    minExerciseDays: number;
}

function deputies(count: number): string {
    return `${integer(count)} ${count === 1 ? 'deputado' : 'deputados'}`;
}

export default function Ranking(props: Props) {
    const { period, directions, expense, isScoped, compared, shown } = props;
    const direction = directions.find((choice) => choice.selected)?.label;
    const kind = expense?.toLowerCase();
    const summary = isScoped
        ? `Mostrando ${integer(shown)} de ${deputies(compared)}. A posição é a do país inteiro.`
        : `${deputies(compared)} ${compared === 1 ? 'comparado' : 'comparados'}.`;

    return (
        <Layout>
            <div className="wrap grid gap-6 py-6 wide:grid-cols-[320px_minmax(0,1fr)] wide:items-start wide:gap-9 min-[1000px]:gap-14 wide:pt-8 wide:pb-14">
                <div className="flex min-w-0 flex-col gap-4 wide:gap-8">
                    <div className="flex flex-col gap-4">
                        <div>
                            <h1 className="text-[27px] leading-tight font-extrabold tracking-tight wide:text-4xl">
                                Ranking da cota parlamentar
                            </h1>
                            <p className="mt-2 text-tx2">
                                Compara quanto cada deputado usou. Não avalia a qualidade do mandato.
                            </p>
                            <p className="mt-3.5 rounded-md bg-soft px-3.5 py-3 text-[15px]">{OVER_QUOTA}</p>
                        </div>
                        <PeriodPicker period={period} />
                        <nav aria-label="Ordem" className="grid grid-cols-2 gap-2.5">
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
                            </p>
                            {kind && (
                                <p className="mt-1.5 text-sm text-tx2">
                                    Os valores são só os desse tipo de despesa. O percentual é esse valor dividido pela
                                    cota-base inteira.
                                </p>
                            )}
                        </div>
                        {props.deputies.length > 0 ? (
                            <RankingList deputies={props.deputies} measure={props.measure} expense={expense} />
                        ) : (
                            (compared > 0 || props.name) &&
                            props.unranked.length === 0 && (
                                <p className="mt-5 rounded-md bg-soft p-5">
                                    Nenhum deputado combina com esses filtros.
                                    {props.name && ' Confira o nome ou mude os outros filtros.'}
                                </p>
                            )
                        )}
                        <UnrankedList people={props.unranked} minDays={props.minExerciseDays} />
                        <Pagination {...props} headingId="resultado" />
                    </section>
                    <section className="section-line">
                        <h2 className="section-title mb-2">Como ler o ranking</h2>
                        <Explanation title="Por que usar o percentual?">
                            A cota é maior em estados mais distantes de Brasília, por causa das passagens. O percentual
                            compara cada deputado com o valor do próprio estado.
                        </Explanation>
                        <Explanation title="Como alguém passa de 100%?" id="acima-de-100">
                            Alguns cargos dão direito a um adicional, que não entra na cota-base. O gasto também pode
                            passar do teto, e o excedente é descontado da remuneração.
                        </Explanation>
                        <Explanation title="Quem fica fora?">
                            Quem ficou menos de {props.minExerciseDays} dias no cargo no período, contando só meses
                            consolidados. Essas pessoas têm perfil próprio, sem posição.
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
