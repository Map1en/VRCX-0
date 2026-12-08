import { formatDateTime } from '@/lib/dateTime';
import i18n from '@/services/i18nService';

import { recapDayDate } from './annualRecapModel';

export function formatRecapNumber(value: number): string {
    return new Intl.NumberFormat(i18n.resolvedLanguage || i18n.language).format(
        Math.round(value)
    );
}

export function formatRecapCount(value: number): string {
    return new Intl.NumberFormat(i18n.resolvedLanguage || i18n.language, {
        useGrouping: false
    }).format(Math.round(value));
}

export function formatRecapTenths(value: number): string {
    return new Intl.NumberFormat(i18n.resolvedLanguage || i18n.language, {
        maximumFractionDigits: 1
    }).format(value);
}

export function formatRecapHours(minutes: number): string {
    return formatRecapNumber(minutes / 60);
}

export function formatRecapMonthDay(ms: number): string {
    return formatDateTime(ms, { month: 'long', day: 'numeric' });
}

export function formatRecapDay(dayStartMs: number): string {
    return formatRecapMonthDay(recapDayDate(dayStartMs).getTime());
}

export function formatRecapFullDate(ms: number): string {
    return formatDateTime(ms, {
        year: 'numeric',
        month: 'long',
        day: 'numeric'
    });
}

export function formatRecapClock(ms: number): string {
    return formatDateTime(ms, { hour: 'numeric', minute: '2-digit' });
}

export function formatRecapMonth(month: number): string {
    return formatDateTime(new Date(2000, month, 1), { month: 'long' });
}

export function formatRecapShortMonth(month: number): string {
    return formatDateTime(new Date(2000, month, 1), { month: 'short' });
}

export function formatRecapWeekday(weekday: number): string {
    return formatDateTime(new Date(2000, 0, 2 + weekday), { weekday: 'long' });
}

export function formatRecapHour(hour: number): string {
    return `${String(hour).padStart(2, '0')}:00`;
}

export function recapDurationParts(minutes: number): {
    hours: number;
    minutes: number;
} {
    const rounded = Math.round(minutes);
    return { hours: Math.floor(rounded / 60), minutes: rounded % 60 };
}
