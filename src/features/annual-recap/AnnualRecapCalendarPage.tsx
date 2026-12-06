import { useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';

import {
    formatRecapHour,
    formatRecapHours,
    formatRecapDay
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { calendarDots, clockMood, clockRays } from './annualRecapModel';
import { delay, RecapTrans, type RecapPageProps } from './AnnualRecapPageKit';
import {
    CAL_CLOCK_TEXT_MS,
    CAL_COL_STEP_MS,
    CAL_DOT_START_MS,
    CAL_PEAK_MS,
    CAL_RAY_STEP_MS,
    CAL_REMARK_MS,
    CAL_RING_MS,
    CAL_ROW_STEP_MS,
    CAL_STREAK_MS,
    CAL_STREAK_SPAN_MS
} from './annualRecapTiming';

const DAY_MS = 86_400_000;
const COL_GAP = 32;
const ROW_GAP = 25;
const MIN_DOT = 4;
const MAX_DOT = 22;
const RING_CENTER = 140;
const RING_INNER = 46;
const RING_REACH = 88;

export function RecapCalendarPage({ data }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const [tip, setTip] = useState<{
        left: number;
        top: number;
        label: string;
    } | null>(null);
    const peakStart = data.highlightDay?.startMs ?? null;
    const peakDay = data.days.find((day) => day.startMs === peakStart);
    const streak = data.longestStreak;
    const streakEnd = streak ? streak.startMs + streak.days * DAY_MS : 0;
    const streakStep = streak
        ? Math.min(40, CAL_STREAK_SPAN_MS / Math.max(1, streak.days))
        : 0;
    const clock = data.clock;

    return (
        <>
            <p className="ar-caption ar-tint ar-rise ar-cal-kicker">
                {t('calendar.kicker', { year: data.year })}
            </p>
            <div
                className="ar-cal"
                aria-hidden="true"
                onPointerLeave={() => {
                    setTip(null);
                }}
            >
                {calendarDots(data.days).map(
                    ({ day, month, col, weight, color }) => {
                        const size =
                            weight === null
                                ? 3
                                : MIN_DOT + (MAX_DOT - MIN_DOT) * weight;
                        const inStreak =
                            !!streak &&
                            day.startMs >= streak.startMs &&
                            day.startMs < streakEnd;
                        return (
                            <span
                                key={day.startMs}
                                className="ar-cal-dot"
                                data-idle={weight === null || undefined}
                                data-streak={inStreak || undefined}
                                data-peak={
                                    day.startMs === peakStart || undefined
                                }
                                onPointerEnter={() => {
                                    const date = formatRecapDay(day.startMs);
                                    setTip({
                                        left: col * COL_GAP,
                                        top: month * ROW_GAP,
                                        label:
                                            day.minutes > 0
                                                ? `${date} · ${t('calendar.dot_hours', { hours: formatRecapHours(day.minutes) })}`
                                                : date
                                    });
                                }}
                                style={
                                    {
                                        left: col * COL_GAP,
                                        top: month * ROW_GAP,
                                        '--ar-size': `${size}px`,
                                        '--ar-dot': color,
                                        '--ar-delay': `${CAL_DOT_START_MS + month * CAL_ROW_STEP_MS + col * CAL_COL_STEP_MS}ms`,
                                        '--ar-glow-delay': `${CAL_STREAK_MS + (streak ? Math.round(((day.startMs - streak.startMs) / DAY_MS) * streakStep) : 0)}ms`,
                                        '--ar-peak-delay': `${CAL_PEAK_MS}ms`
                                    } as CSSProperties
                                }
                            />
                        );
                    }
                )}
                {tip ? (
                    <span
                        className="ar-cal-tip"
                        style={{ left: tip.left, top: tip.top }}
                    >
                        {tip.label}
                    </span>
                ) : null}
            </div>
            {clock ? (
                <svg
                    className="ar-ring"
                    viewBox="0 0 280 280"
                    aria-hidden="true"
                >
                    <circle
                        className="ar-ring-track ar-fade"
                        style={delay(CAL_RING_MS)}
                        cx={RING_CENTER}
                        cy={RING_CENTER}
                        r={RING_INNER - 6}
                    />
                    {clockRays(clock).map(
                        ({ angle, reach: share, peak, color }, slot) => {
                            const reach = RING_INNER + 4 + RING_REACH * share;
                            return (
                                <line
                                    key={slot}
                                    className="ar-ring-ray"
                                    data-peak={peak || undefined}
                                    x1={
                                        RING_CENTER +
                                        Math.cos(angle) * RING_INNER
                                    }
                                    y1={
                                        RING_CENTER +
                                        Math.sin(angle) * RING_INNER
                                    }
                                    x2={RING_CENTER + Math.cos(angle) * reach}
                                    y2={RING_CENTER + Math.sin(angle) * reach}
                                    style={
                                        {
                                            '--ar-ray': color,
                                            '--ar-delay': `${CAL_RING_MS + slot * CAL_RAY_STEP_MS}ms`
                                        } as CSSProperties
                                    }
                                />
                            );
                        }
                    )}
                    <text
                        className="ar-ring-label ar-fade"
                        style={delay(CAL_RING_MS)}
                        x={RING_CENTER}
                        y={RING_CENTER - RING_INNER + 16}
                    >
                        24
                    </text>
                </svg>
            ) : null}
            <div className="ar-cal-notes" data-solo={!clock || undefined}>
                {peakDay ? (
                    <p className="ar-sub ar-rise" style={delay(CAL_PEAK_MS)}>
                        <RecapTrans
                            i18nKey="calendar.peak"
                            values={{
                                date: formatRecapDay(peakDay.startMs),
                                hours: formatRecapHours(peakDay.minutes)
                            }}
                        />
                    </p>
                ) : null}
                {clock ? (
                    <>
                        <h2
                            className="ar-headline ar-rise"
                            style={delay(CAL_CLOCK_TEXT_MS)}
                        >
                            <RecapTrans
                                i18nKey="calendar.clock"
                                values={{
                                    from: formatRecapHour(clock.peakStartHour),
                                    to: formatRecapHour(
                                        (clock.peakStartHour +
                                            clock.peakHours) %
                                            24
                                    )
                                }}
                            />
                        </h2>
                        <p
                            className="ar-sub ar-tint ar-remark"
                            style={delay(CAL_REMARK_MS)}
                        >
                            {t(
                                `calendar.mood.${clockMood(clock.peakStartHour, clock.peakHours)}`
                            )}
                        </p>
                    </>
                ) : null}
            </div>
        </>
    );
}
