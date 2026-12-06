import { describe, expect, it } from 'vitest';

import {
    calendarDots,
    clockRays,
    leadingRoom,
    roomSegments
} from './annualRecapModel';

describe('annual recap model', () => {
    it('picks the leading room among public, friends and invite, leaving groups out', () => {
        const segments = roomSegments({
            publicMinutes: 100,
            friendsMinutes: 300,
            inviteMinutes: 0,
            groupMinutes: 600
        });
        expect(
            segments.map((segment) => [segment.kind, segment.percent])
        ).toEqual([
            ['public', 10],
            ['friends', 30],
            ['group', 60]
        ]);
        expect(leadingRoom(segments)?.kind).toBe('friends');
    });

    it('places calendar days by month and date, weighted against the busiest day', () => {
        const day = (month: number, date: number, minutes: number) => ({
            startMs: new Date(2026, month, date).getTime(),
            minutes,
            screenshotCount: 0
        });
        const dots = calendarDots([
            day(0, 1, 400),
            day(5, 15, 100),
            day(11, 31, 0)
        ]);
        expect(
            dots.map(({ month, col, weight }) => [month, col, weight])
        ).toEqual([
            [0, 0, 1],
            [5, 14, 0.5],
            [11, 30, null]
        ]);
        expect(dots[0]?.color).toBe('rgb(79, 216, 200)');
        expect(dots[2]?.color).toBe('rgb(255, 100, 97)');
    });

    it('starts the clock at midnight on top and marks the peak hours across midnight', () => {
        const slotMinutes = Array.from({ length: 144 }, () => 0);
        slotMinutes[0] = 60;
        const rays = clockRays({
            slotMinutes,
            peakStartHour: 23,
            peakHours: 2
        });
        expect(rays).toHaveLength(144);
        expect(rays[0]?.angle).toBeCloseTo(-Math.PI / 2);
        expect(rays[36]?.angle).toBeCloseTo(0);
        expect(rays[0]?.reach).toBeGreaterThan(0);
        expect(rays[1]?.reach).toBe(0);
        expect(rays.flatMap((ray, slot) => (ray.peak ? [slot] : []))).toEqual([
            0, 1, 2, 3, 4, 5, 138, 139, 140, 141, 142, 143
        ]);
    });
});
