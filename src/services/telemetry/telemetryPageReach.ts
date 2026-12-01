import { recordTelemetryEvent } from './telemetryEvent';
import type {
    TelemetryPageRouteKey,
    TelemetryRouteErrorClass
} from './telemetryTypes';

const EXACT_ROUTES: Record<string, TelemetryPageRouteKey> = {
    '/login': 'login',
    '/feed': 'feed',
    '/friends-locations': 'friends_locations',
    '/game-log': 'game_log',
    '/instance-history': 'instance_history',
    '/player-list': 'player_list',
    '/search': 'search',
    '/favorites/friends': 'favorites_friends',
    '/favorites/worlds': 'favorites_worlds',
    '/favorites/avatars': 'favorites_avatars',
    '/social/friend-log': 'friend_log',
    '/social/moderation': 'moderation',
    '/my-avatars': 'my_avatars',
    '/notification': 'notification',
    '/social/friend-list': 'friend_list',
    '/charts/mutual': 'charts_mutual',
    '/tools': 'tools',
    '/settings': 'settings'
};

let currentRoute: TelemetryPageRouteKey | null = null;
let navigatedRoute: TelemetryPageRouteKey | null = null;
let landingPending = true;
let dwellStartedAt: number | null = null;

const DWELL_FLUSH_INTERVAL_MS = 60_000;
const MIN_DWELL_MS = 1_000;

export function navigatedTelemetryRoute(): TelemetryPageRouteKey | null {
    return navigatedRoute;
}

function normalizePath(pathname: string): string {
    return pathname.split('?')[0].replace(/\/+$/, '') || '/';
}

export function normalizeRouteKey(
    pathname: string
): TelemetryPageRouteKey | null {
    const path = normalizePath(pathname);
    const exact = EXACT_ROUTES[path];
    if (exact) {
        return exact;
    }
    if (path === '/dashboard' || path.startsWith('/dashboard/')) {
        return 'dashboard';
    }
    return null;
}

function isPageVisible(): boolean {
    return (
        typeof document === 'undefined' ||
        document.visibilityState === 'visible'
    );
}

function flushPageDwell(): void {
    const now = performance.now();
    if (navigatedRoute && dwellStartedAt !== null) {
        const duration = Math.round(now - dwellStartedAt);
        if (duration >= MIN_DWELL_MS) {
            recordTelemetryEvent({
                type: 'pageDwell',
                route: navigatedRoute,
                duration_ms: duration
            });
        }
    }
    dwellStartedAt = navigatedRoute && isPageVisible() ? now : null;
}

export function installPageDwellTelemetry(): void {
    setInterval(flushPageDwell, DWELL_FLUSH_INTERVAL_MS);
    document.addEventListener('visibilitychange', flushPageDwell);
}

export function recordRouteEnter(pathname: string): void {
    flushPageDwell();
    if (normalizePath(pathname) === '/') {
        currentRoute = null;
        navigatedRoute = null;
        dwellStartedAt = null;
        return;
    }
    const route = normalizeRouteKey(pathname);
    const landing = landingPending && route !== 'login';
    navigatedRoute = landingPending || route === 'login' ? null : route;
    landingPending = route === 'login';
    currentRoute = route;
    dwellStartedAt =
        navigatedRoute && isPageVisible() ? performance.now() : null;
    if (!route) {
        return;
    }
    recordTelemetryEvent({ type: 'pageVisit', route, landing });
}

export function recordRouteError(
    errorClass: TelemetryRouteErrorClass,
    error?: unknown
): void {
    if (!currentRoute) {
        return;
    }
    recordTelemetryEvent({
        type: 'routeError',
        error_class: errorClass,
        name: error instanceof Error ? error.name : typeof error,
        summary: error instanceof Error ? error.message : String(error ?? '')
    });
}
