import { date, money } from '../lib/format';

export interface Expense {
    kind: string;
    supplier: string;
    document: string | null;
    year: number;
    month: number;
    issuedOn: string | null;
    usedCents: number;
    invoiceUrl: string | null;
    isPartial: boolean;
}

/** The document of a supplier. The Chamber gives made-up ones to those without a CNPJ. */
export function documentText(document: string | null): string {
    if (document === null) {
        return 'Sem CNPJ informado';
    }

    return `${document.includes('*') ? 'CPF' : 'CNPJ'} ${document}`;
}

export default function ExpenseRow({ expense, showPartial = false }: { expense: Expense; showPartial?: boolean }) {
    const { kind, supplier, usedCents, invoiceUrl, issuedOn } = expense;

    return (
        <li className="flex justify-between gap-3 border-b border-line pt-3.5 pb-1.5">
            <div className="min-w-0">
                <div className="font-semibold">{kind}</div>
                <div className="text-sm break-words text-tx2">{supplier || 'Fornecedor não informado'}</div>
                <div className="text-sm text-tx3">{documentText(expense.document)}</div>
                <div className="text-sm text-tx3">{issuedOn ? date(issuedOn) : 'Sem data'}</div>
                {showPartial && expense.isPartial && <div className="text-sm text-tx2">Mês parcial</div>}
                {usedCents < 0 && <div className="text-sm text-tx2">Crédito ou estorno, reduz o total</div>}
                {invoiceUrl ? (
                    <a
                        href={invoiceUrl}
                        rel="noreferrer"
                        className="inline-flex min-h-11 items-center text-sm font-semibold"
                    >
                        Ver nota na Câmara
                    </a>
                ) : (
                    <div className="flex min-h-11 items-center text-sm text-tx3">Sem nota publicada</div>
                )}
            </div>
            <div className="font-bold whitespace-nowrap">{money(usedCents)}</div>
        </li>
    );
}
