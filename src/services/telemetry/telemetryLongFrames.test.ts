// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    recordTelemetryEvent: vi.fn(),
    navigatedTelemetryRoute: vi.fn(),
    activeDialog: null as { kind: string } | null
}));

vi.mock('./telemetryEvent', () => ({
    recordTelemetryEvent: mocks.recordTelemetryEvent
}));

vi.mock('./telemetryPageReach', () => ({
    navigatedTelemetryRoute: mocks.navigatedTelemetryRoute
}));

vi.mock('@/state/dialogStore', () => ({
    useDialogStore: {
        getState: () => ({ activeDialog: mocks.activeDialog })
    }
}));

import { recordLongFrames } from './telemetryLongFrames';

describe('recordLongFrames', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        mocks.activeDialog = null;
        mocks.navigatedTelemetryRoute.mockReturnValue('feed');
    });

    it('records only frames at or over 200ms on the current route', () => {
        recordLongFrames(
            [120, 199.6, 200, 812.4].map((durationMs) => ({
                durationMs,
                scriptMs: 0
            }))
        );

        expect(mocks.recordTelemetryEvent.mock.calls).toEqual([
            [
                {
                    type: 'longFrame',
                    route: 'feed',
                    dialog: null,
                    duration_ms: 200,
                    script_ms: 0
                }
            ],
            [
                {
                    type: 'longFrame',
                    route: 'feed',
                    dialog: null,
                    duration_ms: 812,
                    script_ms: 0
                }
            ]
        ]);
    });

    it('reports script time rounded and capped by the frame duration', () => {
        recordLongFrames([
            { durationMs: 640.4, scriptMs: 512.6 },
            { durationMs: 300, scriptMs: 340 }
        ]);

        expect(
            mocks.recordTelemetryEvent.mock.calls.map(([event]) => [
                event.duration_ms,
                event.script_ms
            ])
        ).toEqual([
            [640, 513],
            [300, 300]
        ]);
    });

    it('attributes frames to a tracked entity dialog and ignores other dialog kinds', () => {
        mocks.activeDialog = { kind: 'world' };
        recordLongFrames([{ durationMs: 300, scriptMs: 0 }]);
        mocks.activeDialog = { kind: 'notification' };
        recordLongFrames([{ durationMs: 300, scriptMs: 0 }]);

        expect(
            mocks.recordTelemetryEvent.mock.calls.map(([event]) => event.dialog)
        ).toEqual(['world', null]);
    });

    it('skips frames outside navigated routes', () => {
        mocks.navigatedTelemetryRoute.mockReturnValue(null);
        recordLongFrames([{ durationMs: 900, scriptMs: 0 }]);

        expect(mocks.recordTelemetryEvent).not.toHaveBeenCalled();
    });
});
