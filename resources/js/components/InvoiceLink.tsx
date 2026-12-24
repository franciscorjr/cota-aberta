import ExternalLink from './ExternalLink';
import { date, money } from '../lib/format';

interface Props {
    url: string | null;
    supplier: string;
    issuedOn: string | null;
    usedCents: number;
}

/** The document of an expense. A list of links says nothing by itself, so each one names its expense. */
export default function InvoiceLink({ url, supplier, issuedOn, usedCents }: Props) {
    if (!url) {
        return <div className="flex min-h-11 items-center text-sm text-tx3">Sem nota publicada</div>;
    }
    const expense = [
        supplier || 'fornecedor não informado',
        issuedOn ? date(issuedOn) : 'sem data',
        money(usedCents),
    ].join(', ');

    return (
        <ExternalLink href={url} className="inline-flex min-h-11 items-center text-sm font-semibold">
            Ver nota na Câmara<span className="sr-only">: {expense}</span>
        </ExternalLink>
    );
}
