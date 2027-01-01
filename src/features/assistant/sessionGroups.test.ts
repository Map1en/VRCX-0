import { afterEach, describe, expect, it, vi } from 'vitest';

import type { SessionSummary } from '@/domain/assistant/types';

import { groupSessions } from './sessionGroups';

function session(id: string, updatedAt: Date, pinned = false): SessionSummary {
    return {
        id,
        title: id,
        pinned,
        busy: false,
        updatedAt: updatedAt.toISOString()
    };
}

describe('groupSessions', () => {
    afterEach(() => {
        vi.unstubAllEnvs();
    });

    it('uses local midnights across short and long days', () => {
        vi.stubEnv('TZ', 'America/New_York');
        const bucket = (now: string, updated: string) =>
            groupSessions(
                [session('chat', new Date(updated))],
                new Date(now)
            )[0].key;

        expect(bucket('2026-03-09T12:00', '2026-03-07T23:30')).toBe('week');
        expect(bucket('2026-11-02T12:00', '2026-11-01T00:30')).toBe(
            'yesterday'
        );
        expect(bucket('2026-03-09T12:00', '2026-03-02T23:30')).toBe('older');
        expect(bucket('2026-11-02T12:00', '2026-10-27T00:30')).toBe('week');
    });

    it('puts pinned first, then buckets by local day, keeping list order', () => {
        const now = new Date(2026, 10, 3, 9, 0);
        const at = (days: number, hour = 12) =>
            new Date(2026, 10, 3 - days, hour);

        const groups = groupSessions(
            [
                session('today-late', at(0, 8)),
                session('pinned-old', at(40), true),
                session('today-early', at(0, 0)),
                session('yesterday', at(1, 23)),
                session('six-days', at(6, 1)),
                session('seven-days', at(7, 23))
            ],
            now
        );

        expect(
            groups.map((group) => [
                group.key,
                group.sessions.map((item) => item.id)
            ])
        ).toEqual([
            ['pinned', ['pinned-old']],
            ['today', ['today-late', 'today-early']],
            ['yesterday', ['yesterday']],
            ['week', ['six-days']],
            ['older', ['seven-days']]
        ]);
    });
});
