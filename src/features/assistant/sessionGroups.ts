import type { SessionSummary } from '@/domain/assistant/types';

export type SessionGroupKey =
    | 'pinned'
    | 'today'
    | 'yesterday'
    | 'week'
    | 'older';

const GROUP_ORDER: SessionGroupKey[] = [
    'pinned',
    'today',
    'yesterday',
    'week',
    'older'
];

function groupOf(
    session: SessionSummary,
    todayStart: number,
    yesterdayStart: number,
    weekStart: number
): SessionGroupKey {
    if (session.pinned) {
        return 'pinned';
    }
    const updated = Date.parse(session.updatedAt);
    if (updated >= todayStart) {
        return 'today';
    }
    if (updated >= yesterdayStart) {
        return 'yesterday';
    }
    if (updated >= weekStart) {
        return 'week';
    }
    return 'older';
}

export function groupSessions(
    sessions: readonly SessionSummary[],
    now: Date
): Array<{ key: SessionGroupKey; sessions: SessionSummary[] }> {
    const year = now.getFullYear();
    const month = now.getMonth();
    const day = now.getDate();
    const todayStart = new Date(year, month, day).getTime();
    const yesterdayStart = new Date(year, month, day - 1).getTime();
    const weekStart = new Date(year, month, day - 6).getTime();
    const grouped = new Map<SessionGroupKey, SessionSummary[]>();
    for (const session of sessions) {
        const key = groupOf(session, todayStart, yesterdayStart, weekStart);
        grouped.set(key, [...(grouped.get(key) ?? []), session]);
    }
    return GROUP_ORDER.flatMap((key) => {
        const members = grouped.get(key);
        return members ? [{ key, sessions: members }] : [];
    });
}
