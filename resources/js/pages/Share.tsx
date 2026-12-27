import { Link } from '@inertiajs/react';

import CopyLink from '../components/CopyLink';
import ExternalLink from '../components/ExternalLink';
import Layout from '../components/Layout';
import PeriodPicker from '../components/PeriodPicker';
import ShareCard, { type SharedCard } from '../components/ShareCard';
import type { PeriodChoices } from '../lib/types';

interface Props {
    name: string;
    profileUrl: string;
    period: PeriodChoices;
    card: SharedCard | null;
    reason: 'unsettled' | 'adjustments' | 'absent' | 'credits' | null;
    link: string;
}

const REASON_TEXT = {
    unsettled: 'Não há cartão para este período, porque ainda não há mês consolidado.',
    adjustments: 'Não há cartão para este período, porque só há acertos de períodos anteriores.',
    absent: 'Não há cartão para este período, porque não houve exercício do cargo.',
    credits: 'Não há cartão para este período, porque os créditos foram maiores que as despesas.',
};

function Card({ card }: { card: SharedCard }) {
    return (
        <img
            key={card.imageUrl}
            src={card.imageUrl}
            alt={card.alternativeText}
            width={card.width}
            height={card.height}
            className="h-auto w-full rounded-lg border border-line"
        />
    );
}

export default function Share({ name, profileUrl, period, card, reason, link }: Props) {
    return (
        <Layout>
            <div className="wrap pt-4 pb-10 wide:pt-6 wide:pb-14">
                <Link href={profileUrl} className="inline-flex min-h-11 items-center font-bold">
                    Voltar ao perfil
                </Link>
                <h1 className="mt-1 text-[1.6875rem] leading-tight font-extrabold tracking-tight wide:text-4xl">
                    Compartilhar
                </h1>
                <p className="mt-1 mb-5 font-semibold break-words">{name}</p>
                <div className="wide:w-100">
                    <PeriodPicker period={period} />
                </div>
                <div className="mt-6 grid gap-6 wide:grid-cols-[27.5rem_minmax(0,1fr)] wide:items-start wide:gap-14">
                    {card ? <Card card={card} /> : reason && <p>{REASON_TEXT[reason]}</p>}
                    <div className="flex min-w-0 flex-col gap-3 wide:max-w-[26.25rem]">
                        {card && (
                            <>
                                <p className="mb-2 text-tx2">
                                    O cartão leva sempre o período, a fonte e a data, para continuar claro fora do site.
                                </p>
                                <ShareCard key={card.imageUrl} card={card} link={link} />
                                <ExternalLink href={card.whatsappUrl} className="button-link">
                                    Enviar pelo WhatsApp
                                </ExternalLink>
                                <a href={card.imageUrl} download={card.fileName} className="button-link">
                                    Salvar imagem
                                </a>
                            </>
                        )}
                        <CopyLink
                            key={link}
                            url={link}
                            label="Copiar link"
                            fieldLabel="Endereço do perfil"
                            isMain={!card}
                        />
                    </div>
                </div>
            </div>
        </Layout>
    );
}
