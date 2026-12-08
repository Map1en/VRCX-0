import { useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import {
    formatRecapClock,
    formatRecapFullDate,
    formatRecapHour,
    formatRecapDay,
    formatRecapHours,
    formatRecapMonthDay,
    formatRecapNumber,
    formatRecapShortMonth,
    formatRecapTenths,
    recapDurationParts
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { easeOutQuart, EXPLORER_WORLD_COUNT } from './annualRecapModel';
import {
    delay,
    FullBleed,
    RecapImage,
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
    HOURS_CONTENT_MS,
    HOURS_COUNT_MS,
    HOURS_COUNT_SPAN_MS,
    HOURS_DAYS_MS,
    HOURS_FOOT_MS,
    HOURS_SCRIM_MS,
    HOURS_TILE_LIMIT,
    HOURS_TILES_SPAN_MS,
    HOURS_TITLE_MS,
    HOURS_UNTIL_MS,
    INTRO_LEAVE_MS,
    NEW_YEAR_LAST_MS,
    PILE_START_MS,
    pileSpreadAtMs,
    pileStepMs,
    STAY_LAST_MS
} from './annualRecapTiming';

export {
    RecapCompanionDayPage,
    RecapCompanionsPage,
    RecapFriendDayPage,
    RecapFriendsPage,
    RecapGatheringPage,
    RecapPeoplePage,
    RecapReunionPage,
    RecapRoomsPage
} from './AnnualRecapMomentPages';
export {
    RecapComebackPage,
    RecapDiscoveryPage,
    RecapPhotoStatsPage,
    RecapReelPage,
    RecapVideosPage,
    RecapWorldReturnPage
} from './AnnualRecapMorePages';
export { RecapQuartersPage } from './AnnualRecapQuartersPage';
export type { RecapPageProps } from './AnnualRecapPageKit';

const MOSAIC_LIMIT = 28;
const MONTHS = Array.from({ length: 12 }, (_, month) => month);
const PILE_X = 880;
const PILE_Y = 380;
const PILE_CARD_WIDTH = 440;
const GRID_LEFT = 96;
const GRID_RIGHT = 1184;
const GRID_TOP = 160;
const GRID_BOTTOM = 680;
const GRID_GAP = 20;
const GRID_DENSE_GAP = 8;
const GRID_LABEL = 30;
const GRID_LABELED_MAX = 24;
const GRID_MAX_CARD = 260;

export function RecapIntroPage({
    data,
    displayName,
    waiting,
    onStart,
    onNext
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const [leaving, setLeaving] = useState(false);
    const next = useRef(onNext);

    useEffect(() => {
        next.current = onNext;
    });

    useEffect(() => {
        if (!leaving) {
            return undefined;
        }
        const timer = globalThis.setTimeout(() => {
            next.current();
        }, INTRO_LEAVE_MS);
        return () => {
            globalThis.clearTimeout(timer);
        };
    }, [leaving]);

    return (
        <>
            <div
                className="ar-column ar-intro"
                data-leaving={leaving || undefined}
            >
                <p className="ar-caption ar-tint ar-rise">
                    {t('intro.kicker')}
                </p>
                <p className="ar-year ar-pop" style={delay(250)}>
                    {data.year}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(800)}>
                    {displayName
                        ? t('intro.greeting', { name: displayName })
                        : t('intro.greeting_anonymous')}
                </h2>
                <p className="ar-sub ar-rise" style={delay(1500)}>
                    {t('intro.ready', { year: data.year })}
                </p>
                <button
                    type="button"
                    className="ar-start ar-rise"
                    style={delay(2000)}
                    disabled={waiting || leaving}
                    onClick={() => {
                        onStart();
                        setLeaving(true);
                    }}
                >
                    {t('intro.start')}
                </button>
            </div>
            {!data.coversWholeYear && data.coverageStartMs ? (
                <p
                    className="ar-since ar-fade"
                    data-leaving={leaving || undefined}
                    style={delay(2400)}
                >
                    {t('hours.since', {
                        date: formatRecapFullDate(data.coverageStartMs)
                    })}
                </p>
            ) : null}
        </>
    );
}

function yearShare(data: RecapPageProps['data'], ms: number): number {
    const span =
        new Date(data.year + 1, 0, 1).getTime() -
        new Date(data.year, 0, 1).getTime();
    return Math.min(1, Math.max(0, (ms - data.fromMs) / span));
}

function tileNoise(index: number): number {
    const noise = Math.sin(index * 78.233 + 12.9898) * 43758.5453;
    return noise - Math.floor(noise);
}

function RecapWorldTiles({ urls }: { urls: string[] }) {
    if (urls.length === 0) {
        return null;
    }
    const order = Array.from({ length: HOURS_TILE_LIMIT }, (_, index) => index)
        .sort((a, b) => tileNoise(a) - tileNoise(b))
        .reduce<number[]>((ranks, tile, rank) => {
            ranks[tile] = rank;
            return ranks;
        }, []);
    return (
        <div className="ar-tiles" aria-hidden="true">
            {order.map((rank, index) => (
                <img
                    key={index}
                    className="ar-tile"
                    src={urls[rank % urls.length]}
                    alt=""
                    decoding="sync"
                    draggable={false}
                    style={{
                        animationDelay: `${Math.round(HOURS_TILES_SPAN_MS * Math.sqrt(rank / (HOURS_TILE_LIMIT - 1)))}ms`
                    }}
                />
            ))}
            <div
                className="ar-tiles-scrim ar-fade"
                style={delay(HOURS_SCRIM_MS)}
            />
        </div>
    );
}

export function RecapHoursPage({
    data,
    wallThumbnails,
    worlds,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const progress = easeOutQuart(
        useCountUp(HOURS_COUNT_SPAN_MS, HOURS_COUNT_MS, reducedMotion)
    );
    const hours = Math.round(data.totalMinutes / 60);
    const shown = Math.round(hours * progress);
    const date = data.fromMs + (data.untilMs - data.fromMs) * progress;
    const streak = data.longestStreak?.days ?? 0;
    const share = yearShare(data, date) * 100;
    const tileUrls = useMemo(
        () => [
            ...new Set([
                ...wallThumbnails.values(),
                ...data.worlds.top.map((world) =>
                    worldImage(worlds, world.worldId)
                )
            ])
        ],
        [data.worlds.top, wallThumbnails, worlds]
    );
    return (
        <>
            <RecapWorldTiles urls={tileUrls} />
            <h2
                className="ar-caption ar-tint ar-hours-title ar-rise"
                style={delay(HOURS_TITLE_MS)}
            >
                {t('hours.title', { year: data.year })}
            </h2>
            <div
                className="ar-column ar-hours-body ar-fade"
                style={delay(HOURS_CONTENT_MS)}
            >
                <p className="ar-mega">{formatRecapNumber(shown)}</p>
                <p className="ar-label">{t('hours.unit')}</p>
                <div className="ar-yearbar" aria-hidden="true">
                    <span className="ar-yearbar-head">
                        <span
                            className="ar-yearbar-share"
                            style={{
                                left: `${share}%`,
                                translate: `${-share}% 0`
                            }}
                        >
                            {t('hours.share', {
                                percent: formatRecapTenths(share)
                            })}
                        </span>
                    </span>
                    <span className="ar-yearbar-track">
                        <span
                            className="ar-yearbar-fill"
                            style={{ width: `${share}%` }}
                        />
                    </span>
                    <span className="ar-yearbar-months">
                        {MONTHS.map((month) => (
                            <span key={month}>
                                {formatRecapShortMonth(month)}
                            </span>
                        ))}
                    </span>
                </div>
                <p className="ar-sub ar-rise" style={delay(HOURS_UNTIL_MS)}>
                    <RecapTrans
                        i18nKey="hours.until"
                        values={{ date: formatRecapMonthDay(date) }}
                    />
                </p>
                {data.activeDays > 0 ? (
                    <p className="ar-sub ar-rise" style={delay(HOURS_DAYS_MS)}>
                        <RecapTrans
                            i18nKey={
                                streak > 1 ? 'hours.days_streak' : 'hours.days'
                            }
                            values={{
                                days: formatRecapNumber(data.activeDays),
                                streak: formatRecapNumber(streak)
                            }}
                        />
                    </p>
                ) : null}
                {data.lastYearMinutes !== null ? (
                    <p className="ar-sub ar-fade" style={delay(HOURS_FOOT_MS)}>
                        <RecapTrans
                            i18nKey="hours.last_year"
                            values={{
                                hours: formatRecapHours(data.lastYearMinutes)
                            }}
                        />
                    </p>
                ) : data.startHour !== null ? (
                    <p className="ar-sub ar-fade" style={delay(HOURS_FOOT_MS)}>
                        <RecapTrans
                            i18nKey="hours.start_hour"
                            values={{ hour: formatRecapHour(data.startHour) }}
                        />
                    </p>
                ) : null}
            </div>
        </>
    );
}

function RecapBridge({ i18nKey }: { i18nKey: string }) {
    return (
        <div className="ar-column ar-bridge">
            <h2 className="ar-bridge-text ar-rise">
                <RecapTrans i18nKey={i18nKey} />
            </h2>
        </div>
    );
}

export function RecapBridgeTravelPage() {
    return <RecapBridge i18nKey="bridge.travel" />;
}

export function RecapBridgePeoplePage() {
    return <RecapBridge i18nKey="bridge.people" />;
}

export function RecapBridgePhotosPage() {
    return <RecapBridge i18nKey="bridge.photos" />;
}

export function RecapNewYearPage({ data, worlds }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const visit = data.newYear;
    if (!visit) {
        return null;
    }
    const place = visit.world;
    const atMidnight = visit.startMs <= data.fromMs;
    const author = worlds.get(place.worldId)?.authorName;
    return (
        <>
            <div className="ar-dawn">
                <FullBleed src={worldImage(worlds, place.worldId)} />
            </div>
            <div className="ar-bottom">
                <p className="ar-caption ar-tint ar-rise" style={delay(1400)}>
                    {atMidnight
                        ? t('new_year.kicker', { year: data.year })
                        : t('new_year.first_day', {
                              year: data.year,
                              date: formatRecapMonthDay(visit.startMs)
                          })}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(1700)}>
                    {worldName(worlds, place)}
                </h2>
                {author ? (
                    <p
                        className="ar-small ar-rise"
                        style={delay(NEW_YEAR_LAST_MS)}
                    >
                        {t('worlds.author', { author })}
                    </p>
                ) : null}
            </div>
        </>
    );
}

export function RecapWorldsPage({
    data,
    worlds,
    wallThumbnails,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const phase = useTimeline([1600, 4200], reducedMotion);
    const featured = data.worlds.top[0];
    if (!featured) {
        return null;
    }
    const tiles = data.worlds.wall
        .filter((id) => wallThumbnails.has(id))
        .slice(0, MOSAIC_LIMIT);
    return (
        <>
            <div
                className="ar-mosaic"
                data-dim={phase >= 1 || undefined}
                aria-hidden="true"
            >
                {tiles.map((id, index) => (
                    <RecapImage
                        key={id}
                        className="ar-mosaic-tile ar-fade"
                        style={delay(index * 40)}
                        src={wallThumbnails.get(id) ?? ''}
                    />
                ))}
            </div>
            <div className="ar-left">
                <h2 className="ar-headline ar-rise">
                    <RecapTrans
                        i18nKey="worlds.distinct"
                        values={{
                            count: formatRecapNumber(data.worlds.distinctCount)
                        }}
                    />
                </h2>
                {data.worlds.distinctCount >= EXPLORER_WORLD_COUNT ? (
                    <p className="ar-sub ar-tint ar-remark" style={delay(1000)}>
                        {t('worlds.explorer')}
                    </p>
                ) : null}
                <ol className="ar-rank-list">
                    {data.worlds.top.slice(1, 3).map((world, index) => (
                        <li
                            key={world.worldId}
                            className="ar-rank-row ar-reveal"
                            data-motion="slide"
                            data-shown={phase >= 2 || undefined}
                            style={delay(index * 200)}
                        >
                            <span className="ar-rank-number">{index + 2}</span>
                            <RecapImage
                                className="ar-rank-picture"
                                src={worldImage(worlds, world.worldId)}
                            />
                            <span className="ar-rank-text">
                                <span className="ar-rank-name ar-ellipsis">
                                    {worldName(worlds, world)}
                                </span>
                                <span className="ar-small">
                                    {t('worlds.hours', {
                                        hours: formatRecapHours(world.minutes)
                                    })}
                                </span>
                            </span>
                        </li>
                    ))}
                </ol>
                {data.worlds.shift ? (
                    <p
                        className="ar-small ar-reveal"
                        data-motion="slide"
                        data-shown={phase >= 2 || undefined}
                        style={delay(600)}
                    >
                        <RecapTrans
                            i18nKey="worlds.shift"
                            values={{
                                early: worldName(
                                    worlds,
                                    data.worlds.shift.early
                                ),
                                late: worldName(worlds, data.worlds.shift.late)
                            }}
                        />
                    </p>
                ) : null}
            </div>
            <div
                className="ar-hero ar-reveal"
                data-motion="pop"
                data-shown={phase >= 1 || undefined}
            >
                <RecapImage
                    className="ar-hero-image"
                    src={worldImage(worlds, featured.worldId)}
                    fallback={worldName(worlds, featured)}
                />
                <span className="ar-rank">{t('worlds.rank', { rank: 1 })}</span>
                <span className="ar-hero-name ar-ellipsis">
                    {worldName(worlds, featured)}
                </span>
                <span className="ar-small">
                    {t('worlds.hours', {
                        hours: formatRecapHours(featured.minutes)
                    })}
                    {' · '}
                    {t('worlds.visits', {
                        count: formatRecapNumber(featured.visitCount)
                    })}
                </span>
                {data.moments.discovery?.world.worldId === featured.worldId ? (
                    <span className="ar-small ar-tint">
                        {t('worlds.discovered', {
                            date: formatRecapMonthDay(
                                data.moments.discovery.firstMs
                            )
                        })}
                    </span>
                ) : null}
            </div>
        </>
    );
}

function pileOffset(index: number): CSSProperties {
    return {
        '--ar-x': `${(((index * 53) % 9) - 4) * 16}px`,
        '--ar-y': `${(((index * 29) % 7) - 3) * 14}px`,
        '--ar-r': `${(((index * 37) % 11) - 5) * 2.4}deg`,
        zIndex: index
    } as CSSProperties;
}

type GridSlot = { x: number; y: number; width: number; height: number };

function gridSlots(count: number): GridSlot[] {
    const labeled = count <= GRID_LABELED_MAX;
    const gap = labeled ? GRID_GAP : GRID_DENSE_GAP;
    const label = labeled ? GRID_LABEL : 0;
    const columns = count <= 6 ? count : Math.ceil(Math.sqrt(count * 2));
    const rows = Math.ceil(count / Math.max(1, columns));
    const width = GRID_RIGHT - GRID_LEFT;
    const height = GRID_BOTTOM - GRID_TOP;
    const cellWidth = (width - gap * (columns - 1)) / columns;
    const cellHeight = (height - gap * (rows - 1)) / rows;
    const cardWidth = Math.min(
        cellWidth,
        ((cellHeight - label) * 4) / 3,
        GRID_MAX_CARD
    );
    const cardHeight = (cardWidth * 3) / 4;
    const rowHeight = cardHeight + label;
    const top = GRID_TOP + (height - rows * rowHeight - gap * (rows - 1)) / 2;
    return Array.from({ length: count }, (_, index) => {
        const row = Math.floor(index / columns);
        const inRow = row === rows - 1 ? count - row * columns : columns;
        const rowWidth = inRow * cardWidth + (inRow - 1) * gap;
        const left = GRID_LEFT + (width - rowWidth) / 2;
        return {
            x:
                left +
                (index - row * columns) * (cardWidth + gap) +
                cardWidth / 2,
            y: top + row * (rowHeight + gap) + cardHeight / 2,
            width: cardWidth,
            height: cardHeight
        };
    });
}

function gridOffset(slot: GridSlot): CSSProperties {
    return {
        '--ar-gx': `${slot.x - PILE_X}px`,
        '--ar-gy': `${slot.y - PILE_Y}px`,
        '--ar-gs': slot.width / PILE_CARD_WIDTH
    } as CSSProperties;
}

export function RecapWorldDayPage({
    data,
    worlds,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const day = data.moments.worldDay;
    const ids = day?.worlds ?? [];
    const phase = useTimeline(
        [
            ...sequenceMarks(ids.length, PILE_START_MS, pileStepMs(ids.length)),
            pileSpreadAtMs(ids.length)
        ],
        reducedMotion
    );
    if (!day) {
        return null;
    }
    const spread = phase > ids.length;
    const slots = gridSlots(ids.length);
    const topId = ids[Math.max(0, Math.min(phase, ids.length) - 1)];
    const title = (
        <RecapTrans
            i18nKey="world_day.title"
            values={{
                date: formatRecapDay(day.startMs),
                count: formatRecapNumber(day.count)
            }}
        />
    );
    return (
        <>
            <div
                className="ar-left ar-pile-text"
                data-away={spread || undefined}
            >
                <p className="ar-caption ar-tint ar-rise">
                    {t('world_day.kicker')}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(200)}>
                    {title}
                </h2>
                <div
                    className="ar-pile-foot"
                    data-shown={phase > 0 || undefined}
                >
                    <span className="ar-pile-count">
                        {Math.max(1, Math.min(phase, ids.length))}
                    </span>
                    <span className="ar-pile-name ar-ellipsis" key={topId}>
                        {topId ? (worlds.get(topId)?.name ?? '') : ''}
                    </span>
                </div>
            </div>
            {spread ? (
                <h2 className="ar-grid-title ar-headline ar-rise">{title}</h2>
            ) : null}
            <div
                className="ar-pile"
                data-spread={spread || undefined}
                aria-hidden="true"
            >
                {ids.map((id, index) => (
                    <div
                        key={id}
                        className="ar-pile-card"
                        data-shown={index < phase || undefined}
                        style={{
                            ...pileOffset(index),
                            ...gridOffset(slots[index])
                        }}
                    >
                        <div className="ar-pile-face">
                            <RecapImage
                                className="ar-pile-image"
                                src={worldImage(worlds, id)}
                                fallback={worlds.get(id)?.name ?? ''}
                            />
                        </div>
                    </div>
                ))}
            </div>
            {spread && ids.length <= GRID_LABELED_MAX ? (
                <div className="ar-grid-labels" aria-hidden="true">
                    {ids.map((id, index) => (
                        <span
                            key={id}
                            className="ar-grid-label ar-ellipsis"
                            style={{
                                left: slots[index].x - slots[index].width / 2,
                                top:
                                    slots[index].y +
                                    slots[index].height / 2 +
                                    6,
                                width: slots[index].width
                            }}
                        >
                            {worlds.get(id)?.name ?? ''}
                        </span>
                    ))}
                </div>
            ) : null}
        </>
    );
}

function NameWithAvatar({
    src,
    children
}: {
    src: string;
    children?: ReactNode;
}) {
    return (
        <>
            <RecapImage className="ar-inline-avatar" src={src} />
            <span className="ar-em">{children}</span>
        </>
    );
}

export function RecapStayPage({
    avatarOf,
    data,
    worlds,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const stay = data.moments.longestStay;
    const night = data.moments.lateNight;
    const duo = data.moments.duoDay;
    if (stay) {
        const duration = recapDurationParts(stay.minutes);
        return (
            <>
                <FullBleed src={worldImage(worlds, stay.world.worldId)} />
                <div className="ar-bottom">
                    <p className="ar-caption ar-tint ar-rise">
                        {t('stay.kicker')}
                    </p>
                    <RecapCount
                        value={Math.floor(stay.minutes / 60)}
                        durationMs={2400}
                        delayMs={800}
                        reducedMotion={reducedMotion}
                    />
                    <p className="ar-label">{t('stay.unit')}</p>
                    <p className="ar-sub ar-rise" style={delay(3000)}>
                        <RecapTrans
                            i18nKey="stay.detail"
                            values={{
                                date: formatRecapMonthDay(stay.startMs),
                                world: worldName(worlds, stay.world),
                                hours: duration.hours,
                                minutes: duration.minutes
                            }}
                        />
                    </p>
                    {duo ? (
                        <p className="ar-sub ar-rise" style={delay(3800)}>
                            <RecapTrans
                                i18nKey="stay.with"
                                values={{ name: duo.person.displayName }}
                                components={{
                                    b: (
                                        <NameWithAvatar
                                            src={avatarOf(duo.person.userId)}
                                        />
                                    )
                                }}
                            />
                        </p>
                    ) : night ? (
                        <p
                            className="ar-sub ar-rise"
                            style={delay(STAY_LAST_MS)}
                        >
                            <RecapTrans
                                i18nKey="stay.late"
                                values={{
                                    date: formatRecapMonthDay(night.atMs),
                                    time: formatRecapClock(night.atMs),
                                    world: worldName(worlds, night.world)
                                }}
                            />
                        </p>
                    ) : null}
                </div>
            </>
        );
    }
    if (!night) {
        return null;
    }
    return (
        <>
            <FullBleed src={worldImage(worlds, night.world.worldId)} />
            <div className="ar-bottom">
                <p className="ar-caption ar-tint ar-rise">
                    {t('stay.late_kicker')}
                </p>
                <p className="ar-clock ar-pop" style={delay(400)}>
                    {formatRecapClock(night.atMs)}
                </p>
                <p className="ar-sub ar-rise" style={delay(1200)}>
                    <RecapTrans
                        i18nKey="stay.late_only"
                        values={{
                            date: formatRecapMonthDay(night.atMs),
                            world: worldName(worlds, night.world)
                        }}
                    />
                </p>
            </div>
        </>
    );
}
