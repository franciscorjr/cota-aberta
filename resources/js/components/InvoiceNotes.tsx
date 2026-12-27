interface Props {
    expenses: { kind: string; invoiceUrl: string | null; isWithheld: boolean }[];
}

/** Explains once, at the end of a list, why expenses have no invoice and what an acronym means. */
export default function InvoiceNotes({ expenses }: Props) {
    const notes = [
        expenses.some(({ isWithheld }) => isWithheld)
            ? 'A Câmara não publica o arquivo da nota de telefonia, do auxílio-moradia nem da maioria das passagens aéreas. Isso vale para todos os deputados.'
            : expenses.some(({ invoiceUrl }) => !invoiceUrl) &&
              'Sem nota: a Câmara não publicou o arquivo dessa despesa.',
        expenses.some(({ kind }) => kind.includes('SIGEPA')) &&
            'SIGEPA é o Sistema de Gestão de Passagens Aéreas, da Câmara.',
    ].filter((note) => note !== false);

    return notes.map((note) => (
        <p key={note} className="mt-3 text-sm text-tx2">
            {note}
        </p>
    ));
}
