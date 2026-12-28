import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { date } from '../lib/format';
import Logo from './Logo';
import Menu from './Menu';
import ThemeButton from './ThemeButton';

export interface SharedProps {
    [key: string]: unknown;
    siteName?: string;
    /** Who answers for the site, once it is in the settings. */
    owner?: string | null;
    /** Whether the pages link to the questions. */
    asks?: boolean;
    /** Whether the pages link to how to connect an AI. */
    connects?: boolean;
    /** Why the newest months aren't in the site, while their base quota isn't known. */
    withheld?: string | null;
    /** The day of the last check of the Chamber's data, which error pages may not have. */
    verifiedOn?: string | null;
}

interface Props {
    children: ReactNode;
    /** What the footer says only in this page. */
    note?: string;
}

export default function Layout({ children, note }: Props) {
    const { props, url } = usePage<SharedProps>();
    // An error page may not have the name, but the link needs one...
    const name = props.siteName ?? 'Início';
    const path = url.split('?')[0];

    return (
        <div className="flex min-h-screen flex-col">
            <a href="#conteudo" className="skip-link">
                Pular para o conteúdo
            </a>
            <header className="relative border-b border-line">
                <div className="wrap flex flex-wrap items-center justify-between gap-x-2 py-2 max-wide:gap-x-1.5 max-wide:pr-2.5">
                    {/* As narrow as its longest word, so that a long name takes two lines before the menu leaves its side. */}
                    <div className="w-min grow">
                        <Link
                            href="/"
                            className="inline-flex min-h-11 items-center gap-2 align-top text-[1.1875rem] leading-[1.15] font-extrabold tracking-tight"
                        >
                            <Logo />
                            {name}
                        </Link>
                    </div>
                    <Menu path={path} asks={props.asks === true} />
                    <ThemeButton />
                </div>
            </header>
            <main id="conteudo" tabIndex={-1} className="flex-1 outline-none">
                {children}
            </main>
            <footer className="on-inverse bg-inv text-oninv">
                <div className="wrap flex flex-col gap-3 pt-7 pb-8 text-[0.9375rem]">
                    <h2 className="text-lg font-extrabold">De onde vêm os dados</h2>
                    <p>
                        Dados Abertos da Câmara dos Deputados
                        {props.verifiedOn ? `, verificados em ${date(props.verifiedOn)}` : ''}.
                    </p>
                    {props.withheld && <p>{props.withheld}</p>}
                    <p>Mostramos só a cota parlamentar. Salário, verba de gabinete e emendas não entram na conta.</p>
                    {note && <p>{note}</p>}
                    <ul className="flex flex-wrap gap-x-6 font-bold">
                        <li>
                            <Link href="/metodologia" className="inline-flex min-h-11 items-center">
                                Ler a metodologia
                            </Link>
                        </li>
                        <li>
                            <Link href="/metodologia#correcao" className="inline-flex min-h-11 items-center">
                                Pedir uma correção
                            </Link>
                        </li>
                        {props.connects && (
                            <li>
                                <Link href="/conectar-ia" className="inline-flex min-h-11 items-center">
                                    Conectar uma IA
                                </Link>
                            </li>
                        )}
                    </ul>
                    {props.owner && <p className="break-words">Responsável: {props.owner}</p>}
                    <p className="text-[0.8125rem] text-fmut">
                        Site gratuito, sem anúncios. Não é um canal oficial da Câmara.
                    </p>
                </div>
            </footer>
        </div>
    );
}
