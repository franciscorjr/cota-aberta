import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';

import InvoiceLink from './InvoiceLink';
import { date, money } from '../lib/format';

export interface Expense {
    kind: string;
    supplier: string;
    supplierUrl: string | null;
    document: string | null;
    year: number;
    month: number;
    issuedOn: string | null;
    usedCents: number;
    invoiceUrl: string | null;
    /** Without an invoice because of its kind, as it happens to every deputy. */
    isWithheld: boolean;
    isPartial: boolean;
}

/** The document of a supplier. The Chamber gives made-up ones to those without a CNPJ. */
export function documentText(document: string | null): string {
    if (document === null) {
        return 'Sem CNPJ informado';
    }

    return `${document.includes('*') ? 'CPF' : 'CNPJ'} ${document}`;
}

/** The name of a supplier, which is a link only for the companies that have a page. */
export function SupplierName({ name, url }: { name: string; url: string | null }) {
    const text = name || 'Fornecedor não informado';

    return url ? (
        <Link href={url} className="tap">
            {text}
        </Link>
    ) : (
        text
    );
}

interface RowProps {
    supplier: string;
    issuedOn: string | null;
    usedCents: number;
    invoiceUrl: string | null;
    isPartial: boolean;
    children: ReactNode;
}

/** An amount with its invoice below it, next to what the list says about it. */
export function AmountRow({ supplier, issuedOn, usedCents, invoiceUrl, isPartial, children }: RowProps) {
    return (
        <li className="amount-row border-b border-line pt-3">
            <div className="pb-3">
                {children}
                {isPartial && <div className="text-sm text-tx2">Mês parcial</div>}
                {usedCents < 0 && <div className="text-sm text-tx2">Crédito ou estorno, reduz o total</div>}
            </div>
            <div className="flex flex-col items-end">
                <span className="font-bold whitespace-nowrap">{money(usedCents)}</span>
                <InvoiceLink url={invoiceUrl} supplier={supplier} issuedOn={issuedOn} usedCents={usedCents} />
            </div>
        </li>
    );
}

export default function ExpenseRow({ expense, showPartial = false }: { expense: Expense; showPartial?: boolean }) {
    const { kind, supplier, issuedOn } = expense;

    return (
        <AmountRow {...expense} isPartial={showPartial && expense.isPartial}>
            <div className="font-semibold">{kind}</div>
            <div className="text-sm break-words text-tx2">
                <SupplierName name={supplier} url={expense.supplierUrl} />
            </div>
            <div className="text-sm text-tx3">
                {documentText(expense.document)}, {issuedOn ? date(issuedOn) : 'sem data'}
            </div>
        </AmountRow>
    );
}
