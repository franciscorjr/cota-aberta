import { Link } from '@inertiajs/react';

export default function Home() {
    return (
        <main className="mx-auto max-w-2xl px-6 py-12">
            <h1 className="text-3xl font-bold">Cota Aberta</h1>
            <p className="mt-4">
                <Link href="/ranking?periodo=2025&sentido=maior" className="underline">
                    Ver o ranking
                </Link>
            </p>
        </main>
    );
}
