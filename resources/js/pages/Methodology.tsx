import type { ReactNode } from 'react';

import Explanation from '../components/Explanation';
import Layout from '../components/Layout';
import { integer, money, monthName, percent } from '../lib/format';
import { OVER_QUOTA } from '../lib/texts';
import type { Month } from '../lib/types';

interface Example {
    ofState: string;
    year: number;
    months: number;
    monthlyCents: number;
    usedCents: number;
    baseQuotaCents: number;
    /** In tenths of a percentage point. */
    share: number;
}

interface QuotaTable {
    columns: { since: Month; until: Month | null }[];
    states: { name: string; cents: (number | null)[] }[];
}

interface Props {
    settledAfterDays: number;
    minExerciseDays: number;
    example: Example | null;
    quotas: QuotaTable;
    contact: { email: string; owner: string | null } | null;
}

const SECTIONS = [
    ['conta', 'A conta principal'],
    ['numeros', 'O que cada número significa'],
    ['ranking', 'Quem entra no ranking'],
    ['casos', 'Casos especiais'],
    ['cota-base', 'Cota-base de cada estado'],
    ['limites', 'O que não fazemos'],
    ['privacidade', 'Privacidade'],
    ['correcao', 'Achou um erro?'],
    ['fontes', 'Fontes oficiais'],
    ['historico', 'Histórico'],
] as const;

type SectionId = (typeof SECTIONS)[number][0];

const LIMITS = [
    'Não damos nota a deputados nem avaliamos o mandato.',
    'Não dizemos se uma despesa é legal ou ilegal.',
    'Não estimamos valores que faltam.',
    'Não mostramos CPF completo nem nomes de passageiros.',
    'Não incluímos salário, verba de gabinete nem emendas.',
];

const SOURCES = [
    ['Dados Abertos da Câmara', 'https://dadosabertos.camara.leg.br/swagger/api.html'],
    ['Entenda a Cota Parlamentar', 'https://www.camara.leg.br/cota-parlamentar/entenda-a-cota-parlamentar'],
    [
        'Ato da Mesa nº 43/2009',
        'https://www2.camara.leg.br/legin/int/atomes/2009/atodamesa-43-21-maio-2009-588364-normaatualizada-cd-mesa.html',
    ],
];

/** Every change of a rule or correction of an error of the site, from the newest to the oldest. */
const HISTORY = [['23/12/2026', 'primeira versão.']];

function Section({ id, children }: { id: SectionId; children: ReactNode }) {
    return (
        <section id={id} className="scroll-mt-6 border-line [&+&]:border-t [&+&]:pt-7">
            <h2 className="section-title mb-3">{SECTIONS.find(([other]) => other === id)?.[1]}</h2>
            {children}
        </section>
    );
}

function ExampleCard({ example }: { example: Example }) {
    const row = 'flex flex-wrap items-baseline justify-between gap-x-4';

    return (
        <div className="mt-4 rounded-lg bg-tint p-5">
            <dl className="flex flex-col gap-2.5">
                <div className={row}>
                    <dt>Total usado</dt>
                    <dd className="ml-auto font-bold whitespace-nowrap">{money(example.usedCents)}</dd>
                </div>
                <div className={row}>
                    <dt>Dividido pela cota-base</dt>
                    <dd className="ml-auto font-bold whitespace-nowrap">{money(example.baseQuotaCents)}</dd>
                </div>
                <div className={`${row} border-t border-tline pt-2.5`}>
                    <dt className="font-bold">Percentual</dt>
                    <dd className="text-[34px] leading-none font-extrabold tracking-tight text-ac">
                        {percent(example.share)}
                    </dd>
                </div>
            </dl>
            <p className="mt-3.5 text-sm text-tx2">
                Exemplo fictício: deputada {example.ofState} em {example.year}. A cota-base é de {example.months} meses
                de {money(example.monthlyCents)}.
            </p>
        </div>
    );
}

function Definitions({ settledAfterDays }: { settledAfterDays: number }) {
    const definitions = [
        [
            'Total usado',
            'Soma das despesas, sem os valores que a Câmara recusou e sem os créditos de passagens canceladas. Conta no mês informado pela Câmara.',
        ],
        [
            'Média por mês no cargo',
            'Total dividido pelos meses de exercício. Um mês incompleto conta só pelos dias no cargo.',
        ],
        ['Cota-base', 'Valor mensal oficial do estado, sem os adicionais que alguns cargos recebem.'],
        [
            'Dados consolidados',
            `O deputado tem ${settledAfterDays} dias para entregar as notas. Antes disso, o mês aparece como parcial e fica fora do ranking. Mesmo um mês consolidado pode mudar, se a Câmara corrigir seus registros.`,
        ],
    ];

    return (
        <dl className="flex flex-col gap-4">
            {definitions.map(([term, text]) => (
                <div key={term}>
                    <dt className="font-bold">{term}</dt>
                    <dd>{text}</dd>
                </div>
            ))}
        </dl>
    );
}

function SpecialCases() {
    return (
        <>
            <Explanation title="Cargo com adicional">
                Líderes, vice-líderes, presidentes de comissão permanente e alguns outros cargos podem ter cota maior.
                Os dados públicos não mostram, em todos os casos, quem recebeu o adicional. Por isso ele não entra na
                conta. O perfil lista os cargos, com as datas.
            </Explanation>
            <Explanation title="Uso acima de 100%">{OVER_QUOTA}</Explanation>
            <Explanation title="Suplentes e afastamentos">
                A cota-base é proporcional aos dias no cargo, contando o da entrada e o da saída. Licença sem convocação
                de suplente não reduz o valor.
            </Explanation>
            <Explanation title="Troca de deputado no mesmo dia">
                O dia conta para os dois. A Câmara dá a cota daquele dia a um só, mas os dados não dizem a qual. A
                diferença é de no máximo um dia por troca.
            </Explanation>
            <Explanation title="Suspensão do mandato">Os dias de suspensão não contam.</Explanation>
            <Explanation title="Troca de partido">
                O deputado aparece uma vez só. O filtro usa o partido do fim do período.
            </Explanation>
            <Explanation title="Mês com valor negativo">
                Ocorre quando os créditos superam as despesas do mês.
            </Explanation>
            <Explanation title="Lideranças partidárias">
                Têm despesas próprias, que não são atribuídas a nenhum deputado e ficam fora dos totais.
            </Explanation>
            <Explanation title="Acertos de mandatos anteriores">
                Lançamentos de quem não teve mandato na legislatura ficam fora dos totais.
            </Explanation>
            <Explanation title="Fornecedores">
                Os valores são somados pelo CNPJ, mesmo com nomes escritos de formas diferentes. Quando a Câmara não
                informa um CNPJ, a soma usa o nome.
            </Explanation>
        </>
    );
}

const shortMonth = ([year, month]: Month) => `${monthName(month).slice(0, 3)}/${year}`;

function columnLabel({ since, until }: QuotaTable['columns'][number], index: number): string {
    if (!until) {
        return `Desde ${shortMonth(since)}`;
    }

    return index === 0 ? `Até ${shortMonth(until)}` : `De ${shortMonth(since)} a ${shortMonth(until)}`;
}

function Quotas({ quotas }: { quotas: QuotaTable }) {
    return (
        <table className="w-full text-[15px]">
            <caption className="sr-only">Cota-base mensal de cada estado, em reais</caption>
            <thead>
                <tr className="border-b-[1.5px] border-tx align-bottom">
                    <th scope="col" className="py-2 pr-2 text-left">
                        Estado
                    </th>
                    {quotas.columns.map((column, index) => (
                        <th key={shortMonth(column.since)} scope="col" className="py-2 pl-2 text-right">
                            {columnLabel(column, index)} (R$)
                        </th>
                    ))}
                </tr>
            </thead>
            <tbody>
                {quotas.states.map(({ name, cents }) => (
                    <tr key={name} className="border-b border-line">
                        <th scope="row" className="py-2 pr-2 text-left font-medium">
                            {name}
                        </th>
                        {cents.map((amount, index) => (
                            <td key={index} className="py-2 pl-2 text-right whitespace-nowrap tabular-nums">
                                {amount === null ? 'Sem valor' : money(amount).slice(3)}
                            </td>
                        ))}
                    </tr>
                ))}
            </tbody>
        </table>
    );
}

function Contact({ contact }: { contact: Props['contact'] }) {
    return (
        <div className="mt-4 rounded-lg bg-tint p-5">
            {contact ? (
                <>
                    {contact.owner && <p className="font-bold">{contact.owner}</p>}
                    <p>
                        <a
                            href={`mailto:${contact.email}`}
                            className="inline-flex min-h-11 items-center font-bold break-all"
                        >
                            {contact.email}
                        </a>
                    </p>
                    <p>Comparamos com a fonte oficial em até 5 dias úteis.</p>
                </>
            ) : (
                <p>Contato a definir.</p>
            )}
        </div>
    );
}

export default function Methodology(props: Props) {
    const { example, quotas, minExerciseDays } = props;

    return (
        <Layout>
            <div className="wrap py-6 wide:grid wide:grid-cols-[230px_minmax(0,740px)] wide:items-start wide:gap-16 wide:pt-9 wide:pb-14">
                <nav aria-labelledby="indice" className="sticky top-6 max-wide:hidden">
                    <p id="indice" className="mb-1.5 font-bold">
                        Nesta página
                    </p>
                    <ul>
                        {SECTIONS.map(([id, title]) => (
                            <li key={id}>
                                <a href={`#${id}`} className="flex min-h-10 items-center text-[15px]">
                                    {title}
                                </a>
                            </li>
                        ))}
                    </ul>
                </nav>
                <div className="flex min-w-0 flex-col gap-7">
                    <div>
                        <h1 className="text-[27px] leading-tight font-extrabold tracking-tight wide:text-4xl">
                            Como fazemos as contas
                        </h1>
                        <p className="mt-2 text-tx2">
                            Usamos só dados oficiais da Câmara e a mesma regra para todos os deputados. Aqui você
                            confere cada passo.
                        </p>
                    </div>
                    <Section id="conta">
                        <p>O percentual mostra quanto o deputado usou da cota-base do seu estado.</p>
                        {example && <ExampleCard example={example} />}
                    </Section>
                    <Section id="numeros">
                        <Definitions settledAfterDays={props.settledAfterDays} />
                    </Section>
                    <Section id="ranking">
                        <p>
                            Deputados com pelo menos {minExerciseDays} dias no cargo, contando só meses consolidados.
                            Quem não usou a cota entra com 0%. Valores iguais recebem a mesma posição.
                        </p>
                        <p className="mt-3">
                            Não há ranking por mês, porque a sobra de um mês pode ser usada nos seguintes do mesmo ano.
                            Também não há ranking de partidos.
                        </p>
                    </Section>
                    <Section id="casos">
                        <SpecialCases />
                    </Section>
                    <Section id="cota-base">
                        <p className="mb-3">
                            O valor muda porque considera o preço das passagens até Brasília. Um reajuste não altera os
                            meses anteriores.
                        </p>
                        <details>
                            <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                                Ver os {integer(quotas.states.length)} estados
                            </summary>
                            <Quotas quotas={quotas} />
                        </details>
                        <p className="mt-3 text-sm text-tx2">
                            O início em março de 2026 foi deduzido dos tetos publicados pela Câmara.
                        </p>
                    </Section>
                    <Section id="limites">
                        <ul className="flex list-disc flex-col gap-1.5 pl-5">
                            {LIMITS.map((text) => (
                                <li key={text}>{text}</li>
                            ))}
                        </ul>
                    </Section>
                    <Section id="privacidade">
                        <p>
                            O site não tem cadastro, anúncios nem ferramentas de estatística. O tema escolhido fica só
                            no seu navegador. A hospedagem pode usar cookies técnicos de segurança, chamados{' '}
                            <code>__cf_bm</code> e <code>_cfuvid</code>. As fotos são carregadas do site da Câmara.
                        </p>
                    </Section>
                    <Section id="correcao">
                        <p>
                            Qualquer pessoa, inclusive o deputado citado, pode pedir uma correção. Se o erro for nosso,
                            corrigimos e registramos a mudança. Se o dado estiver igual ao da Câmara, mantemos o valor e
                            indicamos quem pode corrigir.
                        </p>
                        <Contact contact={props.contact} />
                    </Section>
                    <Section id="fontes">
                        <ul>
                            {SOURCES.map(([title, url]) => (
                                <li key={url}>
                                    <a
                                        href={url}
                                        rel="noreferrer"
                                        className="inline-flex min-h-11 items-center font-bold"
                                    >
                                        {title}
                                    </a>
                                </li>
                            ))}
                        </ul>
                    </Section>
                    <Section id="historico">
                        <ul>
                            {HISTORY.map(([day, reason]) => (
                                <li key={day}>
                                    <strong>{day}:</strong> {reason}
                                </li>
                            ))}
                        </ul>
                    </Section>
                </div>
            </div>
        </Layout>
    );
}
