import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { commands } from '@/platform/tauri/bindings';

type MusicModule = typeof import('./AnnualRecapMusic');

vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appAnnualRecapAudioPrepare: vi.fn() }
}));

vi.mock('@/platform/tauri/assets', () => ({
    convertFileSrc: (path: string, protocol: string) => `${protocol}://${path}`
}));

const prepare = vi.mocked(commands.appAnnualRecapAudioPrepare);

class FakeAudio extends EventTarget {
    static created: FakeAudio[] = [];
    static buffered = true;
    preload = '';
    readyState = FakeAudio.buffered ? 4 : 0;
    load = vi.fn();
    removeAttribute = vi.fn();

    constructor(readonly src: string) {
        super();
        FakeAudio.created.push(this);
    }
}

describe('annual recap music warm-up', () => {
    let music: MusicModule;

    beforeEach(async () => {
        vi.resetModules();
        music = await import('./AnnualRecapMusic');
        vi.useFakeTimers();
        prepare.mockReset();
        vi.spyOn(console, 'warn').mockImplementation(() => {});
        FakeAudio.created = [];
        FakeAudio.buffered = true;
        vi.stubGlobal('Audio', FakeAudio);
        vi.stubGlobal('HTMLMediaElement', { HAVE_ENOUGH_DATA: 4 });
    });

    afterEach(() => {
        vi.unstubAllGlobals();
        vi.useRealTimers();
        vi.restoreAllMocks();
    });

    it('waits for the opening track to buffer before reporting ready', async () => {
        FakeAudio.buffered = false;
        prepare.mockResolvedValue({
            tracks: [
                { section: 'opening', loops: true },
                { section: 'travel', loops: true }
            ],
            complete: true
        });
        let ready = false;
        void music.warmRecapMusic().then(() => {
            ready = true;
        });

        await vi.advanceTimersByTimeAsync(0);
        expect(FakeAudio.created).toHaveLength(1);
        const [opening] = FakeAudio.created;
        expect(opening.src).toBe('vrcx-0-recap-audio://opening');
        expect(opening.preload).toBe('auto');
        expect(ready).toBe(false);

        opening.dispatchEvent(new Event('canplaythrough'));
        await vi.advanceTimersByTimeAsync(0);
        expect(ready).toBe(true);

        music.releaseWarmedRecapMusic();
        expect(opening.removeAttribute).toHaveBeenCalledWith('src');
    });

    it('stops waiting for a slow opening track', async () => {
        FakeAudio.buffered = false;
        prepare.mockResolvedValue({
            tracks: [{ section: 'opening', loops: true }],
            complete: true
        });
        const warmed = music.warmRecapMusic();

        await vi.advanceTimersByTimeAsync(music.RECAP_MUSIC_BUFFER_MAX_MS);

        await expect(warmed).resolves.toBe(true);
    });

    it('refills missing tracks on the retry schedule while warming', async () => {
        const partial = {
            tracks: [{ section: 'opening', loops: true }],
            complete: false
        };
        prepare
            .mockResolvedValueOnce(partial)
            .mockRejectedValueOnce(new Error('offline'))
            .mockResolvedValueOnce({
                tracks: [
                    { section: 'opening', loops: true },
                    { section: 'travel', loops: true }
                ],
                complete: true
            });

        await expect(music.warmRecapMusic()).resolves.toBe(true);
        expect(prepare).toHaveBeenCalledTimes(1);

        const [first, second] = music.RECAP_MUSIC_RETRY_DELAYS_MS;
        await vi.advanceTimersByTimeAsync(first);
        expect(prepare).toHaveBeenCalledTimes(2);
        await vi.advanceTimersByTimeAsync(second);
        expect(prepare).toHaveBeenCalledTimes(3);

        await vi.advanceTimersByTimeAsync(60 * 60_000);
        expect(prepare).toHaveBeenCalledTimes(3);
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
