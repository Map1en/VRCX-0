import { useEffect, useState } from 'react';

import { convertFileSrc } from '@/platform/tauri/assets';
import { commands } from '@/platform/tauri/bindings';
import { createConcurrencyLimiter } from '@/shared/utils/concurrency';

const prepared = new Map<string, Promise<string>>();
const oneAtATime = createConcurrencyLimiter(1);

export function recapPhotoUrl(path: string): Promise<string> {
    const existing = prepared.get(path);
    if (existing) {
        return existing;
    }
    const next = oneAtATime(() => commands.appAnnualRecapPhoto(path)).then(
        (file) => convertFileSrc(file, 'vrcx-0-thumb')
    );
    prepared.set(path, next);
    next.catch(() => {
        prepared.delete(path);
    });
    return next;
}

export function useRecapPhotoUrls(
    paths: string[],
    known: ReadonlyMap<string, string> = new Map()
): ReadonlyMap<string, string> {
    const [urls, setUrls] = useState<ReadonlyMap<string, string>>(known);
    const key = paths.join('\n');
    useEffect(() => {
        if (!key) {
            return undefined;
        }
        let active = true;
        for (const path of key.split('\n')) {
            recapPhotoUrl(path)
                .then((url) => {
                    if (active) {
                        setUrls((previous) =>
                            previous.get(path) === url
                                ? previous
                                : new Map(previous).set(path, url)
                        );
                    }
                })
                .catch(() => {});
        }
        return () => {
            active = false;
        };
    }, [key]);
    return urls;
}
