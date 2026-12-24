import { Link } from '@inertiajs/react';

import Layout from '../components/Layout';

interface Props {
    siteName: string;
}

export default function Home({ siteName }: Props) {
    return (
        <Layout>
            <div className="wrap py-10 wide:py-16">
                <h1 className="text-[32px] leading-tight font-extrabold tracking-tight wide:text-[44px]">{siteName}</h1>
                <p className="mt-3 max-w-[34em] text-lg text-tx2">
                    Veja quanto cada deputado federal usou da cota parlamentar, com dados oficiais da Câmara.
                </p>
                <div className="mt-7 grid max-w-[460px] grid-cols-2 gap-2.5">
                    <Link href="/ranking" className="button-link">
                        Maior uso
                    </Link>
                    <Link href="/ranking?sentido=menor" className="button-link">
                        Menor uso
                    </Link>
                </div>
            </div>
        </Layout>
    );
}
