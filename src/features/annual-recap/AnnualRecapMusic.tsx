import { useEffect, useRef, useState } from 'react';

import { convertFileSrc } from '@/platform/tauri/assets';
import { commands } from '@/platform/tauri/bindings';
import { useRuntimeStore } from '@/state/runtimeStore';

import type { RecapPageKey } from './annualRecapModel';

const FADE_IN_MS = 900;
const FADE_OUT_MS = 900;
const START_FADE_OUT_MS = 500;
const CHAPTER_GAP_MS = 1000;
const SUMMARY_TAIL_MS = 2500;
const SUMMARY_FADE_OUT_MS = 4000;
const FADE_TICK_MS = 30;
const OPENING_SECTION = 'opening';

export const RECAP_MUSIC_BUFFER_MAX_MS = 15_000;

type RecapMusicSection = 'opening' | 'travel' | 'people' | 'photos';
type RecapMusicCue = RecapMusicSection | 'silent' | 'tail';
type RecapMusicTracks = ReadonlyMap<string, boolean>;

let preparing: Promise<RecapMusicTracks> | null = null;
let incomplete = false;
let refilling: Promise<RecapMusicTracks | null> | null = null;
let warmedOpening: HTMLAudioElement | null = null;

function recapAudio(section: string): HTMLAudioElement {
    return new Audio(convertFileSrc(section, 'vrcx-0-recap-audio'));
}

function bufferOpening(tracks: RecapMusicTracks): Promise<void> {
    if (!tracks.has(OPENING_SECTION)) {
        return Promise.resolve();
    }
    if (!warmedOpening) {
        warmedOpening = recapAudio(OPENING_SECTION);
        warmedOpening.preload = 'auto';
        warmedOpening.load();
    }
    const element = warmedOpening;
    if (element.readyState >= HTMLMediaElement.HAVE_ENOUGH_DATA) {
        return Promise.resolve();
    }
    return new Promise((resolve) => {
        const done = () => {
            globalThis.clearTimeout(timer);
            element.removeEventListener('canplaythrough', done);
            element.removeEventListener('error', done);
            resolve();
        };
        const timer = globalThis.setTimeout(done, RECAP_MUSIC_BUFFER_MAX_MS);
        element.addEventListener('canplaythrough', done);
        element.addEventListener('error', done);
    });
}

function takeWarmedAudio(section: string): HTMLAudioElement | null {
    if (section !== OPENING_SECTION || !warmedOpening) {
        return null;
    }
    const element = warmedOpening;
    warmedOpening = null;
    return element;
}

export function releaseWarmedRecapMusic(): void {
    if (!warmedOpening) {
        return;
    }
    warmedOpening.removeAttribute('src');
    warmedOpening.load();
    warmedOpening = null;
}

async function requestRecapMusic(): Promise<RecapMusicTracks> {
    const { tracks, complete } = await commands.appAnnualRecapAudioPrepare();
    incomplete = !complete;
    return new Map(tracks.map((track) => [track.section, track.loops]));
}

function refillRecapMusic(): Promise<RecapMusicTracks | null> {
    refilling ??= requestRecapMusic()
        .then(
            (tracks) => {
                preparing = Promise.resolve(tracks);
                return tracks;
            },
            (error: unknown) => {
                console.warn('Failed to refill annual recap music:', error);
                return null;
            }
        )
        .finally(() => {
            refilling = null;
        });
    return refilling;
}

function prepareRecapMusic(): Promise<RecapMusicTracks> {
    if (!preparing) {
        preparing = requestRecapMusic().catch((error: unknown) => {
            preparing = null;
            throw error;
        });
    } else if (incomplete) {
        void refillRecapMusic();
    }
    return preparing;
}

export const RECAP_MUSIC_RETRY_DELAYS_MS = [
    5_000, 30_000, 90_000, 180_000, 300_000
];

function waitFor(ms: number): Promise<void> {
    return new Promise((resolve) => {
        globalThis.setTimeout(resolve, ms);
    });
}

async function fillMissingWithRetry(
    isActive: () => boolean,
    onTracks: (tracks: RecapMusicTracks) => void
): Promise<void> {
    for (const delay of RECAP_MUSIC_RETRY_DELAYS_MS) {
        if (!incomplete) {
            break;
        }
        await waitFor(delay);
        if (!isActive()) {
            return;
        }
        if (!incomplete) {
            break;
        }
        const tracks = await refillRecapMusic();
        if (tracks && isActive()) {
            onTracks(tracks);
        }
    }
    const latest = await preparing?.catch(() => null);
    if (latest && isActive()) {
        onTracks(latest);
    }
}

function sameTracks(a: RecapMusicTracks, b: RecapMusicTracks): boolean {
    return (
        a.size === b.size &&
        [...a].every(([section, loops]) => b.get(section) === loops)
    );
}

async function prepareWithRetry(
    isActive: () => boolean,
    onFirstFailure: () => void,
    onTracks: (tracks: RecapMusicTracks) => void = () => {}
): Promise<RecapMusicTracks | null> {
    if (useRuntimeStore.getState().hostCapabilities.platform === 'linux') {
        return null;
    }
    for (let attempt = 0; ; attempt += 1) {
        try {
            const tracks = await prepareRecapMusic();
            void fillMissingWithRetry(isActive, onTracks);
            return tracks;
        } catch (error: unknown) {
            if (attempt === 0) {
                onFirstFailure();
            }
            const delay = RECAP_MUSIC_RETRY_DELAYS_MS[attempt];
            if (delay === undefined || !isActive()) {
                console.warn('Failed to prepare annual recap music:', error);
                return null;
            }
            await waitFor(delay);
        }
    }
}

export async function warmRecapMusic(
    isActive: () => boolean = () => true,
    onFirstAttempt: () => void = () => {}
): Promise<boolean> {
    const tracks = await prepareWithRetry(isActive, onFirstAttempt);
    if (!tracks) {
        return false;
    }
    if (isActive()) {
        await bufferOpening(tracks);
    }
    return true;
}

export function useRecapMusicTracks(): RecapMusicTracks | null {
    const [tracks, setTracks] = useState<RecapMusicTracks | null>(null);
    useEffect(() => {
        let live = true;
        void prepareWithRetry(
            () => live,
            () => {},
            (next) => {
                setTracks((previous) =>
                    previous && sameTracks(previous, next) ? previous : next
                );
            }
        ).then((prepared) => {
            if (live && prepared) {
                setTracks(prepared);
            }
        });
        return () => {
            live = false;
        };
    }, []);
    return tracks;
}

export function recapMusicCue(
    pages: RecapPageKey[],
    index: number,
    counting: boolean
): RecapMusicCue {
    const page = pages[index];
    if (page === 'intro') {
        return counting ? 'silent' : 'opening';
    }
    if (page === 'summary') {
        return 'tail';
    }
    const photos = pages.indexOf('bridgePhotos');
    if (photos >= 0 && index >= photos) {
        return 'photos';
    }
    const people = pages.indexOf('bridgePeople');
    if (people >= 0 && index >= people) {
        return 'people';
    }
    return 'travel';
}

function fadeTo(
    element: HTMLAudioElement,
    to: number,
    durationMs: number,
    timers: Set<ReturnType<typeof setTimeout>>,
    done?: () => void
) {
    const from = element.volume;
    const startAt = performance.now();
    const step = () => {
        const progress = Math.min(
            1,
            (performance.now() - startAt) / durationMs
        );
        element.volume = from + (to - from) * progress;
        if (progress < 1) {
            timers.add(globalThis.setTimeout(step, FADE_TICK_MS));
        } else {
            done?.();
        }
    };
    step();
}

export function RecapMusic({
    cue,
    tracks,
    playing,
    muted
}: {
    cue: RecapMusicCue;
    tracks: RecapMusicTracks;
    playing: boolean;
    muted: boolean;
}) {
    const elements = useRef(new Map<string, HTMLAudioElement>());
    const current = useRef<string | null>(null);
    const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
    const live = useRef(playing);
    const silenced = useRef(muted);

    useEffect(() => {
        const pending = timers.current;
        const audio = elements.current;
        const audioFor = (section: string) => {
            let element = audio.get(section);
            if (!element) {
                element = takeWarmedAudio(section) ?? recapAudio(section);
                element.loop = tracks.get(section) === true;
                element.muted = silenced.current;
                audio.set(section, element);
            }
            return element;
        };
        const start = (section: string) => {
            const element = audioFor(section);
            const fadeIn = section !== OPENING_SECTION;
            element.currentTime = 0;
            element.volume = fadeIn ? 0 : 1;
            current.current = section;
            if (live.current) {
                void element.play().catch((error: unknown) => {
                    console.warn('Failed to play annual recap music:', error);
                });
            }
            if (fadeIn) {
                fadeTo(element, 1, FADE_IN_MS, pending);
            }
        };
        const stop = (section: string, durationMs: number) => {
            const element = audioFor(section);
            fadeTo(element, 0, durationMs, pending, () => {
                element.pause();
            });
        };
        const later = (ms: number, run: () => void) => {
            pending.add(globalThis.setTimeout(run, ms));
        };

        const playingSection = current.current;
        const next =
            cue === 'silent' || cue === 'tail' || tracks.has(cue)
                ? cue
                : 'silent';
        if (next === 'tail') {
            if (playingSection !== null) {
                later(SUMMARY_TAIL_MS, () => {
                    stop(playingSection, SUMMARY_FADE_OUT_MS);
                    current.current = null;
                });
            }
        } else if (next === 'silent') {
            if (playingSection !== null) {
                stop(playingSection, START_FADE_OUT_MS);
                current.current = null;
            }
        } else if (next === playingSection) {
            audioFor(next).volume = 1;
        } else if (playingSection === null) {
            start(next);
        } else {
            stop(playingSection, FADE_OUT_MS);
            current.current = null;
            later(FADE_OUT_MS + CHAPTER_GAP_MS, () => {
                start(next);
            });
        }
        return () => {
            for (const timer of pending) {
                globalThis.clearTimeout(timer);
            }
            pending.clear();
            for (const [section, element] of audio) {
                if (section !== current.current) {
                    element.pause();
                }
            }
        };
    }, [cue, tracks]);

    useEffect(() => {
        live.current = playing;
        const section = current.current;
        const element = section === null ? null : elements.current.get(section);
        if (!element) {
            return;
        }
        if (playing) {
            void element.play().catch(() => {});
        } else {
            element.pause();
        }
    }, [playing]);

    useEffect(() => {
        silenced.current = muted;
        for (const element of elements.current.values()) {
            element.muted = muted;
        }
    }, [muted]);

    useEffect(() => {
        const audio = elements.current;
        return () => {
            for (const element of audio.values()) {
                element.pause();
                element.removeAttribute('src');
                element.load();
            }
        };
    }, []);

    return null;
}
