import { create } from 'zustand';

import type { AnnualRecapView } from '@/platform/tauri/bindings';

type AnnualRecapStatus = 'idle' | 'loading' | 'ready' | 'empty' | 'error';

type AnnualRecapStoreState = {
    status: AnnualRecapStatus;
    data: AnnualRecapView | null;
    assetsReady: boolean;
    notified: boolean;
    promptOpen: boolean;
    overlayOpen: boolean;
    regenerating: boolean;
    startLoading(): void;
    finishLoading(data: AnnualRecapView | null): void;
    failLoading(): void;
    reset(): void;
    setAssetsReady(ready: boolean): void;
    markNotified(): void;
    setPromptOpen(open: boolean): void;
    setOverlayOpen(open: boolean): void;
    setRegenerating(regenerating: boolean): void;
};

export const useAnnualRecapStore = create<AnnualRecapStoreState>(
    (set, get) => ({
        status: 'idle',
        data: null,
        assetsReady: false,
        notified: false,
        promptOpen: false,
        overlayOpen: false,
        regenerating: false,
        startLoading() {
            set({ status: get().data ? 'ready' : 'loading' });
        },
        finishLoading(data) {
            set({
                status: data ? 'ready' : 'empty',
                data,
                assetsReady: false,
                notified: data?.notified ?? false
            });
        },
        failLoading() {
            set({ status: get().data ? 'ready' : 'error' });
        },
        reset() {
            set({
                status: 'idle',
                data: null,
                assetsReady: false,
                notified: false,
                promptOpen: false,
                overlayOpen: false,
                regenerating: false
            });
        },
        setAssetsReady(assetsReady) {
            set({ assetsReady });
        },
        markNotified() {
            set({ notified: true });
        },
        setPromptOpen(promptOpen) {
            set({ promptOpen });
        },
        setOverlayOpen(overlayOpen) {
            set({ overlayOpen });
        },
        setRegenerating(regenerating) {
            set({ regenerating });
        }
    })
);
