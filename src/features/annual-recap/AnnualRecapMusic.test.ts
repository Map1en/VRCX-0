import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { commands } from '@/platform/tauri/bindings';

type MusicModule = typeof import('./AnnualRecapMusic');

vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appAnnualRecapAudioPrepare: vi.fn() }
}));

const prepare = vi.mocked(commands.appAnnualRecapAudioPrepare);

describe('annual recap music warm-up', () => {
    let music: MusicModule;

    beforeEach(async () => {
        vi.resetModules();
        music = await import('./AnnualRecapMusic');
        vi.useFakeTimers();
        prepare.mockReset();
        vi.spyOn(console, 'warn').mockImplementation(() => {});
    });

    afterEach(() => {
        vi.useRealTimers();
        vi.restoreAllMocks();
    });

    it('retries until the music is ready', async () => {
        prepare
            .mockRejectedValueOnce(new Error('offline'))
            .mockResolvedValueOnce({
                tracks: [{ section: 'opening', loops: true }],
                complete: true
            });
        const firstAttempt = vi.fn();
        const warmed = music.warmRecapMusic(() => true, firstAttempt);

        await vi.advanceTimersByTimeAsync(0);
        expect(firstAttempt).toHaveBeenCalledTimes(1);
        await vi.advanceTimersByTimeAsync(music.RECAP_MUSIC_RETRY_DELAYS_MS[0]);

        await expect(warmed).resolves.toBe(true);
        expect(prepare).toHaveBeenCalledTimes(2);
        expect(firstAttempt).toHaveBeenCalledTimes(1);
    });

    it('gives up after the last retry and tries again on the next request', async () => {
        prepare.mockRejectedValue(new Error('offline'));
        const warmed = music.warmRecapMusic();

        for (const delay of music.RECAP_MUSIC_RETRY_DELAYS_MS) {
            await vi.advanceTimersByTimeAsync(delay);
        }

        await expect(warmed).resolves.toBe(false);
        expect(prepare).toHaveBeenCalledTimes(
            music.RECAP_MUSIC_RETRY_DELAYS_MS.length + 1
        );

        prepare.mockResolvedValueOnce({ tracks: [], complete: true });
        await expect(music.warmRecapMusic()).resolves.toBe(true);
    });

    it('keeps the tracks it has while fetching the missing ones in the background', async () => {
        const partial = {
            tracks: [{ section: 'opening', loops: true }],
            complete: false
        };
        let finishRefill: (value: typeof partial) => void = () => {};
        prepare
            .mockResolvedValueOnce(partial)
            .mockRejectedValueOnce(new Error('offline'))
            .mockReturnValueOnce(
                new Promise((resolve) => {
                    finishRefill = resolve;
                })
            );

        await expect(music.warmRecapMusic()).resolves.toBe(true);
        await expect(music.warmRecapMusic()).resolves.toBe(true);
        await vi.advanceTimersByTimeAsync(0);
        expect(prepare).toHaveBeenCalledTimes(2);

        await expect(music.warmRecapMusic()).resolves.toBe(true);
        await expect(music.warmRecapMusic()).resolves.toBe(true);
        expect(prepare).toHaveBeenCalledTimes(3);

        finishRefill({ ...partial, complete: true });
        await vi.advanceTimersByTimeAsync(0);
        await expect(music.warmRecapMusic()).resolves.toBe(true);
        expect(prepare).toHaveBeenCalledTimes(3);
    });
});
