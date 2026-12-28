import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import Explanation from '../components/Explanation';
import ExternalLink from '../components/ExternalLink';
import Layout, { type SharedProps } from '../components/Layout';
import { integer, money, monthName, percent } from '../lib/format';
import { OVER_QUOTA } from '../lib/texts';
import type { Month } from '../lib/types';
import methodology from '../../methodology.json';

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
    /** Whether the site answers questions. */
    explainsQuestions: boolean;
    example: Example | null;
    quotas: QuotaTable;
    contact: { email: string; owner: string | null } | null;
}

interface Entry {
    topic?: string;
    term?: string;
    text: string;
    url?: string;
    /** Only shown while the site answers questions. */
    asks?: boolean;
}

/** The same file gives its texts to whoever asks for the rules through the MCP server. */
const SECTIONS: { id: string; title: string; asks?: boolean; entries: Entry[] }[] = methodology;

const entriesOf = (id: string) => SECTIONS.find((section) => section.id === id)?.entries ?? [];

function Section({ id, children }: { id: string; children: ReactNode }) {
    return (
        <section id={id} className="scroll-mt-6 border-line [&+&]:border-t [&+&]:pt-7">
            <h2 className="section-title mb-3">{SECTIONS.find((section) => section.id === id)?.title}</h2>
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
                    <dd className="text-[2.125rem] leading-none font-extrabold tracking-tight text-ac">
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

function Definitions({ entries, fill }: { entries: Entry[]; fill: (text: string) => string }) {
    return (
        <dl className="flex flex-col gap-4">
            {entries.map(({ term, text }) => (
                <div key={term}>
                    <dt className="font-bold">{term}</dt>
                    <dd>{fill(text)}</dd>
                </div>
            ))}
        </dl>
    );
}

/** Shows what is between backticks as code. */
function withCode(text: string): ReactNode[] {
    return text.split('`').map((part, index) => (index % 2 === 1 ? <code key={index}>{part}</code> : part));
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
        <table className="w-full text-[0.9375rem]">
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

/** Only an address to write to: the site has no form, so it never receives personal data. */
function Contact({ contact, siteName }: { contact: Props['contact']; siteName: string }) {
    if (!contact) {
        return <p className="mt-4 rounded-lg bg-tint p-5">Contato a definir.</p>;
    }

    return (
        <div className="mt-4 rounded-lg bg-tint p-5">
            {contact.owner && <p className="break-words">Responsável: {contact.owner}</p>}
            <p>
                <a
                    href={`mailto:${contact.email}?subject=${encodeURIComponent(`Correção no ${siteName}`)}`}
                    className="inline-flex min-h-11 items-center font-bold break-all"
                >
                    {contact.email}
                </a>
            </p>
            <p>Resposta em até 5 dias úteis.</p>
            <h3 className="mt-4 font-bold">O que enviar</h3>
            <ul className="mt-1.5 flex list-disc flex-col gap-1.5 pl-5">
                <li>O link da página.</li>
                <li>O que está errado.</li>
                <li>Se houver, o documento que mostra o valor certo.</li>
            </ul>
            <p className="mt-4">Não pedimos CPF nem documento pessoal para receber uma correção.</p>
        </div>
    );
}

export default function Methodology(props: Props) {
    const { example, quotas } = props;
    const { siteName = 'O site', withheld, connects } = usePage<SharedProps>().props;
    const fill = (text: string) =>
        text
            .replace('{siteName}', siteName)
            .replace('{settledAfterDays}', String(props.settledAfterDays))
            .replace('{minExerciseDays}', String(props.minExerciseDays))
            .replace('{overQuota}', OVER_QUOTA);
    const isShown = ({ asks = false }: { asks?: boolean }) => props.explainsQuestions || !asks;
    const paragraphs = (id: string) =>
        entriesOf(id)
            .filter(isShown)
            .map(({ text, url }) => (
                <p key={text} className="[&+&]:mt-3">
                    {url ? <ExternalLink href={url}>{text}</ExternalLink> : withCode(fill(text))}
                </p>
            ));
    const [quotaReason, quotaStart] = entriesOf('cota-base');

    return (
        <Layout>
            <div className="wrap py-6 wide:grid wide:grid-cols-[14.375rem_minmax(0,46.25rem)] wide:items-start wide:gap-16 wide:pt-9 wide:pb-14">
                <nav aria-labelledby="indice" className="sticky top-6 max-wide:hidden">
                    <p id="indice" className="mb-1.5 font-bold">
                        Nesta página
                    </p>
                    <ul>
                        {SECTIONS.filter(isShown).map(({ id, title }) => (
                            <li key={id}>
                                <a href={`#${id}`} className="flex min-h-10 items-center text-[0.9375rem]">
                                    {title}
                                </a>
                            </li>
                        ))}
                    </ul>
                </nav>
                <div className="flex min-w-0 flex-col gap-7 wide:[&_:is(p,dd,li)]:max-w-124 wide:[&_p.text-sm]:max-w-108">
                    <div>
                        <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                            Como fazemos as contas
                        </h1>
                        <p className="mt-2 text-tx2">
                            Usamos só dados oficiais da Câmara e a mesma regra para todos os deputados. Aqui você
                            confere cada passo.
                        </p>
                        {connects && (
                            <p className="mt-2 text-tx2">
                                Você também pode consultar estes dados no seu assistente de IA:{' '}
                                <Link href="/conectar-ia" className="font-bold">
                                    Conectar uma IA
                                </Link>
                                .
                            </p>
                        )}
                    </div>
                    <Section id="conta">
                        {paragraphs('conta')}
                        {example && <ExampleCard example={example} />}
                    </Section>
                    <Section id="numeros">
                        <Definitions entries={entriesOf('numeros')} fill={fill} />
                    </Section>
                    <Section id="ranking">{paragraphs('ranking')}</Section>
                    <Section id="casos">
                        {entriesOf('casos').map(({ term, text }) => (
                            <Explanation key={term} title={term ?? ''}>
                                {fill(text)}
                            </Explanation>
                        ))}
                    </Section>
                    <Section id="cota-base">
                        <p className="mb-3">{quotaReason.text}</p>
                        <details>
                            <summary className="flex min-h-11 items-center font-bold text-ac underline underline-offset-3">
                                Ver os {integer(quotas.states.length)} estados
                            </summary>
                            <Quotas quotas={quotas} />
                        </details>
                        <p className="mt-3 text-sm text-tx2">{quotaStart.text}</p>
                        {withheld && <p className="mt-3 rounded-lg bg-tint p-5">{withheld}</p>}
                    </Section>
                    <Section id="limites">
                        <ul className="flex list-disc flex-col gap-1.5 pl-5">
                            {entriesOf('limites').map(({ text }) => (
                                <li key={text}>{text}</li>
                            ))}
                        </ul>
                    </Section>
                    {props.explainsQuestions && <Section id="perguntas">{paragraphs('perguntas')}</Section>}
                    <Section id="nome">{paragraphs('nome')}</Section>
                    <Section id="privacidade">{paragraphs('privacidade')}</Section>
                    <Section id="correcao">
                        {paragraphs('correcao')}
                        <Contact contact={props.contact} siteName={siteName} />
                    </Section>
                    <Section id="fontes">
                        <ul>
                            {entriesOf('fontes').map(({ text, url = '' }) => (
                                <li key={url}>
                                    <ExternalLink href={url} className="inline-flex min-h-11 items-center font-bold">
                                        {text}
                                    </ExternalLink>
                                </li>
                            ))}
                        </ul>
                    </Section>
                    <Section id="historico">
                        <ul>
                            {entriesOf('historico').map(({ term, text }) => (
                                <li key={term}>
                                    <strong>{term}:</strong> {text}
                                </li>
                            ))}
                        </ul>
                    </Section>
                </div>
            </div>
        </Layout>
    );
}
