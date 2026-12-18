import { noteLongAnimationFrame } from '@/platform/tauri/mainThreadBlocking';
import { useDialogStore } from '@/state/dialogStore';

import { recordTelemetryEvent } from './telemetryEvent';
import { navigatedTelemetryRoute } from './telemetryPageReach';

const LONG_FRAME_MS = 200;
const TELEMETRY_DIALOGS = new Set(['user', 'world', 'group', 'avatar']);

type LongFrameTiming = {
    durationMs: number;
    scriptMs: number;
};

type LongAnimationFrameEntry = PerformanceEntry & {
    scripts?: readonly { duration: number }[];
};

export function recordLongFrames(frames: readonly LongFrameTiming[]): void {
    const route = navigatedTelemetryRoute();
    if (!route || document.visibilityState !== 'visible') {
        return;
    }
    const kind = useDialogStore.getState().activeDialog?.kind;
    const dialog = kind && TELEMETRY_DIALOGS.has(kind) ? kind : null;
    for (const { durationMs, scriptMs } of frames) {
        if (durationMs >= LONG_FRAME_MS) {
            const duration = Math.round(durationMs);
            recordTelemetryEvent({
                type: 'longFrame',
                route,
                dialog,
                duration_ms: duration,
                script_ms: Math.min(Math.round(scriptMs), duration)
            });
        }
    }
}

export function installLongFrameTelemetry(): void {
    if (
        !globalThis.PerformanceObserver?.supportedEntryTypes?.includes(
            'long-animation-frame'
        )
    ) {
        return;
    }
    new PerformanceObserver((list) => {
        const entries = list.getEntries() as LongAnimationFrameEntry[];
        for (const entry of entries) {
            noteLongAnimationFrame(entry.startTime, entry.duration);
        }
        recordLongFrames(
            entries.map((entry) => ({
                durationMs: entry.duration,
                scriptMs: (entry.scripts ?? []).reduce(
                    (total, script) => total + script.duration,
                    0
                )
            }))
        );
    }).observe({ type: 'long-animation-frame' });
}
