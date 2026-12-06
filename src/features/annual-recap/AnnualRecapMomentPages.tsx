import { useMemo } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type {
    AnnualRecapCompanion,
    AnnualRecapView
} from '@/platform/tauri/bindings';

import {
    formatRecapFullDate,
    formatRecapDay,
    formatRecapHours,
    formatRecapMonthDay,
    formatRecapNumber,
    formatRecapWeekday
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import {
    leadingRoom,
    peopleClosingKey,
    roomSegments
} from './annualRecapModel';
import {
    delay,
    FullBleed,
    PeopleBand,
    RecapCount,
    RecapImage,
    RecapTrans,
    worldImage,
    worldName,
    type BandPerson,
    type RecapPageProps
} from './AnnualRecapPageKit';
import {
    COMPANION_DAY_REMARK_MS,
    COMPANION_FIRST_MS,
    COMPANION_OTHER_STEP_MS,
    COMPANION_OTHERS_LIMIT,
    COMPANION_OTHERS_MS,
    COMPANION_SECOND_MS,
    FRIEND_DAY_AVATAR_START_MS,
    FRIEND_DAY_AVATAR_STEP_MS,
    FRIENDS_REMARK_MS,
    GATHERING_CARD_START_MS,
    GATHERING_CARD_STEP_MS,
    PEOPLE_CROWDED_MS,
    PEOPLE_REMARK_MS,
    REUNION_REMARK_MS,
    ROOMS_BAR_MS,
    ROOMS_CLOSING_MS,
    ROOMS_LEGEND_MS
} from './annualRecapTiming';

const BAND_LIMIT = 20;
const CIRCLE_LIMIT = 12;
const CIRCLE_SPREAD_LIMIT = 8;

const DRIFT_COLUMNS = 5;
const DRIFT_MIN_PER_COLUMN = 4;

function encounterBand(data: AnnualRecapView): BandPerson[] {
    const known = new Map<string, BandPerson>();
    for (const person of [...data.people.companions, ...data.people.regulars]) {
        known.set(person.userId, {
            key: person.userId,
            name: person.displayName,
            userId: person.userId
        });
    }
    return [...known.values()].slice(0, BAND_LIMIT);
}

function SplitBands({
    people,
    avatarOf,
    children
}: {
    people: BandPerson[];
    avatarOf: (userId: string) => string;
    children: ReactNode;
}) {
    const half = Math.ceil(people.length / 2);
    return (
        <>
            <div className="ar-band-slot" data-at="top">
                <PeopleBand
                    people={people.slice(0, half)}
                    avatarOf={avatarOf}
                />
            </div>
            {children}
            <div className="ar-band-slot" data-at="bottom">
                <PeopleBand
                    people={people.slice(half)}
                    avatarOf={avatarOf}
                    reverse
                />
            </div>
        </>
    );
}

export function RecapPeoplePage({
    avatarOf,
    data,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const people = useMemo(() => encounterBand(data), [data]);
    const crowded = data.moments.crowdedDay;
    const closing = peopleClosingKey(data.people.encountered);
    return (
        <SplitBands people={people} avatarOf={avatarOf}>
            <div className="ar-column">
                <p className="ar-caption ar-tint ar-rise">
                    {t('people.kicker', { year: data.year })}
                </p>
                <RecapCount
                    value={data.people.encountered}
                    durationMs={3200}
                    delayMs={500}
                    reducedMotion={reducedMotion}
                />
                <p className="ar-label">{t('people.unit')}</p>
                {data.people.newFaces !== null ? (
                    <p className="ar-sub ar-rise" style={delay(3800)}>
                        {t('people.new_faces', {
                            count: formatRecapNumber(data.people.newFaces)
                        })}
                    </p>
                ) : null}
                {crowded ? (
                    <p
                        className="ar-sub ar-rise"
                        style={delay(PEOPLE_CROWDED_MS)}
                    >
                        <RecapTrans
                            i18nKey="people.crowded"
                            values={{
                                date: formatRecapDay(crowded.startMs),
                                count: formatRecapNumber(crowded.count)
                            }}
                        />
                    </p>
                ) : null}
                {closing ? (
                    <p
                        className="ar-sub ar-tint ar-remark"
                        style={delay(PEOPLE_REMARK_MS)}
                    >
                        {t(closing)}
                    </p>
                ) : null}
            </div>
        </SplitBands>
    );
}

export function RecapRoomsPage({ data }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const segments = useMemo(
        () => (data.rooms ? roomSegments(data.rooms) : []),
        [data.rooms]
    );
    const lead = leadingRoom(segments);
    if (!lead) {
        return null;
    }
    return (
        <div className="ar-column ar-rooms">
            <p className="ar-caption ar-tint ar-rise">
                {t('rooms.kicker', { year: data.year })}
            </p>
            <h2 className="ar-headline ar-rise" style={delay(200)}>
                <RecapTrans
                    i18nKey={`rooms.title.${lead.kind}`}
                    values={{ percent: lead.percent }}
                />
            </h2>
            <div className="ar-room-bar" style={delay(ROOMS_BAR_MS)}>
                {segments.map((segment) => (
                    <span
                        key={segment.kind}
                        className="ar-room-segment"
                        data-kind={segment.kind}
                        data-lead={segment.kind === lead.kind || undefined}
                        style={{ flexGrow: segment.minutes }}
                    />
                ))}
            </div>
            <ul
                className="ar-room-legend ar-rise"
                style={delay(ROOMS_LEGEND_MS)}
            >
                {segments.map((segment) => (
                    <li key={segment.kind} className="ar-room-legend-item">
                        <span
                            className="ar-room-dot"
                            data-kind={segment.kind}
                        />
                        {t(`rooms.label.${segment.kind}`)}
                        <span className="ar-room-percent">
                            {segment.percent}%
                        </span>
                    </li>
                ))}
            </ul>
            <p
                className="ar-sub ar-tint ar-remark"
                style={delay(ROOMS_CLOSING_MS)}
            >
                {t(`rooms.closing.${lead.kind}`)}
            </p>
        </div>
    );
}

function ChampionCard({
    person,
    label,
    avatarOf,
    delayMs,
    children
}: {
    person: AnnualRecapCompanion;
    label: string;
    avatarOf: (userId: string) => string;
    delayMs: number;
    children: ReactNode;
}) {
    return (
        <div className="ar-champion ar-pop" style={delay(delayMs)}>
            <RecapImage
                className="ar-champion-avatar"
                src={avatarOf(person.userId)}
            />
            <div className="ar-champion-text">
                <span className="ar-caption ar-tint">{label}</span>
                <span className="ar-champion-name ar-ellipsis">
                    {person.displayName}
                </span>
                {children}
            </div>
        </div>
    );
}

export function RecapCompanionsPage({
    avatarOf,
    data,
    worlds
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const longest = data.people.companions[0];
    const frequent = data.people.frequent[0] ?? longest;
    if (!longest || !frequent) {
        return null;
    }
    const same = frequent.userId === longest.userId;
    const others = data.people.companions.slice(1, 1 + COMPANION_OTHERS_LIMIT);
    const met = data.people.firstMet;
    const metLine = (person: AnnualRecapCompanion) =>
        met && met.userId === person.userId ? (
            <span className="ar-small">
                <RecapTrans
                    i18nKey={met.world ? 'companions.met_at' : 'companions.met'}
                    values={{
                        date: formatRecapFullDate(met.atMs),
                        world: met.world ? worldName(worlds, met.world) : ''
                    }}
                />
            </span>
        ) : null;
    const daysLine = (
        <span className="ar-sub">
            <RecapTrans
                i18nKey="companions.days"
                values={{ days: formatRecapNumber(frequent.coDays) }}
            />
        </span>
    );
    const timeLine = (
        <span className="ar-sub">
            <RecapTrans
                i18nKey="companions.time"
                values={{ hours: formatRecapHours(longest.minutes) }}
            />
        </span>
    );
    return (
        <div className="ar-champions-page">
            <div className="ar-champions-head">
                <p className="ar-caption ar-tint ar-rise">
                    {t('companions.kicker', { year: data.year })}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(200)}>
                    {t('companions.title')}
                </h2>
            </div>
            <div className="ar-champions" data-same={same || undefined}>
                {same ? (
                    <ChampionCard
                        person={longest}
                        label={t('companions.both_label')}
                        avatarOf={avatarOf}
                        delayMs={COMPANION_FIRST_MS}
                    >
                        {daysLine}
                        {timeLine}
                        {metLine(longest)}
                    </ChampionCard>
                ) : (
                    <>
                        <ChampionCard
                            person={frequent}
                            label={t('companions.days_label')}
                            avatarOf={avatarOf}
                            delayMs={COMPANION_FIRST_MS}
                        >
                            {daysLine}
                            {metLine(frequent)}
                        </ChampionCard>
                        <ChampionCard
                            person={longest}
                            label={t('companions.time_label')}
                            avatarOf={avatarOf}
                            delayMs={COMPANION_SECOND_MS}
                        >
                            {timeLine}
                            {metLine(longest)}
                        </ChampionCard>
                    </>
                )}
            </div>
            {others.length > 0 ? (
                <div className="ar-champions-others">
                    <p
                        className="ar-small ar-rise"
                        style={delay(COMPANION_OTHERS_MS)}
                    >
                        {t('companions.others')}
                    </p>
                    <ol className="ar-champions-others-row">
                        {others.map((person, index) => (
                            <li
                                key={person.userId}
                                className="ar-champions-other ar-pop"
                                style={delay(
                                    COMPANION_OTHERS_MS +
                                        200 +
                                        index * COMPANION_OTHER_STEP_MS
                                )}
                            >
                                <span className="ar-champions-rank">
                                    {index + 2}
                                </span>
                                <RecapImage
                                    className="ar-deck-chip-avatar"
                                    src={avatarOf(person.userId)}
                                />
                                <span className="ar-champions-other-text">
                                    <span className="ar-champions-other-name ar-ellipsis">
                                        {person.displayName}
                                    </span>
                                    <span className="ar-small">
                                        {t('companions.hours', {
                                            hours: formatRecapHours(
                                                person.minutes
                                            )
                                        })}
                                    </span>
                                </span>
                            </li>
                        ))}
                    </ol>
                </div>
            ) : null}
        </div>
    );
}

export function RecapCompanionDayPage({
    data,
    worlds,
    avatarOf
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const day = data.moments.companionDay;
    if (!day) {
        return null;
    }
    const addedThisYear =
        day.addedMs !== null &&
        day.addedMs >= data.fromMs &&
        day.addedMs < data.toMs;
    return (
        <>
            <div className="ar-duo" aria-hidden="true">
                {[0, 1, 2].map((ring) => (
                    <span
                        key={ring}
                        className="ar-duo-ring"
                        style={delay(ring * 900)}
                    />
                ))}
                <RecapImage
                    className="ar-duo-avatar ar-pop"
                    style={delay(300)}
                    src={avatarOf(day.userId)}
                />
            </div>
            <div className="ar-left" data-side="right">
                <p className="ar-caption ar-tint ar-rise">
                    {formatRecapDay(day.startMs)}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(1000)}>
                    <RecapTrans
                        i18nKey="companion_day.title"
                        values={{
                            name: day.displayName,
                            hours: formatRecapHours(day.minutes)
                        }}
                    />
                </h2>
                {day.world ? (
                    <p className="ar-sub ar-rise" style={delay(1800)}>
                        <RecapTrans
                            i18nKey="companion_day.world"
                            values={{ world: worldName(worlds, day.world) }}
                        />
                    </p>
                ) : null}
                {addedThisYear && day.addedMs !== null ? (
                    <p className="ar-small ar-rise" style={delay(2400)}>
                        {t('companion_day.added', {
                            date: formatRecapMonthDay(day.addedMs)
                        })}
                    </p>
                ) : null}
                <p
                    className="ar-sub ar-tint ar-remark"
                    style={delay(COMPANION_DAY_REMARK_MS)}
                >
                    {t('companion_day.important')}
                </p>
            </div>
        </>
    );
}

export function RecapFriendDayPage({ avatarOf, data, worlds }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const burst = data.moments.friendBurst;
    if (!burst) {
        return null;
    }
    const shown = burst.people.slice(0, CIRCLE_LIMIT);
    const hidden = Math.max(burst.count, burst.people.length) - shown.length;
    return (
        <>
            {burst.metWorld ? (
                <FullBleed src={worldImage(worlds, burst.metWorld.worldId)} />
            ) : null}
            <div className="ar-bottom">
                <p className="ar-caption ar-tint ar-rise">
                    {t('friend_day.kicker')}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(300)}>
                    <RecapTrans
                        i18nKey="friend_day.title"
                        values={{
                            date: formatRecapDay(burst.startMs),
                            count: formatRecapNumber(burst.count)
                        }}
                    />
                </h2>
                {burst.metWorld && burst.metCount > 0 ? (
                    <p className="ar-sub ar-rise" style={delay(1000)}>
                        <RecapTrans
                            i18nKey="friend_day.met"
                            values={{
                                count: formatRecapNumber(burst.metCount),
                                world: worldName(worlds, burst.metWorld)
                            }}
                        />
                    </p>
                ) : null}
                {burst.worldCount > 1 ? (
                    <p className="ar-small ar-rise" style={delay(1300)}>
                        {t('friend_day.worlds', {
                            count: formatRecapNumber(burst.worldCount)
                        })}
                    </p>
                ) : null}
                <ol
                    className="ar-deck-row ar-circle-row"
                    data-dense={shown.length > CIRCLE_SPREAD_LIMIT || undefined}
                >
                    {shown.map((person, index) => (
                        <li
                            key={person.userId}
                            className="ar-deck-chip ar-pop"
                            style={delay(
                                FRIEND_DAY_AVATAR_START_MS +
                                    index * FRIEND_DAY_AVATAR_STEP_MS
                            )}
                        >
                            <RecapImage
                                className="ar-deck-chip-avatar"
                                src={avatarOf(person.userId)}
                            />
                        </li>
                    ))}
                    {hidden > 0 ? (
                        <li
                            className="ar-deck-chip ar-deck-more ar-pop"
                            style={delay(
                                FRIEND_DAY_AVATAR_START_MS +
                                    shown.length * FRIEND_DAY_AVATAR_STEP_MS
                            )}
                        >
                            +{formatRecapNumber(hidden)}
                        </li>
                    ) : null}
                </ol>
            </div>
        </>
    );
}

function driftColumns(people: { userId: string }[]): string[][] {
    if (people.length === 0) {
        return [];
    }
    const total = Math.max(people.length, DRIFT_COLUMNS * DRIFT_MIN_PER_COLUMN);
    const columns: string[][] = Array.from({ length: DRIFT_COLUMNS }, () => []);
    for (let index = 0; index < total; index += 1) {
        columns[index % DRIFT_COLUMNS].push(
            people[index % people.length].userId
        );
    }
    return columns;
}

export function RecapFriendsPage({
    avatarOf,
    data,
    reducedMotion
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const columns = useMemo(
        () => driftColumns(data.people.newFriendPeople),
        [data.people.newFriendPeople]
    );
    const { yearStart, yearEnd } = data.people.friendCount;
    return (
        <>
            <div className="ar-drift" aria-hidden="true">
                {columns.map((column, index) => (
                    <div
                        key={index}
                        className="ar-drift-column"
                        style={
                            {
                                animationDuration: `${36 + (index % 3) * 8}s`,
                                animationDelay: `${-index * 7}s`
                            } as CSSProperties
                        }
                    >
                        {[0, 1].map((copy) =>
                            column.map((userId, position) => (
                                <RecapImage
                                    key={`${copy}-${position}`}
                                    className="ar-drift-avatar"
                                    src={avatarOf(userId)}
                                />
                            ))
                        )}
                    </div>
                ))}
            </div>
            <div className="ar-column">
                <p className="ar-caption ar-tint ar-rise">
                    {t('friends.kicker', { year: data.year })}
                </p>
                <RecapCount
                    value={data.people.newFriends}
                    durationMs={2400}
                    delayMs={500}
                    reducedMotion={reducedMotion}
                />
                <p className="ar-label">{t('friends.unit')}</p>
                {yearStart !== null && yearStart !== yearEnd ? (
                    <p className="ar-sub ar-rise" style={delay(3400)}>
                        <RecapTrans
                            i18nKey="friends.total"
                            values={{
                                from: formatRecapNumber(yearStart),
                                to: formatRecapNumber(yearEnd)
                            }}
                        />
                    </p>
                ) : null}
                <p
                    className="ar-sub ar-tint ar-remark"
                    style={delay(FRIENDS_REMARK_MS)}
                >
                    {t('friends.closing')}
                </p>
            </div>
        </>
    );
}

export function RecapGatheringPage({ data, worlds }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const [gathering, ...others] = data.moments.gatherings;
    if (!gathering) {
        return null;
    }
    return (
        <>
            <FullBleed
                src={
                    gathering.world
                        ? worldImage(worlds, gathering.world.worldId)
                        : ''
                }
            />
            <div
                className="ar-bottom"
                data-narrow={others.length > 0 || undefined}
            >
                <p className="ar-caption ar-tint ar-rise">
                    {t('gathering.kicker')}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(300)}>
                    <RecapTrans
                        i18nKey="gathering.title"
                        values={{ group: gathering.groupName }}
                    />
                </h2>
                <p className="ar-sub ar-rise" style={delay(1200)}>
                    <RecapTrans
                        i18nKey="gathering.detail"
                        values={{
                            visits: formatRecapNumber(gathering.visits),
                            hours: formatRecapHours(gathering.minutes)
                        }}
                    />
                </p>
                {gathering.weekday !== null ? (
                    <p className="ar-small ar-rise" style={delay(1900)}>
                        <RecapTrans
                            i18nKey="gathering.weekly"
                            values={{
                                weekday: formatRecapWeekday(gathering.weekday)
                            }}
                        />
                    </p>
                ) : gathering.world ? (
                    <p className="ar-small ar-rise" style={delay(1900)}>
                        {t('gathering.world', {
                            world: worldName(worlds, gathering.world)
                        })}
                    </p>
                ) : null}
            </div>
            {others.length > 0 ? (
                <ol className="ar-side-cards">
                    {others.map((other, index) => (
                        <li
                            key={other.groupName}
                            className="ar-side-card ar-pop"
                            style={delay(
                                GATHERING_CARD_START_MS +
                                    index * GATHERING_CARD_STEP_MS
                            )}
                        >
                            <RecapImage
                                className="ar-side-card-image"
                                src={
                                    other.world
                                        ? worldImage(
                                              worlds,
                                              other.world.worldId
                                          )
                                        : ''
                                }
                            />
                            <span className="ar-side-card-text">
                                <span className="ar-side-card-name ar-ellipsis">
                                    {other.groupName}
                                </span>
                                <span className="ar-small">
                                    {t('gathering.hours', {
                                        hours: formatRecapHours(other.minutes)
                                    })}
                                </span>
                            </span>
                        </li>
                    ))}
                </ol>
            ) : null}
        </>
    );
}

export function RecapReunionPage({ avatarOf, data, worlds }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const reunion = data.moments.reunion;
    if (!reunion) {
        return null;
    }
    return (
        <>
            {reunion.world ? (
                <FullBleed src={worldImage(worlds, reunion.world.worldId)} />
            ) : null}
            <div className="ar-bottom">
                <RecapImage
                    className="ar-reunion-avatar ar-pop"
                    src={avatarOf(reunion.userId)}
                />
                <p className="ar-caption ar-tint ar-rise" style={delay(600)}>
                    {formatRecapMonthDay(reunion.returnMs)}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(1000)}>
                    <RecapTrans
                        i18nKey="reunion.title"
                        values={{
                            days: formatRecapNumber(reunion.days),
                            name: reunion.displayName
                        }}
                    />
                </h2>
                {reunion.world ? (
                    <p className="ar-sub ar-rise" style={delay(1800)}>
                        <RecapTrans
                            i18nKey="reunion.world"
                            values={{ world: worldName(worlds, reunion.world) }}
                        />
                    </p>
                ) : null}
                <p
                    className="ar-sub ar-tint ar-remark"
                    style={delay(REUNION_REMARK_MS)}
                >
                    {t('reunion.missed')}
                </p>
            </div>
        </>
    );
}
