import { Link } from '@inertiajs/react';

import Layout from '../components/Layout';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const MESSAGES: Record<number, string> = {
    404: 'Página não encontrada',
    503: 'Os dados ainda não foram carregados',
};

export default function Error({ error }: Props) {
    return (
        <Layout>
            <div className="wrap py-12 wide:py-20">
                <p className="font-semibold text-tx3">Erro {error.status}</p>
                <h1 className="mt-1 text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                    {MESSAGES[error.status] ?? 'Não foi possível abrir a página'}
                </h1>
                <p className="mt-5">
                    <Link href="/">Voltar ao início</Link>
                </p>
            </div>
        </Layout>
    );
}
