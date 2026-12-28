import { usePage } from '@inertiajs/react';

import CopyLink from '../components/CopyLink';
import ExternalLink from '../components/ExternalLink';
import Layout, { type SharedProps } from '../components/Layout';

interface Props {
    /** Of the MCP server. */
    address: string;
}

const GUIDE = 'https://claude.com/docs/connectors/custom/add-unlisted';

const EXAMPLES = [
    'Quanto o deputado em quem votei já usou da cota neste mandato?',
    'No meu estado, quem mais usou e quem menos usou a cota no ano passado?',
    'Com o que os deputados mais usaram a cota neste mandato?',
];

export default function Connection({ address }: Props) {
    const { siteName = 'O site' } = usePage<SharedProps>().props;

    return (
        <Layout>
            <div className="wrap py-6 wide:grid wide:grid-cols-[25rem_minmax(0,1fr)] wide:items-start wide:gap-16 wide:pt-9 wide:pb-14">
                <div className="flex min-w-0 flex-col gap-5">
                    <div>
                        <h1 className="text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                            Conectar uma IA
                        </h1>
                        <p className="mt-2 text-tx2">
                            Pergunte sobre a cota no assistente de IA que você já usa. Ele consulta os dados deste site
                            e responde na sua conversa.
                        </p>
                    </div>
                    <div className="bg-tint px-5 py-5 max-wide:-mx-5 wide:rounded-lg wide:p-7">
                        <CopyLink
                            url={address}
                            label="Copiar endereço"
                            fieldLabel="Endereço para conectar"
                            copiedText="Endereço copiado."
                            isAddressVisible
                        />
                        <p className="mt-3">Sem cadastro e sem senha.</p>
                    </div>
                </div>
                <div className="flex min-w-0 flex-col gap-7 max-wide:mt-7 wide:[&_:is(p,li)]:max-w-124">
                    <section>
                        <h2 className="section-title mb-3">No Claude</h2>
                        <p>Adicione um conector personalizado e cole o endereço.</p>
                        <p>
                            <ExternalLink href={GUIDE} className="inline-flex min-h-11 items-center font-bold">
                                Ver o passo a passo, em inglês
                            </ExternalLink>
                        </p>
                    </section>
                    <section className="border-t border-line pt-7">
                        <h2 className="section-title mb-3">Em outros programas</h2>
                        <p>Funciona em programas que aceitam servidores MCP remotos.</p>
                    </section>
                    <section className="border-t border-line pt-7">
                        <h2 className="section-title mb-3">O que perguntar</h2>
                        <ul className="flex list-disc flex-col gap-1.5 pl-5">
                            {EXAMPLES.map((example) => (
                                <li key={example}>{example}</li>
                            ))}
                        </ul>
                    </section>
                    <section className="border-t border-line pt-7">
                        <h2 className="section-title mb-3">Antes de usar a resposta</h2>
                        <div className="flex flex-col gap-3">
                            <p>
                                <strong>A resposta pode ter erros.</strong> Quem escreve é a sua IA. Confira os números
                                no link que ela traz.
                            </p>
                            <p>
                                <strong>Não recebemos a sua conversa.</strong> O {siteName} recebe só as consultas que a
                                sua IA faz, como um nome ou um período.
                            </p>
                        </div>
                    </section>
                </div>
            </div>
        </Layout>
    );
}
