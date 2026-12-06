import { createContext, useContext, useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactElement } from 'react';
import { Trans } from 'react-i18next';

import type { ActivityWorldSummary } from '@/features/activity/useActivityWorldNames';
import { commands } from '@/platform/tauri/bindings';
import type {
    AnnualRecapPlace,
    AnnualRecapView
} from '@/platform/tauri/bindings';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';

import { formatRecapNumber } from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { easeOutQuart } from './annualRecapModel';

export type RecapPageProps = {
    data: AnnualRecapView;
    worlds: ReadonlyMap<string, ActivityWorldSummary>;
    photoUrls: ReadonlyMap<string, string>;
    wallThumbnails: ReadonlyMap<string, string>;
    avatarOf: (userId: string) => string;
    displayName: string;
    reducedMotion: boolean;
    waiting: boolean;
    onStart: () => void;
    onNext: () => void;
    onReplay: () => void;
    onClose: () => void;
};

const EMPHASIS = { b: <span className="ar-em" /> };
const WORLD_IMAGE_RESOLUTION = 1024;
const WALL_IMAGE_RESOLUTION = 512;

export function delay(ms: number): CSSProperties {
    return { '--ar-delay': `${ms}ms` } as CSSProperties;
}

export function RecapTrans({
    i18nKey,
    values,
    components = EMPHASIS
}: {
    i18nKey: string;
    values?: Record<string, string | number>;
    components?: Record<string, ReactElement>;
}) {
    return (
        <Trans
            ns={ANNUAL_RECAP_NS}
            i18nKey={i18nKey}
            values={values}
            components={components}
        />
    );
}

export const RecapPausedContext = createContext(false);

export function useTimeline(marks: number[], reducedMotion: boolean): number {
    const paused = useContext(RecapPausedContext);
    const [phase, setPhase] = useState(reducedMotion ? marks.length : 0);
    const played = useRef(0);
    const marksKey = marks.join(',');
    useEffect(() => {
        if (reducedMotion || !marksKey || paused) {
            return undefined;
        }
        const resumedAt = performance.now();
        const before = played.current;
        const timers = marksKey.split(',').map((mark, index) =>
            globalThis.setTimeout(
                () => {
                    setPhase((current) => Math.max(current, index + 1));
                },
                Math.max(0, Number(mark) - before)
            )
        );
        return () => {
            played.current = before + performance.now() - resumedAt;
            for (const timer of timers) {
                globalThis.clearTimeout(timer);
            }
        };
    }, [marksKey, paused, reducedMotion]);
    return phase;
}

export function sequenceMarks(
    count: number,
    startMs: number,
    stepMs: number
): number[] {
    return Array.from({ length: count }, (_, index) =>
        Math.round(startMs + index * stepMs)
    );
}

export function useCountUp(
    durationMs: number,
    delayMs: number,
    reducedMotion: boolean
): number {
    const paused = useContext(RecapPausedContext);
    const [progress, setProgress] = useState(reducedMotion ? 1 : 0);
    const played = useRef(0);
    useEffect(() => {
        if (reducedMotion || paused) {
            return undefined;
        }
        let frame = 0;
        const resumedAt = performance.now();
        const before = played.current;
        const tick = (now: number) => {
            const t =
                Math.max(0, before + now - resumedAt - delayMs) / durationMs;
            setProgress(Math.min(1, t));
            if (t < 1) {
                frame = requestAnimationFrame(tick);
            }
        };
        frame = requestAnimationFrame(tick);
        return () => {
            played.current = before + performance.now() - resumedAt;
            cancelAnimationFrame(frame);
        };
    }, [delayMs, durationMs, paused, reducedMotion]);
    return progress;
}

export function RecapCount({
    value,
    durationMs,
    delayMs,
    reducedMotion
}: {
    value: number;
    durationMs: number;
    delayMs: number;
    reducedMotion: boolean;
}) {
    const progress = useCountUp(durationMs, delayMs, reducedMotion);
    return (
        <p className="ar-mega">
            {formatRecapNumber(Math.round(value * easeOutQuart(progress)))}
        </p>
    );
}

export function worldImage(
    worlds: ReadonlyMap<string, ActivityWorldSummary>,
    worldId: string
): string {
    const url = worlds.get(worldId)?.imageUrl || '';
    return url.includes('/file/')
        ? url
        : convertFileUrlToImageUrl(url, WORLD_IMAGE_RESOLUTION);
}

export function worldName(
    worlds: ReadonlyMap<string, ActivityWorldSummary>,
    place: Pick<AnnualRecapPlace, 'worldId' | 'worldName'>
): string {
    return worlds.get(place.worldId)?.name || place.worldName || place.worldId;
}

export function useLocalWorldThumbnails(
    worldIds: string[]
): Map<string, string> | null {
    const [thumbnails, setThumbnails] = useState<Map<string, string> | null>(
        () => (worldIds.length === 0 ? new Map() : null)
    );
    const key = worldIds.join(',');
    useEffect(() => {
        if (!key) {
            return undefined;
        }
        let active = true;
        void commands
            .appWorldSummariesGet(key.split(','))
            .then((rows) => {
                if (!active) {
                    return;
                }
                const next = new Map<string, string>();
                for (const [id, row] of Object.entries(rows)) {
                    const url = convertFileUrlToImageUrl(
                        row?.imageUrl || row?.thumbnailImageUrl,
                        WALL_IMAGE_RESOLUTION
                    );
                    if (url) {
                        next.set(id, url);
                    }
                }
                setThumbnails(next);
            })
            .catch(() => {
                if (active) {
                    setThumbnails(new Map());
                }
            });
        return () => {
            active = false;
        };
    }, [key]);
    return thumbnails;
}

export function RecapImage({
    src,
    className,
    style,
    fallback
}: {
    src: string;
    className: string;
    style?: CSSProperties;
    fallback?: string;
}) {
    const [failed, setFailed] = useState('');
    if (!src || failed === src) {
        return (
            <span
                className={`${className} ar-picture-empty`}
                style={style}
                data-label={fallback || undefined}
            >
                {fallback ? (
                    <span className="ar-picture-label">{fallback}</span>
                ) : null}
            </span>
        );
    }
    return (
        <img
            className={className}
            style={style}
            src={src}
            alt=""
            decoding="sync"
            draggable={false}
            onError={() => {
                setFailed(src);
            }}
        />
    );
}

export function FullBleed({
    src,
    delayMs = 0
}: {
    src: string;
    delayMs?: number;
}) {
    return (
        <div className="ar-bleed" style={delay(delayMs)} aria-hidden="true">
            <RecapImage className="ar-bleed-image" src={src} />
            <span className="ar-bleed-shade" />
        </div>
    );
}

export type BandPerson = { key: string; name: string; userId: string };

export function PeopleBand({
    people,
    avatarOf,
    reverse
}: {
    people: BandPerson[];
    avatarOf: (userId: string) => string;
    reverse?: boolean;
}) {
    if (people.length === 0) {
        return null;
    }
    const repeated = people.length < 6 ? [...people, ...people] : people;
    return (
        <div
            className="ar-band"
            data-reverse={reverse || undefined}
            aria-hidden="true"
        >
            <div className="ar-band-track">
                {[0, 1].map((copy) =>
                    repeated.map((person, index) => (
                        <span
                            key={`${copy}-${index}-${person.key}`}
                            className="ar-person"
                        >
                            <RecapImage
                                className="ar-person-avatar"
                                src={
                                    person.userId ? avatarOf(person.userId) : ''
                                }
                            />
                            {person.name}
                        </span>
                    ))
                )}
            </div>
        </div>
    );
}
