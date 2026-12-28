import { Link } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { CategoryRows, type CategoryUse } from '../components/CategoryList';
import CopyLink from '../components/CopyLink';
import Layout from '../components/Layout';
import SearchField from '../components/SearchField';
import SearchResults, { type Results } from '../components/SearchResults';
import { integer, largeMoney, money, monthName } from '../lib/format';
import { NOT_A_JUDGEMENT } from '../lib/texts';
import type { Month } from '../lib/types';

interface Props {
    siteName: string;
    /** Whether the site answers questions. */
    asks: boolean;
    /** Where an AI asks about the data. Missing while the MCP server is off. */
    mcpAddress: string | null;
    search: string;
    results: Results | null;
    /** Missing until the first month is settled. */
    overview: { first: Month; last: Month; deputies: number; usedCents: number } | null;
    categories: CategoryUse[];
    quota: {
        lowestCents: number;
        lowestIn: string;
        highestCents: number;
        highestIn: string;
        until: Month | null;
    } | null;
}

const NO_FIELDS: [string, string][] = [];

const REASONS = [
    ['Vêm só da Câmara', 'Cada despesa mostra a origem e, quando existe, o link para a nota.'],
    ['A regra é igual para todos', 'O cálculo é público e não muda por partido ou deputado.'],
    ['Erros podem ser contestados', 'Qualquer pessoa pode pedir correção, e as mudanças ficam registradas.'],
];

const monthOf = ([year, month]: Month) => `${monthName(month)} de ${year}`;

export default function Home(props: Props) {
    const { siteName, asks, mcpAddress, search, results, overview, categories, quota } = props;
    const [text, setText] = useState(search);
    const answered = useRef<string | null>(null);

    return (
        <Layout>
            <section className="bg-tint">
                <div className="wrap pt-8 pb-7 wide:py-16">
                    <h1 className="max-w-[51.25rem] text-[2.125rem] leading-[1.08] font-extrabold tracking-[-0.035em] wide:text-[3.5rem]">
                        Veja como cada deputado federal usa a cota parlamentar
                    </h1>
                    <p className="mt-3 text-[1.0625rem]">Dados oficiais da Câmara, fáceis de entender e de conferir.</p>
                    <div className="mt-6 max-w-[40rem]">
                        <SearchField
                            action="/"
                            field="busca"
                            label="Busque por nome, estado ou partido"
                            value={search}
                            otherFields={NO_FIELDS}
                            text={text}
                            onChange={setText}
                            answered={answered}
                            large
                        />
                        <SearchResults results={results} />
                        {asks && (
                            <Link
                                href="/perguntar"
                                className="mt-3.5 inline-flex min-h-12 items-center gap-2.5 font-bold"
                            >
                                <svg
                                    className="flex-none"
                                    aria-hidden="true"
                                    width="20"
                                    height="20"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="2"
                                    strokeLinejoin="round"
                                >
                                    <path d="M4 5h16v11H10l-4 4v-4H4z" />
                                </svg>
                                Ou faça uma pergunta
                            </Link>
                        )}
                    </div>
                </div>
            </section>
            <div className="wrap max-wide:pt-8">
                <div className="grid grid-cols-1 gap-7 max-wide:pb-8 wide:grid-cols-2 wide:grid-rows-[auto_auto_1fr] wide:items-start wide:gap-x-20 wide:gap-y-11 wide:pt-14">
                    <section>
                        <h2 className="section-title">Veja o ranking</h2>
                        <p className="mt-1.5 mb-4 text-tx2">
                            Compare quanto cada deputado usou da cota-base do seu estado.
                        </p>
                        <div className="grid grid-cols-[repeat(auto-fit,minmax(7.5rem,1fr))] gap-2.5">
                            <Link href="/ranking" className="button-link min-h-14">
                                Maior uso
                            </Link>
                            <Link href="/ranking?sentido=menor" className="button-link min-h-14">
                                Menor uso
                            </Link>
                        </div>
                        <Link href="/comparar" className="button-link mt-2.5 min-h-14">
                            Comparar deputados
                        </Link>
                        <p className="mt-3.5 text-sm text-tx2">{NOT_A_JUDGEMENT}</p>
                    </section>
                    <section className="section-line">
                        <h2 className="section-title">O que é a cota parlamentar?</h2>
                        <p className="mt-2.5">
                            É o valor que cada deputado pode usar por mês em despesas do mandato, como passagens,
                            escritório e combustível.
                        </p>
                        {quota && (
                            <p className="mt-2.5">
                                O valor muda conforme o estado, porque as passagens até Brasília têm preços diferentes.{' '}
                                {quota.until ? `Até ${monthOf(quota.until)}, ia` : 'Hoje vai'} de{' '}
                                <strong className="whitespace-nowrap">{money(quota.lowestCents)}</strong>{' '}
                                {quota.lowestIn} a{' '}
                                <strong className="whitespace-nowrap">{money(quota.highestCents)}</strong>{' '}
                                {quota.highestIn}.
                            </p>
                        )}
                        <p className="mt-2.5">
                            Salário, verba de gabinete e emendas são outros recursos e não aparecem aqui.
                        </p>
                    </section>
                    <section className="section-line">
                        <h2 className="section-title">Por que Linceu?</h2>
                        <p className="mt-2.5">
                            Na mitologia grega, Linceu era o vigia dos argonautas, famoso por enxergar o que ninguém
                            via. Aqui, a ideia é parecida: iluminar dados que já são públicos, para que qualquer pessoa
                            possa ver e conferir.
                        </p>
                    </section>
                    {overview && (
                        <section className="section-line wide:col-start-2 wide:row-span-3 wide:row-start-1">
                            <h2 className="section-title">Para onde foi a cota de todos os deputados</h2>
                            <p className="mt-2.5 mb-5">
                                De {monthOf(overview.first)} a {monthOf(overview.last)}, {integer(overview.deputies)}{' '}
                                deputados usaram <strong>{largeMoney(overview.usedCents)}</strong>.
                            </p>
                            <CategoryRows categories={categories} format={largeMoney} />
                            <p className="mt-4.5 text-sm text-tx3">
                                Só meses consolidados. Não inclui as lideranças partidárias.
                            </p>
                        </section>
                    )}
                    {mcpAddress && (
                        <section className="section-line wide:col-span-2 wide:grid wide:grid-cols-2 wide:items-start wide:gap-x-20 wide:border-t wide:border-line wide:pt-12">
                            <div>
                                <h2 className="section-title">Use no seu assistente de IA</h2>
                                <p className="mt-2.5">
                                    Já usa o Claude ou outro assistente que aceita servidores MCP? Conecte o {siteName}{' '}
                                    e pergunte sobre a cota por lá. É gratuito e sem cadastro.
                                </p>
                            </div>
                            <div className="min-w-0 max-wide:mt-5">
                                <CopyLink
                                    url={mcpAddress}
                                    label="Copiar endereço"
                                    fieldLabel="Endereço para conectar"
                                    copiedText="Endereço copiado."
                                    isMain={false}
                                    isAddressVisible
                                />
                                <Link
                                    href="/conectar-ia"
                                    className="mt-1.5 inline-flex min-h-11 items-center font-bold"
                                >
                                    Ver como conectar
                                </Link>
                            </div>
                        </section>
                    )}
                    <section className="section-line wide:col-span-2 wide:border-line wide:border-t wide:py-12">
                        <h2 className="section-title">Por que confiar nos números</h2>
                        <dl className="mt-1.5 wide:mt-5 wide:grid wide:grid-cols-3 wide:gap-16">
                            {REASONS.map(([title, text]) => (
                                <div key={title} className="border-b border-line py-3.5 wide:border-0 wide:py-0">
                                    <dt className="font-bold">{title}</dt>
                                    <dd className="text-tx2">{text}</dd>
                                </div>
                            ))}
                        </dl>
                        <Link href="/metodologia" className="button-link mt-5 wide:mt-8 wide:max-w-80">
                            Ler a metodologia
                        </Link>
                    </section>
                </div>
            </div>
        </Layout>
    );
}
