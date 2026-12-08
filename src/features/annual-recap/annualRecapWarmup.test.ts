import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AnnualRecapView } from '@/platform/tauri/bindings';

import { buildAnnualRecap } from './annualRecapData';
import { useAnnualRecapStore } from './annualRecapStore';
import {
    ANNUAL_RECAP_EMPTY_RECHECK_MS,
    ANNUAL_RECAP_RETRY_DELAYS_MS,
    ANNUAL_RECAP_START_DELAY_MS,
    regenerateAnnualRecap,
    startAnnualRecapWarmup,
    stopAnnualRecapWarmup
} from './annualRecapWarmup';

vi.mock('./annualRecapData', () => ({
    buildAnnualRecap: vi.fn()
}));

const build = vi.mocked(buildAnnualRecap);

function recap(year: number): AnnualRecapView {
    return { year } as AnnualRecapView;
}

function deferred<T>() {
    let resolve: (value: T) => void = () => {};
    const promise = new Promise<T>((done) => {
        resolve = done;
    });
    return { promise, resolve };
}

describe('annual recap warm-up', () => {
    beforeEach(() => {
        vi.useFakeTimers();
        build.mockReset();
        stopAnnualRecapWarmup();
    });

    afterEach(() => {
        stopAnnualRecapWarmup();
        vi.useRealTimers();
    });

    it('becomes ready after the start delay', async () => {
        build.mockResolvedValue(recap(2026));
        startAnnualRecapWarmup('usr_a');

        expect(build).not.toHaveBeenCalled();
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);

        expect(useAnnualRecapStore.getState().status).toBe('ready');
        expect(useAnnualRecapStore.getState().data?.year).toBe(2026);
        expect(useAnnualRecapStore.getState().assetsReady).toBe(false);
    });

    it('keeps the ready notice quiet when this year was already announced', async () => {
        build.mockResolvedValue({ ...recap(2026), notified: true });
        startAnnualRecapWarmup('usr_a');
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);
        expect(useAnnualRecapStore.getState().notified).toBe(true);

        stopAnnualRecapWarmup();
        build.mockResolvedValue({ ...recap(2026), notified: false });
        startAnnualRecapWarmup('usr_b');
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);
        expect(useAnnualRecapStore.getState().notified).toBe(false);
    });

    it('waits for a slow build without starting another', async () => {
        const slow = deferred<AnnualRecapView | null>();
        build.mockReturnValueOnce(slow.promise);
        startAnnualRecapWarmup('usr_a');

        await vi.advanceTimersByTimeAsync(
            ANNUAL_RECAP_START_DELAY_MS + 60 * 60_000
        );
        expect(build).toHaveBeenCalledTimes(1);
        expect(useAnnualRecapStore.getState().status).toBe('loading');

        slow.resolve(recap(2026));
        await vi.advanceTimersByTimeAsync(0);
        expect(useAnnualRecapStore.getState().status).toBe('ready');
    });

    it('retries after a failure until it succeeds', async () => {
        build
            .mockRejectedValueOnce(new Error('busy'))
            .mockResolvedValueOnce(recap(2026));
        startAnnualRecapWarmup('usr_a');

        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);
        expect(useAnnualRecapStore.getState().status).toBe('error');

        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_RETRY_DELAYS_MS[0]);
        expect(useAnnualRecapStore.getState().status).toBe('ready');
    });

    it('drops a previous account result after switching accounts', async () => {
        const first = deferred<AnnualRecapView | null>();
        build
            .mockReturnValueOnce(first.promise)
            .mockResolvedValueOnce(recap(2026));
        startAnnualRecapWarmup('usr_a');
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);

        startAnnualRecapWarmup('usr_b');
        first.resolve(recap(1999));
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);

        expect(build).toHaveBeenLastCalledWith(
            'usr_b',
            expect.any(Number),
            false
        );
        expect(useAnnualRecapStore.getState().data?.year).toBe(2026);
    });

    it('checks again later when there is no data yet', async () => {
        build.mockResolvedValueOnce(null).mockResolvedValueOnce(recap(2026));
        startAnnualRecapWarmup('usr_a');

        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);
        expect(useAnnualRecapStore.getState().status).toBe('empty');

        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_EMPTY_RECHECK_MS);
        expect(useAnnualRecapStore.getState().status).toBe('ready');
    });

    it('regenerates the recap and replaces the shown one', async () => {
        build.mockResolvedValueOnce({ ...recap(2026), toMs: 1 });
        startAnnualRecapWarmup('usr_a');
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);

        const rebuilt = deferred<AnnualRecapView | null>();
        build.mockReturnValueOnce(rebuilt.promise);
        const result = regenerateAnnualRecap();
        expect(build).toHaveBeenLastCalledWith(
            'usr_a',
            expect.any(Number),
            true
        );
        expect(useAnnualRecapStore.getState().regenerating).toBe(true);

        rebuilt.resolve({ ...recap(2026), toMs: 2 });
        await expect(result).resolves.toBe(true);
        expect(useAnnualRecapStore.getState().regenerating).toBe(false);
        expect(useAnnualRecapStore.getState().data?.toMs).toBe(2);
    });

    it('drops a regenerated recap after signing out', async () => {
        build.mockResolvedValueOnce(recap(2026));
        startAnnualRecapWarmup('usr_a');
        await vi.advanceTimersByTimeAsync(ANNUAL_RECAP_START_DELAY_MS);

        const rebuilt = deferred<AnnualRecapView | null>();
        build.mockReturnValueOnce(rebuilt.promise);
        const result = regenerateAnnualRecap();
        stopAnnualRecapWarmup();
        rebuilt.resolve(recap(1999));

        await expect(result).resolves.toBe(false);
        expect(useAnnualRecapStore.getState().data).toBeNull();
        expect(useAnnualRecapStore.getState().regenerating).toBe(false);
    });
});
