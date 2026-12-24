import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { date } from '../lib/format';
import ThemeButton from './ThemeButton';

export interface SharedProps {
    [key: string]: unknown;
    siteName?: string;
    /** The day of the last check of the Chamber's data, which error pages may not have. */
    verifiedOn?: string | null;
}

const LINKS = [
    { href: '/', label: 'Início' },
    { href: '/ranking', label: 'Ranking' },
];

export default function Layout({ children }: { children: ReactNode }) {
    const { props, url } = usePage<SharedProps>();
    const name = props.siteName ?? 'Cota Aberta';
    const path = url.split('?')[0];

    return (
        <div className="flex min-h-screen flex-col">
            <header className="border-b border-line">
                <div className="wrap flex items-center justify-between gap-2 py-2 max-wide:pr-2.5">
                    <Link
                        href="/"
                        className="flex min-h-11 items-center text-[19px] font-extrabold tracking-tight whitespace-nowrap"
                    >
                        {name}
                    </Link>
                    <nav aria-label="Principal" className="ml-auto flex gap-3 wide:gap-7">
                        {LINKS.map(({ href, label }) => (
                            <Link
                                key={href}
                                href={href}
                                aria-current={path === href ? 'page' : undefined}
                                className="flex min-h-11 items-center font-semibold aria-[current]:underline aria-[current]:decoration-2 aria-[current]:underline-offset-4 max-[359px]:text-sm"
                            >
                                {label}
                            </Link>
                        ))}
                    </nav>
                    <ThemeButton />
                </div>
            </header>
            <main className="flex-1">{children}</main>
            <footer className="on-inverse bg-inv text-oninv">
                <div className="wrap flex flex-col gap-3 pt-7 pb-8 text-[15px]">
                    <h2 className="text-lg font-extrabold">De onde vêm os dados</h2>
                    <p>
                        Dados Abertos da Câmara dos Deputados
                        {props.verifiedOn ? `, verificados em ${date(props.verifiedOn)}` : ''}.
                    </p>
                    <p>Mostramos só a cota parlamentar. Salário, verba de gabinete e emendas não entram na conta.</p>
                    <p className="text-[13px] text-fmut">
                        Site gratuito, sem anúncios. Não é um canal oficial da Câmara.
                    </p>
                </div>
            </footer>
        </div>
    );
}
