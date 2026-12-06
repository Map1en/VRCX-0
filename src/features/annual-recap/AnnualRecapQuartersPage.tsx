import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';

import type {
    AnnualRecapQuarter,
    AnnualRecapQuarterKind
} from '@/platform/tauri/bindings';

import {
    formatRecapHour,
    formatRecapMonth,
    formatRecapTenths
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import {
    delay,
    RecapTrans,
    sequenceMarks,
    useTimeline,
    type RecapPageProps
} from './AnnualRecapPageKit';
import { BAR_START_MS, BAR_STEP_MS } from './annualRecapTiming';

const MIN_QUARTER_DAYS = 30;

const HEADLINE_KEYS: Record<AnnualRecapQuarterKind, string> = {
    quiet: 'quarters.quiet',
    busiest: 'quarters.busiest',
    startShift: 'quarters.start_shift',
    endShift: 'quarters.end_shift'
};

function quarterName(index: number): string {
    return `${formatRecapMonth(index * 3)} – ${formatRecapMonth(index * 3 + 2)}`;
}

function hoursPerDay(quarter: AnnualRecapQuarter): number {
    return quarter.minutes / 60 / Math.max(1, quarter.coveredDays);
}

function shiftHour(
    quarter: AnnualRecapQuarter | undefined,
    kind: AnnualRecapQuarterKind
): string {
    const hour = kind === 'endShift' ? quarter?.endHour : quarter?.startHour;
    return hour === null || hour === undefined ? '' : formatRecapHour(hour);
}

export function RecapQuartersPage({ data, reducedMotion }: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const rhythm = data.quarters;
    const quarters = rhythm?.quarters ?? [];
    const phase = useTimeline(
        sequenceMarks(quarters.length, BAR_START_MS, BAR_STEP_MS),
        reducedMotion
    );
    if (!rhythm) {
        return null;
    }
    const { kind, first, second } = rhythm.headline;
    const shift = kind === 'startShift' || kind === 'endShift';
    const busy = kind === 'quiet' ? second : first;
    const peak = Math.max(...quarters.map(hoursPerDay), 0.1);
    return (
        <>
            <div className="ar-left">
                <p className="ar-caption ar-tint ar-rise">
                    {t('quarters.kicker', { year: data.year })}
                </p>
                <h2 className="ar-headline ar-rise" style={delay(300)}>
                    <RecapTrans
                        i18nKey={HEADLINE_KEYS[kind]}
                        values={{
                            first: quarterName(first),
                            second: quarterName(second),
                            from: shiftHour(quarters[first], kind),
                            to: shiftHour(quarters[second], kind)
                        }}
                    />
                </h2>
                {shift ? null : (
                    <p className="ar-sub ar-rise" style={delay(1000)}>
                        <RecapTrans
                            i18nKey="quarters.per_day"
                            values={{
                                quarter: quarterName(busy),
                                hours: formatRecapTenths(
                                    hoursPerDay(quarters[busy])
                                )
                            }}
                        />
                    </p>
                )}
            </div>
            <ol className="ar-quarters" aria-hidden="true">
                {quarters.map((quarter, index) => (
                    <li
                        key={index}
                        className="ar-quarter"
                        data-focus={
                            index === first
                                ? 'first'
                                : index === second
                                  ? 'second'
                                  : undefined
                        }
                        data-thin={
                            quarter.coveredDays < MIN_QUARTER_DAYS || undefined
                        }
                        data-shown={index < phase || undefined}
                    >
                        <span className="ar-quarter-value">
                            {shift
                                ? shiftHour(quarter, kind)
                                : t('quarters.bar_hours', {
                                      hours: formatRecapTenths(
                                          hoursPerDay(quarter)
                                      )
                                  })}
                        </span>
                        <span className="ar-quarter-track">
                            <span
                                className="ar-quarter-bar"
                                style={
                                    {
                                        '--ar-fill': `${(hoursPerDay(quarter) / peak) * 100}%`
                                    } as CSSProperties
                                }
                            />
                        </span>
                        <span className="ar-quarter-name">
                            {formatRecapMonth(index * 3)}
                        </span>
                    </li>
                ))}
            </ol>
        </>
    );
}
