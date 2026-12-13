import { lazy, Suspense, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { commands } from '@/platform/tauri/bindings';
import { maximizeWindow } from '@/platform/tauri/webview';
import { recordTelemetryEvent } from '@/services/telemetry/telemetryEvent';
import { toast } from '@/services/toastService';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';

import { formatRecapFullDate } from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { isWindowSmallForRecap } from './annualRecapStage';
import { useAnnualRecapStore } from './annualRecapStore';
import {
    openAnnualRecapPrompt,
    regenerateAnnualRecap,
    releaseRecapAssets,
    startAnnualRecapWarmup
} from './annualRecapWarmup';

const READY_TOAST_ID = 'annual-recap-ready';

const AnnualRecapOverlay = lazy(async () => {
    const module = await import('./AnnualRecapOverlay');
    return { default: module.AnnualRecapOverlay };
});

const AnnualRecapPreloader = lazy(async () => {
    const module = await import('./AnnualRecapPreloader');
    return { default: module.AnnualRecapPreloader };
});

function LazyAnnualRecapPreloader() {
    const data = useAnnualRecapStore((state) =>
        state.status === 'ready' && !state.assetsReady ? state.data : null
    );
    const promptOpen = useAnnualRecapStore((state) => state.promptOpen);
    const notified = useAnnualRecapStore((state) => state.notified);
    const wanted =
        data !== null && (promptOpen || (data.announce && !notified));
    return wanted ? (
        <Suspense fallback={null}>
            <AnnualRecapPreloader data={data} userWaiting={promptOpen} />
        </Suspense>
    ) : null;
}

function LazyAnnualRecapOverlay() {
    const open = useAnnualRecapStore((state) => state.overlayOpen);
    useEffect(() => {
        if (!open) {
            return;
        }
        recordTelemetryEvent({
            type: 'overlayChange',
            overlay: 'annual_recap'
        });
        return () => {
            recordTelemetryEvent({ type: 'overlayChange', overlay: null });
        };
    }, [open]);
    return open ? (
        <Suspense fallback={null}>
            <AnnualRecapOverlay />
        </Suspense>
    ) : null;
}

function AnnualRecapPrompt() {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const open = useAnnualRecapStore((state) => state.promptOpen);
    const status = useAnnualRecapStore((state) => state.status);
    const ready = useAnnualRecapStore(
        (state) => state.status === 'ready' && state.assetsReady
    );
    const data = useAnnualRecapStore((state) => state.data);
    const regenerating = useAnnualRecapStore((state) => state.regenerating);
    const setPromptOpen = useAnnualRecapStore((state) => state.setPromptOpen);
    const setOverlayOpen = useAnnualRecapStore((state) => state.setOverlayOpen);
    const [small, setSmall] = useState(false);

    useEffect(() => {
        if (open) {
            setSmall(isWindowSmallForRecap());
        }
    }, [open]);

    const watch = (maximize: boolean) => {
        setPromptOpen(false);
        toast.close(READY_TOAST_ID);
        if (maximize) {
            void maximizeWindow().catch((error: unknown) => {
                console.warn('Failed to maximize window:', error);
            });
        }
        setOverlayOpen(true);
    };

    const year = data?.year ?? '';
    const regenerate = () => {
        const recapYear = year;
        setPromptOpen(false);
        releaseRecapAssets();
        regenerateAnnualRecap().then(
            (applied) => {
                if (!applied) {
                    return;
                }
                toast.add({
                    type: 'success',
                    title: t('prompt.regenerate_done', { year: recapYear }),
                    position: 'bottom-right',
                    actionProps: {
                        children: t('open'),
                        onClick: openAnnualRecapPrompt
                    }
                });
            },
            (error: unknown) => {
                console.warn('Annual recap regeneration failed:', error);
                toast.add({
                    type: 'error',
                    title: t('prompt.regenerate_failed', { year: recapYear })
                });
            }
        );
    };

    return (
        <Dialog
            open={open}
            onOpenChange={(next) => {
                setPromptOpen(next);
                if (!next) {
                    releaseRecapAssets();
                }
            }}
        >
            <DialogContent className="sm:max-w-md">
                <DialogHeader>
                    <DialogTitle>
                        {ready
                            ? t('prompt.title', { year })
                            : t('title_bar_label')}
                    </DialogTitle>
                    <DialogDescription>
                        {ready
                            ? t('prompt.meta')
                            : status === 'empty'
                              ? t('prompt.empty')
                              : status === 'error'
                                ? t('prompt.error')
                                : t('prompt.loading')}
                    </DialogDescription>
                </DialogHeader>
                {ready && small ? (
                    <p className="text-muted-foreground text-sm">
                        {t('prompt.window_hint')}
                    </p>
                ) : null}
                {ready ? (
                    <p className="text-muted-foreground text-xs">
                        {t('prompt.footnote')}
                    </p>
                ) : null}
                {ready && data ? (
                    <div className="flex items-center justify-between gap-3">
                        <p className="text-muted-foreground text-xs">
                            {t('prompt.regenerate_hint', {
                                date: formatRecapFullDate(data.toMs - 1),
                                year
                            })}
                        </p>
                        <Button
                            variant="ghost"
                            size="sm"
                            className="shrink-0"
                            disabled={regenerating}
                            onClick={regenerate}
                        >
                            {regenerating
                                ? t('prompt.regenerating')
                                : t('prompt.regenerate')}
                        </Button>
                    </div>
                ) : null}
                <DialogFooter>
                    <Button
                        variant="ghost"
                        onClick={() => {
                            setPromptOpen(false);
                            releaseRecapAssets();
                        }}
                    >
                        {t('prompt.later')}
                    </Button>
                    {ready && small ? (
                        <Button
                            variant="outline"
                            onClick={() => {
                                watch(false);
                            }}
                        >
                            {t('prompt.watch_anyway')}
                        </Button>
                    ) : null}
                    <Button
                        disabled={!ready}
                        onClick={() => {
                            watch(small);
                        }}
                    >
                        {small
                            ? t('prompt.maximize_and_watch')
                            : t('prompt.watch')}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}

function useReadyToast(ownerUserId: string) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const year = useAnnualRecapStore((state) =>
        state.status === 'ready' &&
        state.assetsReady &&
        state.data?.announce === true &&
        !state.notified
            ? (state.data?.year ?? null)
            : null
    );

    useEffect(() => {
        if (!ownerUserId || year === null) {
            return undefined;
        }
        const shown = { replaced: false };
        toast.add({
            id: READY_TOAST_ID,
            type: 'info',
            title: t('prompt.title', { year }),
            description: t('prompt.footnote'),
            timeout: 0,
            position: 'bottom-right',
            actionProps: {
                children: t('open'),
                onClick: openAnnualRecapPrompt
            },
            onClose: () => {
                if (shown.replaced) {
                    return;
                }
                useAnnualRecapStore.getState().markNotified();
                globalThis.setTimeout(() => {
                    const { overlayOpen, promptOpen } =
                        useAnnualRecapStore.getState();
                    if (!overlayOpen && !promptOpen) {
                        releaseRecapAssets();
                    }
                }, 0);
                commands
                    .appAnnualRecapMarkNotified(ownerUserId, year)
                    .catch((error: unknown) => {
                        console.warn(
                            'Failed to remember the annual recap notice:',
                            error
                        );
                    });
            },
            data: { closeButton: true }
        });
        return () => {
            shown.replaced = true;
            toast.close(READY_TOAST_ID);
        };
    }, [ownerUserId, t, year]);
}

export function AnnualRecapHost() {
    const ownerUserId = useRuntimeStore((state) => state.auth.currentUserId);

    useEffect(() => {
        startAnnualRecapWarmup(ownerUserId ?? '');
    }, [ownerUserId]);
    useReadyToast(ownerUserId ?? '');

    return (
        <>
            <AnnualRecapPrompt />
            <LazyAnnualRecapPreloader />
            <LazyAnnualRecapOverlay />
        </>
    );
}
