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
    recordTelemetryEvent({ type: 'overlayChange', overlay: null });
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

const COMPONENT_STACK_FRAME_LIMIT = 5;
const STACK_MESSAGE_LIMIT = 200;
const V8_STACK_FRAME = /^at (?:(.+?) \()?(.+):(\d+):(\d+)\)?$/;
const JSC_STACK_FRAME = /^(.*?)@(.+):(\d+):(\d+)$/;
const URL_ORIGIN = /^[a-z][a-z0-9+.-]*:\/\/[^/]*\//i;

function componentStackFrames(componentStack: string): string[] {
    const frames: string[] = [];
    for (const rawLine of componentStack.split('\n')) {
        const line = rawLine.trim();
        const match = V8_STACK_FRAME.exec(line) ?? JSC_STACK_FRAME.exec(line);
        if (!match) {
            continue;
        }
        const [, name, location, row, column] = match;
        const file = location.replace(URL_ORIGIN, '').split('?')[0];
        frames.push(`${name || '?'}@${file}:${row}:${column}`);
        if (frames.length === COMPONENT_STACK_FRAME_LIMIT) {
            break;
        }
    }
    return frames;
}

export function recordRouteError(
    errorClass: TelemetryRouteErrorClass,
    error?: unknown,
    componentStack?: string | null
): void {
    if (!currentRoute) {
        return;
    }
    const message =
        error instanceof Error ? error.message : String(error ?? '');
    const frames = componentStack ? componentStackFrames(componentStack) : [];
    recordTelemetryEvent({
        type: 'routeError',
        error_class: errorClass,
        name: error instanceof Error ? error.name : typeof error,
        summary:
            frames.length > 0
                ? `${message.slice(0, STACK_MESSAGE_LIMIT)} | stack: ${frames.join(' > ')}`
                : message
    });
}
