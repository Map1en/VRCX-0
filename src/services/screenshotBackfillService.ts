import type { ScreenshotBackfillProgress } from '@/platform/tauri/bindings';

type ScreenshotBackfillProgressListener = (
    progress: ScreenshotBackfillProgress
) => void;

const listeners = new Set<ScreenshotBackfillProgressListener>();

export function handleScreenshotBackfillProgressEvent(
    progress: ScreenshotBackfillProgress
): void {
    for (const listener of listeners) {
        listener(progress);
    }
}

export function subscribeScreenshotBackfillProgress(
    listener: ScreenshotBackfillProgressListener
): () => void {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
}
