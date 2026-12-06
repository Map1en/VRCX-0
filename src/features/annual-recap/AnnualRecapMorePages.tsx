import { useMemo } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import {
    formatRecapHours,
    formatRecapMonth,
    formatRecapMonthDay,
    formatRecapNumber,
    formatRecapShortMonth
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { easeOutQuart } from './annualRecapModel';
import {
    delay,
    FullBleed,
    RecapTrans,
    sequenceMarks,
    RecapCount,
    useCountUp,
    useTimeline,
    worldImage,
    worldName,
    type RecapPageProps
} from './AnnualRecapPageKit';
import {
    BAR_START_MS,
    COMEBACK_LAST_MS,
    DISCOVERY_LAST_MS,
    PHOTO_MONTH_STEP_MS,
    PHOTO_STAMP_START_MS,
    PHOTO_STAMP_STEP_MS,
    reelMarks,
    TRACK_START_MS,
    TRACK_STEP_MS,
    WORLD_RETURN_REMARK_MS
} from './annualRecapTiming';

const REEL_TRAIL = 3;
const MONTHS = Array.from({ length: 12 }, (_, month) => month);

export function RecapReelPage({
    data,
    worlds,
    photoUrls,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const photos = useMemo(
        () => data.photoReel.filter((photo) => photoUrls.has(photo.path)),
        [data.photoReel, photoUrls]
    );
    const firstPhoto =
        data.firstPhoto && photos[0]?.path === data.firstPhoto.path
            ? data.firstPhoto
            : null;
    const months = useMemo(
        () => photos.map((photo) => Number(photo.month)),
        [photos]
    );
    const marks = useMemo(
        () => reelMarks(photos.length, !!firstPhoto),
        [firstPhoto, photos.length]
    );
    const phase = useTimeline(marks, reducedMotion);
    const done = phase >= marks.length;
    const shotMonths = new Set(months);
    const currentIndex = Math.min(phase, photos.length - 1);
    const current = photos[currentIndex];
    const trail = done
        ? photos.slice(Math.max(0, photos.length - 1 - REEL_TRAIL), -1)
        : [];
    return (
        <>
            <div className="ar-left">
                <p className="ar-caption ar-tint ar-rise">
                    {t('months.kicker', { year: data.year })}
                </p>
                {!done && current && !(firstPhoto && phase === 0) ? (
                    <div className="ar-reel-place" key={currentIndex}>
                        {current.takenMs > 0 ? (
                            <p className="ar-reel-date">
                                {formatRecapMonthDay(current.takenMs)}
                            </p>
                        ) : null}
                        {current.world ? (
                            <h2 className="ar-headline ar-reel-world">
                                {worldName(worlds, current.world)}
                            </h2>
                        ) : null}
                    </div>
                ) : null}
                {firstPhoto && phase === 0 ? (
                    <h2 className="ar-headline ar-rise" style={delay(200)}>
                        <RecapTrans
                            i18nKey={
                                firstPhoto.world
                                    ? 'months.first_at'
                                    : 'months.first'
                            }
                            values={{
                                date: formatRecapMonthDay(firstPhoto.takenMs),
                                world: firstPhoto.world
                                    ? worldName(worlds, firstPhoto.world)
                                    : ''
                            }}
                        />
                    </h2>
                ) : null}
                {done ? (
                    <h2 className="ar-headline ar-rise">
                        <RecapTrans
                            i18nKey="months.total"
                            values={{
                                count: formatRecapNumber(data.totalScreenshots)
                            }}
                        />
                    </h2>
                ) : null}
                {done ? (
                    <p className="ar-sub ar-rise" style={delay(500)}>
                        {t('months.foot')}
                    </p>
                ) : null}
            </div>
            <div
                className="ar-reel"
                data-done={done || undefined}
                aria-hidden="true"
            >
                {trail.map((photo, index) => (
                    <img
                        key={photo.path}
                        className="ar-reel-trail"
                        data-slot={index}
                        src={photoUrls.get(photo.path)}
                        alt=""
                        decoding="sync"
                        draggable={false}
                    />
                ))}
                {current ? (
                    <div
                        className="ar-reel-frame"
                        data-done={done || undefined}
                    >
                        <div className="ar-reel-window">
                            {photos.map((photo, index) => (
                                <img
                                    key={photo.path}
                                    className="ar-reel-image"
                                    data-shown={
                                        index === currentIndex || undefined
                                    }
                                    src={photoUrls.get(photo.path)}
                                    alt=""
                                    decoding="sync"
                                    draggable={false}
                                />
                            ))}
                        </div>
                        <span className="ar-reel-month" key={current.month}>
                            {formatRecapMonth(Number(current.month))}
                        </span>
                    </div>
                ) : null}
                <span className="ar-reel-months">
                    {MONTHS.map((month) => (
                        <span
                            key={month}
                            className="ar-reel-dot"
                            data-empty={!shotMonths.has(month) || undefined}
                            data-reached={
                                done ||
                                (current && month <= Number(current.month)) ||
                                undefined
                            }
                            data-current={
                                (!done &&
                                    current &&
                                    Number(current.month) === month) ||
                                undefined
                            }
                        >
                            {formatRecapShortMonth(month)}
                        </span>
                    ))}
                </span>
            </div>
        </>
    );
}

const STAMP_SPOTS = [
    { x: -60, y: -40, turn: -5 },
    { x: -230, y: 70, turn: 9 },
    { x: 200, y: -10, turn: -11 }
];

function stampJitter(path: string, salt: number): number {
    let hash = salt;
    for (const char of path) {
        hash = (hash * 31 + char.charCodeAt(0)) | 0;
    }
    return ((hash >>> 0) % 1000) / 1000 - 0.5;
}

function stampStyle(path: string, index: number): CSSProperties {
    const spot = STAMP_SPOTS[index % STAMP_SPOTS.length];
    return {
        '--ar-x': `${Math.round(spot.x + stampJitter(path, 1) * 90)}px`,
        '--ar-y': `${Math.round(spot.y + stampJitter(path, 2) * 70)}px`,
        '--ar-turn': `${(spot.turn + stampJitter(path, 3) * 8).toFixed(1)}deg`,
        '--ar-width': `${Math.round(540 + stampJitter(path, 4) * 90)}px`
    } as CSSProperties;
}

export function RecapPhotoStatsPage({
    data,
    worlds,
    photoUrls,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const months = data.photoMonths;
    const counts = months?.counts ?? [];
    const stamps = months?.photos ?? [];
    const phase = useTimeline(
        sequenceMarks(counts.length, BAR_START_MS, PHOTO_MONTH_STEP_MS),
        reducedMotion
    );
    const stamped = useTimeline(
        sequenceMarks(
            stamps.length + 1,
            PHOTO_STAMP_START_MS,
            PHOTO_STAMP_STEP_MS
        ),
        reducedMotion
    );
    const caption =
        stamped > 0 && stamped <= stamps.length ? stamps[stamped - 1] : null;
    if (!months) {
        return null;
    }
    const photoWorld = data.moments.photoWorld;
    const peak = Math.max(...counts, 1);
    const monthLine = (
        <RecapTrans
            i18nKey="photo_stats.month"
            values={{
                month: formatRecapMonth(months.busiest),
                count: formatRecapNumber(counts[months.busiest] ?? 0)
            }}
        />
    );
    return (
        <>
            <div className="ar-left">
                <p className="ar-caption ar-tint ar-rise">
                    {t('photo_stats.kicker', { year: data.year })}
                </p>
                {photoWorld ? (
                    <>
                        <h2 className="ar-headline ar-rise" style={delay(300)}>
                            <RecapTrans
                                i18nKey="photo_stats.world"
                                values={{
                                    world: worldName(worlds, photoWorld.world)
                                }}
                            />
                        </h2>
                        <p className="ar-sub ar-rise" style={delay(1000)}>
                            <RecapTrans
                                i18nKey="photo_stats.world_count"
                                values={{
                                    count: formatRecapNumber(photoWorld.count)
                                }}
                            />
                        </p>
                        <p className="ar-sub ar-rise" style={delay(2400)}>
                            {monthLine}
                        </p>
                    </>
                ) : (
                    <h2 className="ar-headline ar-rise" style={delay(300)}>
                        {monthLine}
                    </h2>
                )}
            </div>
            <ol className="ar-bubbles" aria-hidden="true">
                {counts.map((count, month) => (
                    <li
                        key={month}
                        className="ar-bubble"
                        data-focus={month === months.busiest || undefined}
                        data-idle={count === 0 || undefined}
                        data-shown={month < phase || undefined}
                    >
                        <span
                            className="ar-bubble-dot"
                            style={
                                {
                                    '--ar-size': `${count > 0 ? 24 + 84 * Math.sqrt(count / peak) : 10}px`
                                } as CSSProperties
                            }
                        />
                        <span
                            className="ar-bubble-name ar-fade"
                            style={delay(
                                BAR_START_MS +
                                    PHOTO_MONTH_STEP_MS * (counts.length - 1) +
                                    700
                            )}
                        >
                            {formatRecapShortMonth(month)}
                        </span>
                    </li>
                ))}
            </ol>
            {stamped > 0 && stamps.length > 0 ? (
                <div className="ar-stamp-scrim" aria-hidden="true" />
            ) : null}
            {stamps.slice(0, stamped).map((photo, index) => {
                const url = photoUrls.get(photo.path);
                return url ? (
                    <img
                        key={photo.path}
                        className="ar-stamp"
                        style={stampStyle(photo.path, index)}
                        src={url}
                        alt=""
                        decoding="sync"
                        draggable={false}
                    />
                ) : null;
            })}
            {caption ? (
                <p className="ar-stamp-caption" key={caption.path}>
                    {caption.world ? (
                        <RecapTrans
                            i18nKey="photo_stats.stamp_at"
                            values={{
                                date: formatRecapMonthDay(caption.takenMs),
                                world: worldName(worlds, caption.world)
                            }}
                        />
                    ) : (
                        formatRecapMonthDay(caption.takenMs)
                    )}
                </p>
            ) : null}
        </>
    );
}

export function RecapVideosPage({ data, reducedMotion }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const videos = data.videos;
    const top = videos?.top ?? [];
    const progress = useCountUp(2200, 400, reducedMotion);
    const shown = Math.round(
        (videos?.distinctCount ?? 0) * easeOutQuart(progress)
    );
    const phase = useTimeline(
        sequenceMarks(top.length, TRACK_START_MS, TRACK_STEP_MS),
        reducedMotion
    );
    if (!videos) {
        return null;
    }
    return (
        <>
            <div className="ar-left">
                <p className="ar-caption ar-tint ar-rise">
                    {t('videos.kicker', { year: data.year })}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(200)}>
                    <RecapTrans
                        i18nKey="videos.total"
                        values={{ count: formatRecapNumber(shown) }}
                    />
                </h2>
                <p
                    className="ar-sub ar-rise"
                    style={delay(TRACK_START_MS - 400)}
                >
                    {t('videos.lead')}
                </p>
            </div>
            <ol className="ar-tracks">
                {top.map((video, index) => (
                    <li
                        key={`${index}-${video.title}`}
                        className="ar-track ar-reveal"
                        data-motion="slide"
                        data-lead={index === 0 || undefined}
                        data-shown={index < phase || undefined}
                    >
                        <span className="ar-track-rank">{index + 1}</span>
                        <span className="ar-track-text">
                            <span className="ar-track-title">
                                {video.title}
                            </span>
                            <span className="ar-small">
                                {t('videos.days', {
                                    days: formatRecapNumber(video.days)
                                })}
                            </span>
                        </span>
                        {index === 0 ? (
                            <span className="ar-eq" aria-hidden="true">
                                <span />
                                <span />
                                <span />
                                <span />
                            </span>
                        ) : null}
                    </li>
                ))}
            </ol>
        </>
    );
}

export function RecapDiscoveryPage({ data, worlds }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const discovery = data.moments.discovery;
    if (!discovery) {
        return null;
    }
    return (
        <>
            <FullBleed src={worldImage(worlds, discovery.world.worldId)} />
            <div className="ar-bottom">
                <p className="ar-caption ar-tint ar-rise">
                    {t('discovery.kicker', { year: data.year })}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(300)}>
                    {worldName(worlds, discovery.world)}
                </h2>
                <p className="ar-sub ar-rise" style={delay(DISCOVERY_LAST_MS)}>
                    <RecapTrans
                        i18nKey="discovery.detail"
                        values={{
                            date: formatRecapMonthDay(discovery.firstMs),
                            visits: formatRecapNumber(discovery.visits),
                            hours: formatRecapHours(discovery.minutes)
                        }}
                    />
                </p>
            </div>
        </>
    );
}

function RecapReturn({
    image,
    imageDelayMs,
    days,
    kicker,
    unit,
    reducedMotion,
    children
}: {
    image: string | null;
    imageDelayMs?: number;
    days: number;
    kicker: string;
    unit: string;
    reducedMotion: boolean;
    children: ReactNode;
}) {
    return (
        <>
            {image ? <FullBleed src={image} delayMs={imageDelayMs} /> : null}
            <div className="ar-bottom">
                <p className="ar-caption ar-tint ar-rise">{kicker}</p>
                <RecapCount
                    value={days}
                    durationMs={1800}
                    delayMs={500}
                    reducedMotion={reducedMotion}
                />
                <p className="ar-label">{unit}</p>
                {children}
            </div>
        </>
    );
}

export function RecapComebackPage({
    data,
    worlds,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const comeback = data.moments.comeback;
    if (!comeback) {
        return null;
    }
    return (
        <RecapReturn
            image={
                comeback.world
                    ? worldImage(worlds, comeback.world.worldId)
                    : null
            }
            imageDelayMs={2400}
            days={comeback.days}
            kicker={t('comeback.kicker')}
            unit={t('comeback.unit')}
            reducedMotion={reducedMotion}
        >
            <p className="ar-sub ar-rise" style={delay(COMEBACK_LAST_MS)}>
                <RecapTrans
                    i18nKey={
                        comeback.world ? 'comeback.back_at' : 'comeback.back'
                    }
                    values={{
                        date: formatRecapMonthDay(comeback.returnMs),
                        world: comeback.world
                            ? worldName(worlds, comeback.world)
                            : ''
                    }}
                />
            </p>
        </RecapReturn>
    );
}

export function RecapWorldReturnPage({
    data,
    worlds,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const back = data.moments.worldReturn;
    if (!back) {
        return null;
    }
    return (
        <RecapReturn
            image={worldImage(worlds, back.world.worldId)}
            days={back.days}
            kicker={t('world_return.kicker')}
            unit={t('world_return.unit')}
            reducedMotion={reducedMotion}
        >
            <p className="ar-sub ar-rise" style={delay(2600)}>
                <RecapTrans
                    i18nKey="world_return.detail"
                    values={{
                        left: formatRecapMonthDay(back.leftMs),
                        date: formatRecapMonthDay(back.returnMs),
                        world: worldName(worlds, back.world)
                    }}
                />
            </p>
            <p
                className="ar-sub ar-tint ar-remark"
                style={delay(WORLD_RETURN_REMARK_MS)}
            >
                {t('world_return.memory')}
            </p>
        </RecapReturn>
    );
}
