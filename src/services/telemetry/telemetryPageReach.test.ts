import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TelemetryClientEvent } from '@/platform/tauri/bindings';

afterEach(() => {
    vi.resetModules();
    vi.clearAllMocks();
});

function mockTelemetryQueue() {
    const queueTelemetryEvent = vi.fn((event: TelemetryClientEvent) => {
        void event;
    });
    vi.doMock('@/platform/tauri/telemetryQueue', () => ({
        queueTelemetryEvent
    }));
    return { queueTelemetryEvent };
}

describe('page reach telemetry', () => {
    it('normalizes dynamic and nested paths to canonical route slugs', async () => {
        mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');
        expect(mod.normalizeRouteKey('/feed')).toBe('feed');
        expect(mod.normalizeRouteKey('/login')).toBe('login');
        expect(mod.normalizeRouteKey('/dashboard/abc-123')).toBe('dashboard');
        expect(mod.normalizeRouteKey('/social/friend-log')).toBe('friend_log');
        expect(mod.normalizeRouteKey('/charts/mutual')).toBe('charts_mutual');
        expect(mod.normalizeRouteKey('/unknown-page')).toBeNull();
    });

    it('clears an overlay left open by a crashed page when the page starts', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        vi.stubGlobal('document', { addEventListener: vi.fn() });
        vi.useFakeTimers();
        const mod = await import('./telemetryPageReach');

        mod.installPageDwellTelemetry();

        expect(queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'overlayChange',
            overlay: null
        });
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('forwards recognized route visits to Rust telemetry', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');

        mod.recordRouteEnter('/game-log');
        mod.recordRouteEnter('/unknown-page');

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(1, {
            type: 'pageVisit',
            route: 'game_log',
            landing: true
        });
        expect(queueTelemetryEvent).toHaveBeenCalledTimes(1);
    });

    it('marks the first page after startup or login as the landing page', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');

        mod.recordRouteEnter('/');
        mod.recordRouteEnter('/feed');
        mod.recordRouteEnter('/game-log');
        mod.recordRouteEnter('/login');
        mod.recordRouteEnter('/activity');
        mod.recordRouteEnter('/feed');

        expect(queueTelemetryEvent.mock.calls.map(([event]) => event)).toEqual([
            { type: 'pageVisit', route: 'feed', landing: true },
            { type: 'pageVisit', route: 'game_log', landing: false },
            { type: 'pageVisit', route: 'login', landing: false },
            { type: 'pageVisit', route: 'feed', landing: false }
        ]);
    });

    it('exposes only pages the user navigated to after the landing page', async () => {
        mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');
        const navigated = (pathname: string) => {
            mod.recordRouteEnter(pathname);
            return mod.navigatedTelemetryRoute();
        };

        expect([
            navigated('/login'),
            navigated('/feed'),
            navigated('/game-log'),
            navigated('/unknown-page'),
            navigated('/login'),
            navigated('/friends-locations'),
            navigated('/feed')
        ]).toEqual([null, null, 'game_log', null, null, null, 'feed']);
    });

    it('reports visible dwell time only on navigated pages', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');
        let clock = 0;
        const now = vi
            .spyOn(performance, 'now')
            .mockImplementation(() => clock);
        const visit = (pathname: string, at: number) => {
            clock = at;
            mod.recordRouteEnter(pathname);
        };

        visit('/login', 0);
        visit('/feed', 5_000);
        visit('/game-log', 65_000);
        visit('/feed', 95_000);
        visit('/friends-locations', 95_500);
        visit('/login', 105_000);

        expect(
            queueTelemetryEvent.mock.calls
                .map(([event]) => event)
                .filter((event) => event.type === 'pageDwell')
        ).toEqual([
            { type: 'pageDwell', route: 'game_log', duration_ms: 30_000 },
            {
                type: 'pageDwell',
                route: 'friends_locations',
                duration_ms: 9_500
            }
        ]);
        now.mockRestore();
    });

    it('pauses dwell time while the window is hidden', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const listeners: Array<() => void> = [];
        const fakeDocument = {
            visibilityState: 'visible',
            addEventListener: (_type: string, listener: () => void) => {
                listeners.push(listener);
            }
        };
        vi.stubGlobal('document', fakeDocument);
        vi.useFakeTimers();
        const mod = await import('./telemetryPageReach');
        let clock = 0;
        const now = vi
            .spyOn(performance, 'now')
            .mockImplementation(() => clock);
        mod.installPageDwellTelemetry();
        mod.recordRouteEnter('/feed');
        mod.recordRouteEnter('/game-log');

        clock = 20_000;
        fakeDocument.visibilityState = 'hidden';
        listeners.forEach((listener) => listener());
        clock = 50_000;
        fakeDocument.visibilityState = 'visible';
        listeners.forEach((listener) => listener());
        clock = 60_000;
        vi.advanceTimersByTime(60_000);

        expect(
            queueTelemetryEvent.mock.calls
                .map(([event]) => event)
                .filter((event) => event.type === 'pageDwell')
        ).toEqual([
            { type: 'pageDwell', route: 'game_log', duration_ms: 20_000 },
            { type: 'pageDwell', route: 'game_log', duration_ms: 10_000 }
        ]);
        now.mockRestore();
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('forwards route errors only after a recognized current route', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');

        mod.recordRouteError('render_crash', new Error('ignored'));
        mod.recordRouteEnter('/game-log');
        mod.recordRouteError(
            'render_crash',
            new TypeError('failed for usr_123 at https://example.com')
        );

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(1, {
            type: 'pageVisit',
            route: 'game_log',
            landing: true
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'routeError',
            error_class: 'render_crash',
            name: 'TypeError',
            summary: 'failed for usr_123 at https://example.com'
        });
    });

    it('appends the top component stack frames without the page origin', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');

        mod.recordRouteEnter('/feed');
        mod.recordRouteError(
            'render_crash',
            new Error('Minified React error #185'),
            [
                '',
                '    at Qe (http://tauri.localhost/assets/FeedPage-ab12.js:1:48213)',
                '    at div',
                '    at http://tauri.localhost/assets/index-ff09.js:3:120',
                '    at Xy (http://tauri.localhost/assets/index-ff09.js?v=1:2:77)'
            ].join('\n')
        );
        mod.recordRouteError(
            'render_crash',
            new Error('Minified React error #185'),
            '\nQe@tauri://localhost/assets/FeedPage-ab12.js:1:48213\ndiv\n@tauri://localhost/assets/index-ff09.js:3:120'
        );

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'routeError',
            error_class: 'render_crash',
            name: 'Error',
            summary:
                'Minified React error #185 | stack: Qe@assets/FeedPage-ab12.js:1:48213 > ?@assets/index-ff09.js:3:120 > Xy@assets/index-ff09.js:2:77'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(3, {
            type: 'routeError',
            error_class: 'render_crash',
            name: 'Error',
            summary:
                'Minified React error #185 | stack: Qe@assets/FeedPage-ab12.js:1:48213 > ?@assets/index-ff09.js:3:120'
        });
    });

    it('shortens long messages so the component stack keeps its room', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryPageReach');

        mod.recordRouteEnter('/tools');
        mod.recordRouteError(
            'render_crash',
            new Error('x'.repeat(400)),
            '\n    at Qe (http://tauri.localhost/assets/ToolsPage-ab12.js:1:10)'
        );

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'routeError',
            error_class: 'render_crash',
            name: 'Error',
            summary: `${'x'.repeat(200)} | stack: Qe@assets/ToolsPage-ab12.js:1:10`
        });
    });
});
