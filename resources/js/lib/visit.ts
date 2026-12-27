import { useCallback, useEffect, useRef, useState } from 'react';

export type VisitState = 'idle' | 'waiting' | 'slow' | 'failed';

/** Faster answers would only make the notice blink. */
const SLOW = 300;

/** Follows the visits of a field, so that it can tell when one is slow or fails. */
export function useVisit() {
    const [state, setState] = useState<VisitState>('idle');
    const newest = useRef(0);
    const timer = useRef<number | undefined>(undefined);
    useEffect(() => () => window.clearTimeout(timer.current), []);

    /** The callbacks of a new visit. An older one, which it interrupts, doesn't change the state anymore. */
    const follow = useCallback(() => {
        const visit = ++newest.current;
        const settle = (next: (state: VisitState) => VisitState) => {
            if (visit === newest.current) {
                window.clearTimeout(timer.current);
                setState(next);
            }
        };
        const fail = () => {
            settle(() => 'failed');

            // The page stays as it is, so Inertia has nothing to show or to throw...
            return false;
        };
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setState('slow'), SLOW);
        setState((previous) => (previous === 'slow' ? 'slow' : 'waiting'));

        return {
            onNetworkError: fail,
            onHttpException: fail,
            onFinish: () => settle((previous) => (previous === 'failed' ? 'failed' : 'idle')),
        };
    }, []);

    return { state, follow };
}
