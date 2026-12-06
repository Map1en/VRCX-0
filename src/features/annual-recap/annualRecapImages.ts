import { useEffect, useState } from 'react';

const warmed = new Map<string, Promise<void>>();
const held = new Set<HTMLImageElement>();

function warmImage(url: string): Promise<void> {
    const existing = warmed.get(url);
    if (existing) {
        return existing;
    }
    const image = new Image();
    image.decoding = 'async';
    const settled = new Promise<void>((resolve) => {
        image.onload = () => {
            void image
                .decode()
                .catch(() => {})
                .finally(resolve);
        };
        image.onerror = () => {
            held.delete(image);
            warmed.delete(url);
            resolve();
        };
    });
    held.add(image);
    warmed.set(url, settled);
    image.src = url;
    return settled;
}

export function releaseWarmedImages(): void {
    warmed.clear();
    held.clear();
}

export function useImagesSettled(
    urls: readonly string[],
    sourcesKnown: boolean,
    { minMs, maxMs }: { minMs: number; maxMs: number }
): boolean {
    const [settled, setSettled] = useState<ReadonlySet<string>>(
        () => new Set()
    );
    const [minimumPassed, setMinimumPassed] = useState(minMs <= 0);
    const [timedOut, setTimedOut] = useState(false);
    useEffect(() => {
        const minimum = globalThis.setTimeout(() => {
            setMinimumPassed(true);
        }, minMs);
        const maximum = globalThis.setTimeout(() => {
            setTimedOut(true);
        }, maxMs);
        return () => {
            globalThis.clearTimeout(minimum);
            globalThis.clearTimeout(maximum);
        };
    }, [maxMs, minMs]);
    useEffect(() => {
        let active = true;
        for (const url of urls) {
            if (url) {
                void warmImage(url).then(() => {
                    if (active) {
                        setSettled((previous) =>
                            previous.has(url)
                                ? previous
                                : new Set(previous).add(url)
                        );
                    }
                });
            }
        }
        return () => {
            active = false;
        };
    }, [urls]);
    const pending = urls.some((url) => url && !settled.has(url));
    return timedOut || (minimumPassed && sourcesKnown && !pending);
}
