import { Dialog as DialogPrimitive } from '@base-ui/react/dialog';
import {
    ChevronLeftIcon,
    ChevronRightIcon,
    PauseIcon,
    PlayIcon,
    VolumeXIcon,
    XIcon
} from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, MouseEvent, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { AnnualRecapView } from '@/platform/tauri/bindings';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Dialog, DialogPortal } from '@/ui/shadcn/dialog';

import './annualRecap.css';
import { RecapCalendarPage } from './AnnualRecapCalendarPage';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { useImagesSettled } from './annualRecapImages';
import {
    RECAP_SHAPE_SPOTS,
    RECAP_THEMES,
    type RecapPageKey,
    type RecapShape
} from './annualRecapModel';
import {
    RecapMusic,
    recapMusicCue,
    useRecapMusicTracks
} from './AnnualRecapMusic';
import { RecapPausedContext } from './AnnualRecapPageKit';
import {
    RecapBridgePeoplePage,
    RecapBridgePhotosPage,
    RecapBridgeTravelPage,
    RecapComebackPage,
    RecapCompanionDayPage,
    RecapCompanionsPage,
    RecapDiscoveryPage,
    RecapFriendDayPage,
    RecapFriendsPage,
    RecapGatheringPage,
    RecapHoursPage,
    RecapIntroPage,
    RecapNewYearPage,
    RecapPeoplePage,
    RecapPhotoStatsPage,
    RecapQuartersPage,
    RecapReelPage,
    RecapReunionPage,
    RecapRoomsPage,
    RecapStayPage,
    RecapVideosPage,
    RecapWorldDayPage,
    RecapWorldReturnPage,
    RecapWorldsPage,
    type RecapPageProps
} from './AnnualRecapPages';
import { STAGE_WIDTH, stageScaleFor } from './annualRecapStage';
import { useAnnualRecapStore } from './annualRecapStore';
import { RecapSummaryPage } from './AnnualRecapSummaryPage';
import { recapPageDurationMs } from './annualRecapTiming';
import { releaseRecapAssets } from './annualRecapWarmup';
import { useRecapAssets } from './useRecapAssets';

const PAGE_EXIT_MS = 220;
const PREV_ZONE = 0.3;
const PRELOAD_MIN_MS = 1500;
const PRELOAD_MAX_MS = 10_000;
const EMPTY_THUMBNAILS: ReadonlyMap<string, string> = new Map();

const PAGE_COMPONENTS: Record<
    RecapPageKey,
    (props: RecapPageProps) => ReactNode
> = {
    intro: RecapIntroPage,
    hours: RecapHoursPage,
    calendar: RecapCalendarPage,
    quarters: RecapQuartersPage,
    bridgeTravel: RecapBridgeTravelPage,
    newYear: RecapNewYearPage,
    worlds: RecapWorldsPage,
    discovery: RecapDiscoveryPage,
    worldDay: RecapWorldDayPage,
    stay: RecapStayPage,
    comeback: RecapComebackPage,
    worldReturn: RecapWorldReturnPage,
    videos: RecapVideosPage,
    bridgePeople: RecapBridgePeoplePage,
    people: RecapPeoplePage,
    rooms: RecapRoomsPage,
    friendDay: RecapFriendDayPage,
    companions: RecapCompanionsPage,
    companionDay: RecapCompanionDayPage,
    reunion: RecapReunionPage,
    gathering: RecapGatheringPage,
    friends: RecapFriendsPage,
    bridgePhotos: RecapBridgePhotosPage,
    reel: RecapReelPage,
    photoStats: RecapPhotoStatsPage,
    summary: RecapSummaryPage
};

function prefersReducedMotion(): boolean {
    return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

function isInteractive(target: EventTarget | null): boolean {
    return (
        target instanceof Element &&
        !!target.closest('button, a, input, select, textarea, [role="button"]')
    );
}

function useStageScale() {
    const [element, setElement] = useState<HTMLDivElement | null>(null);
    const [scale, setScale] = useState(1);
    useEffect(() => {
        if (!element) {
            return undefined;
        }
        const update = () => {
            setScale(stageScaleFor(element.clientWidth, element.clientHeight));
        };
        update();
        const observer = new ResizeObserver(update);
        observer.observe(element);
        return () => {
            observer.disconnect();
        };
    }, [element]);
    return { ref: setElement, scale };
}

function useWindowAway(): boolean {
    const [away, setAway] = useState(
        () => document.hidden || !document.hasFocus()
    );
    useEffect(() => {
        const update = () => {
            setAway(document.hidden || !document.hasFocus());
        };
        document.addEventListener('visibilitychange', update);
        window.addEventListener('focus', update);
        window.addEventListener('blur', update);
        return () => {
            document.removeEventListener('visibilitychange', update);
            window.removeEventListener('focus', update);
            window.removeEventListener('blur', update);
        };
    }, []);
    return away;
}

function RecapShapes({ shape }: { shape: RecapShape }) {
    if (shape === 'none') {
        return null;
    }
    return (
        <div className="ar-shapes" data-shape={shape} aria-hidden="true">
            {RECAP_SHAPE_SPOTS.map((spot, index) => (
                <span
                    key={index}
                    className="ar-shape"
                    style={
                        {
                            left: `${spot.x}%`,
                            top: `${spot.y}%`,
                            width: `${spot.size}%`,
                            '--ar-turn': `${spot.turn}deg`,
                            '--ar-block': `var(--ar-c${(index % 3) + 1})`,
                            animationDelay: `${-index * 2.6}s`
                        } as CSSProperties
                    }
                />
            ))}
        </div>
    );
}

function RecapOverlayContent({
    data,
    onClose
}: {
    data: AnnualRecapView;
    onClose: () => void;
}) {
    const { t, i18n } = useTranslation(ANNUAL_RECAP_NS);
    const pages = data.pages;
    const {
        worlds,
        avatarOf,
        photoUrls,
        wallThumbnails,
        imageUrls,
        sourcesKnown
    } = useRecapAssets(data);
    const ready = useImagesSettled(imageUrls, sourcesKnown, {
        minMs: PRELOAD_MIN_MS,
        maxMs: PRELOAD_MAX_MS
    });
    const displayName = useRuntimeStore(
        (state) => state.auth.currentUserDisplayName
    );
    const [reducedMotion] = useState(prefersReducedMotion);
    const [index, setIndex] = useState(0);
    const [visit, setVisit] = useState(0);
    const [counting, setCounting] = useState(false);
    const [muted, setMuted] = useState(false);
    const musicTracks = useRecapMusicTracks();
    const [leaving, setLeaving] = useState<{
        page: RecapPageKey;
        visit: number;
    } | null>(null);
    const [userPaused, setUserPaused] = useState(false);
    const away = useWindowAway();
    const leaveTimer = useRef<ReturnType<typeof setTimeout> | undefined>(
        undefined
    );
    const { ref, scale } = useStageScale();

    const page = pages[index];
    const duration = recapPageDurationMs(page, data);
    const waiting = index === 0 && !ready;
    const paused = userPaused || away;
    const lastIndex = pages.length - 1;

    const goTo = useCallback(
        (next: number) => {
            if (waiting || next < 0 || next > lastIndex || next === index) {
                return;
            }
            globalThis.clearTimeout(leaveTimer.current);
            setLeaving(reducedMotion ? null : { page, visit });
            setIndex(next);
            setVisit((value) => value + 1);
            setCounting(false);
            leaveTimer.current = globalThis.setTimeout(() => {
                setLeaving(null);
            }, PAGE_EXIT_MS);
        },
        [index, lastIndex, page, reducedMotion, visit, waiting]
    );

    useEffect(
        () => () => {
            globalThis.clearTimeout(leaveTimer.current);
        },
        []
    );

    useEffect(() => {
        const onKeyDown = (event: KeyboardEvent) => {
            if (event.ctrlKey || event.metaKey || event.altKey) {
                return;
            }
            const onControl = isInteractive(event.target);
            if (event.key === 'ArrowRight' || event.key === 'PageDown') {
                event.preventDefault();
                goTo(index + 1);
            } else if (event.key === 'ArrowLeft' || event.key === 'PageUp') {
                event.preventDefault();
                goTo(index - 1);
            } else if (
                (event.key === ' ' || event.key === 'Enter') &&
                !onControl
            ) {
                event.preventDefault();
                goTo(index + 1);
            } else if (event.key === 'p' || event.key === 'k') {
                event.preventDefault();
                setUserPaused((value) => !value);
            } else if (event.key === 'Home') {
                event.preventDefault();
                goTo(0);
            }
        };
        window.addEventListener('keydown', onKeyDown, true);
        return () => {
            window.removeEventListener('keydown', onKeyDown, true);
        };
    }, [goTo, index]);

    const onStageClick = (event: MouseEvent<HTMLDivElement>) => {
        if (
            isInteractive(event.target) ||
            page === 'intro' ||
            page === 'summary'
        ) {
            return;
        }
        const rect = event.currentTarget.getBoundingClientRect();
        const x = (event.clientX - rect.left) / rect.width;
        goTo(x < PREV_ZONE ? index - 1 : index + 1);
    };

    const props: RecapPageProps = {
        data,
        worlds,
        photoUrls,
        wallThumbnails: wallThumbnails ?? EMPTY_THUMBNAILS,
        avatarOf,
        displayName,
        reducedMotion,
        waiting,
        onStart: () => {
            setCounting(true);
        },
        onNext: () => {
            goTo(index + 1);
        },
        onReplay: () => {
            goTo(0);
        },
        onClose
    };
    const slots = [
        ...(leaving && leaving.visit !== visit
            ? [{ ...leaving, exiting: true }]
            : []),
        { page, visit, exiting: false }
    ];
    const theme = RECAP_THEMES[page];

    return (
        <div
            className="ar-root"
            lang={i18n.resolvedLanguage}
            data-paused={paused || undefined}
            data-waiting={waiting || undefined}
            style={
                {
                    '--ar-c1': theme.colors[0],
                    '--ar-c2': theme.colors[1],
                    '--ar-c3': theme.colors[2],
                    '--ar-tint': theme.ink,
                    '--ar-half': `${(STAGE_WIDTH / 2) * scale}px`,
                    '--ar-page-exit': `${PAGE_EXIT_MS}ms`
                } as CSSProperties
            }
        >
            {musicTracks ? (
                <RecapMusic
                    cue={recapMusicCue(pages, index, counting)}
                    tracks={musicTracks}
                    playing={!paused}
                    muted={muted}
                />
            ) : null}
            <div className="ar-ambient" aria-hidden="true" />
            <div className="ar-viewport" ref={ref}>
                <div
                    className="ar-stage"
                    role="presentation"
                    style={{
                        transform: `translate(-50%, -50%) scale(${scale})`
                    }}
                    onClick={onStageClick}
                >
                    {slots.map((slot) => {
                        const Page = PAGE_COMPONENTS[slot.page];
                        return (
                            <div
                                key={slot.visit}
                                className={
                                    slot.exiting
                                        ? 'ar-page ar-page-exit'
                                        : 'ar-page ar-page-enter'
                                }
                                aria-hidden={slot.exiting || undefined}
                            >
                                <RecapShapes
                                    shape={RECAP_THEMES[slot.page].shape}
                                />
                                <RecapPausedContext.Provider value={paused}>
                                    <Page {...props} />
                                </RecapPausedContext.Provider>
                            </div>
                        );
                    })}
                    <div
                        className="ar-progress"
                        hidden={page === 'intro'}
                        role="group"
                        aria-label={t('nav.progress', {
                            current: index + 1,
                            total: pages.length
                        })}
                    >
                        {pages.map((key, position) => (
                            <button
                                key={key}
                                type="button"
                                className="ar-segment"
                                aria-label={t('nav.go_to', {
                                    page: position + 1
                                })}
                                aria-current={position === index || undefined}
                                onClick={() => {
                                    goTo(position);
                                }}
                            >
                                <span className="ar-segment-track" />
                                {position < index ||
                                (position === index && key === 'summary') ? (
                                    <span className="ar-segment-fill ar-segment-full" />
                                ) : null}
                                {position === index && duration !== null ? (
                                    <span
                                        key={page}
                                        className="ar-segment-fill"
                                        style={{
                                            animationDuration: `${duration}ms`
                                        }}
                                        onAnimationEnd={() => {
                                            goTo(index + 1);
                                        }}
                                    />
                                ) : null}
                            </button>
                        ))}
                    </div>
                    {waiting ? (
                        <span className="ar-waiting">{t('nav.preparing')}</span>
                    ) : null}
                    <div className="ar-tools">
                        <button
                            type="button"
                            className="ar-icon-button"
                            aria-label={paused ? t('nav.play') : t('nav.pause')}
                            aria-pressed={userPaused}
                            disabled={duration === null || waiting}
                            onClick={() => {
                                setUserPaused((value) => !value);
                            }}
                        >
                            {paused && duration !== null ? (
                                <PlayIcon className="size-5" />
                            ) : (
                                <PauseIcon className="size-5" />
                            )}
                        </button>
                        {musicTracks && musicTracks.size > 0 ? (
                            <button
                                type="button"
                                className="ar-icon-button"
                                aria-label={
                                    muted ? t('nav.unmute') : t('nav.mute')
                                }
                                aria-pressed={muted}
                                onClick={() => {
                                    setMuted((value) => !value);
                                }}
                            >
                                {muted ? (
                                    <VolumeXIcon className="size-5" />
                                ) : (
                                    <svg
                                        className="ar-music-eq size-5"
                                        data-still={paused || undefined}
                                        viewBox="0 0 24 24"
                                        aria-hidden="true"
                                    >
                                        <rect
                                            x="5"
                                            y="5"
                                            width="2.5"
                                            height="14"
                                            rx="1.25"
                                        />
                                        <rect
                                            x="10.75"
                                            y="5"
                                            width="2.5"
                                            height="14"
                                            rx="1.25"
                                        />
                                        <rect
                                            x="16.5"
                                            y="5"
                                            width="2.5"
                                            height="14"
                                            rx="1.25"
                                        />
                                    </svg>
                                )}
                            </button>
                        ) : null}
                    </div>
                </div>
                <button
                    type="button"
                    className="ar-icon-button ar-side"
                    data-side="prev"
                    aria-label={t('nav.prev')}
                    disabled={index === 0}
                    onClick={() => {
                        goTo(index - 1);
                    }}
                >
                    <ChevronLeftIcon className="size-5" />
                </button>
                <button
                    type="button"
                    className="ar-icon-button ar-side"
                    data-side="next"
                    aria-label={t('nav.next')}
                    disabled={index === lastIndex}
                    onClick={() => {
                        goTo(index + 1);
                    }}
                >
                    <ChevronRightIcon className="size-5" />
                </button>
            </div>
            {index === 0 ? (
                <span className="ar-hint">{t('nav.keys')}</span>
            ) : null}
            <button
                type="button"
                className="ar-icon-button ar-close"
                aria-label={t('nav.close')}
                onClick={onClose}
            >
                <XIcon className="size-5" />
            </button>
        </div>
    );
}

export function AnnualRecapOverlay() {
    const data = useAnnualRecapStore((state) => state.data);
    const setOverlayOpen = useAnnualRecapStore((state) => state.setOverlayOpen);
    const close = useCallback(() => {
        setOverlayOpen(false);
        releaseRecapAssets();
    }, [setOverlayOpen]);

    return (
        <Dialog
            open={!!data}
            disablePointerDismissal
            onOpenChange={(next) => {
                if (!next) {
                    close();
                }
            }}
        >
            <DialogPortal>
                <DialogPrimitive.Popup
                    data-vrcx-0-surface="annual-recap"
                    className="vrcx-0-app-overlay fixed z-[55] overflow-hidden outline-none"
                >
                    <DialogPrimitive.Title className="sr-only">
                        {data ? String(data.year) : ''}
                    </DialogPrimitive.Title>
                    {data ? (
                        <RecapOverlayContent data={data} onClose={close} />
                    ) : null}
                </DialogPrimitive.Popup>
            </DialogPortal>
        </Dialog>
    );
}
