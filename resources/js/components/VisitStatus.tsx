import type { VisitState } from '../lib/visit';

const TEXT = {
    idle: '',
    waiting: '',
    slow: 'Buscando...',
    failed: 'Não foi possível carregar. Confira a conexão e tente de novo.',
};

/** It always exists, so that screen readers notice when its text changes. */
export default function VisitStatus({ state }: { state: VisitState }) {
    return (
        <p role="status" className="text-sm font-semibold not-empty:mt-1.5">
            {TEXT[state]}
        </p>
    );
}
