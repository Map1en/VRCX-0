import { describe, expect, it } from 'vitest';

import type { AnnualRecapView } from '@/platform/tauri/bindings';

import {
    RECAP_HOLD_MS,
    recapPageDurationMs,
    reelMarks
} from './annualRecapTiming';

describe('annual recap timing', () => {
    it('speeds the reel up photo by photo and holds the last one', () => {
        const marks = reelMarks(8, false);
        const gaps = marks
            .slice(1, -1)
            .map((mark, index) => mark - marks[index]);
        expect(marks[0]).toBe(1500);
        expect(
            gaps.every((gap, index) => index === 0 || gap < gaps[index - 1])
        ).toBe(true);
        expect(reelMarks(8, true)).toEqual(marks.map((mark) => mark + 1800));
        expect(reelMarks(1, false)).toEqual([2700]);
    });

    it('plays each page until its animation lands, then holds it still', () => {
        const withWorlds = (count: number) =>
            ({
                moments: {
                    worldDay: {
                        startMs: 0,
                        count,
                        worlds: Array.from(
                            { length: count },
                            (_, index) => `wrld_${index}`
                        )
                    }
                }
            }) as unknown as AnnualRecapView;

        expect(recapPageDurationMs('summary', withWorlds(5))).toBeNull();
        expect(recapPageDurationMs('bridgePeople', withWorlds(5))).toBe(3800);
        const few = recapPageDurationMs('worldDay', withWorlds(5)) ?? 0;
        const many = recapPageDurationMs('worldDay', withWorlds(15)) ?? 0;
        expect(few).toBeGreaterThan(RECAP_HOLD_MS + 2000);
        expect(many).toBeGreaterThan(few);
    });
});
