import { useEffect } from 'react';

import { useScreenshotShareStore } from '@/state/screenshotShareStore';

import { loadScreenshotShareTargets } from './screenshotShareService';

export function useScreenshotShareTargets() {
    const targets = useScreenshotShareStore((state) => state.targets);
    const loaded = useScreenshotShareStore((state) => state.loaded);

    useEffect(() => {
        if (!loaded) {
            loadScreenshotShareTargets().catch((error: unknown) => {
                console.warn('Screenshot share targets unavailable:', error);
            });
        }
    }, [loaded]);

    return targets;
}
