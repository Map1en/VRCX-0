import { buildAnnualRecap } from './annualRecapData';
import { releaseWarmedImages } from './annualRecapImages';
import { releaseWarmedRecapMusic } from './AnnualRecapMusic';
import { useAnnualRecapStore } from './annualRecapStore';

export const ANNUAL_RECAP_START_DELAY_MS = 4_000;
export const ANNUAL_RECAP_RETRY_DELAYS_MS = [15_000, 60_000, 180_000, 600_000];
export const ANNUAL_RECAP_EMPTY_RECHECK_MS = 30 * 60_000;

let ownerUserId = '';
let attemptId = 0;
let failures = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

function clearTimer(): void {
    globalThis.clearTimeout(timer);
    timer = undefined;
}

function schedule(delayMs: number): void {
    clearTimer();
    timer = globalThis.setTimeout(runAttempt, delayMs);
}

function runAttempt(): void {
    clearTimer();
    const owner = ownerUserId;
    if (!owner) {
        return;
    }
    const id = ++attemptId;
    useAnnualRecapStore.getState().startLoading();
    buildAnnualRecap(owner, Date.now(), false).then(
        (data) => {
            if (id !== attemptId) {
                return;
            }
            failures = 0;
            useAnnualRecapStore.getState().finishLoading(data);
            if (!data) {
                schedule(ANNUAL_RECAP_EMPTY_RECHECK_MS);
            }
        },
        (error: unknown) => {
            if (id !== attemptId) {
                return;
            }
            console.warn('Annual recap warm-up failed:', error);
            useAnnualRecapStore.getState().failLoading();
            const delays = ANNUAL_RECAP_RETRY_DELAYS_MS;
            schedule(delays[Math.min(failures, delays.length - 1)]);
            failures += 1;
        }
    );
}

export function releaseRecapAssets(): void {
    releaseWarmedImages();
    releaseWarmedRecapMusic();
}

export function startAnnualRecapWarmup(owner: string): void {
    if (owner === ownerUserId) {
        return;
    }
    stopAnnualRecapWarmup();
    ownerUserId = owner;
    if (owner) {
        schedule(ANNUAL_RECAP_START_DELAY_MS);
    }
}

export function stopAnnualRecapWarmup(): void {
    clearTimer();
    attemptId += 1;
    failures = 0;
    ownerUserId = '';
    useAnnualRecapStore.getState().reset();
    releaseRecapAssets();
}

export function openAnnualRecapPrompt(): void {
    const { status } = useAnnualRecapStore.getState();
    if (
        ownerUserId &&
        (status === 'error' || status === 'idle' || status === 'empty')
    ) {
        runAttempt();
    }
    useAnnualRecapStore.getState().setPromptOpen(true);
}

export async function regenerateAnnualRecap(): Promise<boolean> {
    const owner = ownerUserId;
    if (!owner) {
        return false;
    }
    clearTimer();
    const id = ++attemptId;
    useAnnualRecapStore.getState().setRegenerating(true);
    try {
        const data = await buildAnnualRecap(owner, Date.now(), true);
        if (id !== attemptId) {
            return false;
        }
        failures = 0;
        releaseRecapAssets();
        useAnnualRecapStore.getState().finishLoading(data);
        return true;
    } catch (error) {
        if (id !== attemptId) {
            return false;
        }
        throw error;
    } finally {
        if (id === attemptId) {
            useAnnualRecapStore.getState().setRegenerating(false);
        }
    }
}
