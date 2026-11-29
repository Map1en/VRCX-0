import { isRecord } from '@/shared/utils/record';

import { recordTelemetryEvent } from './telemetryEvent';

type AssistantToolErrorInput = {
    source?: string;
    args?: string;
    summary?: string;
};

const SAFE_STRING_ARG_KEYS = new Set([
    'access',
    'bucket',
    'groupBy',
    'group_by',
    'mode',
    'order',
    'period',
    'scope',
    'sort',
    'timeBound',
    'timeWindow',
    'time_bound',
    'time_window',
    'type'
]);

const TIME_PHRASE_ARG_KEYS = new Set([
    'period',
    'timeBound',
    'timeWindow',
    'time_bound',
    'time_window'
]);

const TIME_PHRASE_WORDS = new Set([
    'a',
    'ago',
    'all',
    'and',
    'couple',
    'current',
    'd',
    'day',
    'days',
    'entire',
    'ever',
    'few',
    'for',
    'from',
    'h',
    'history',
    'hour',
    'hours',
    'in',
    'last',
    'lately',
    'm',
    'minute',
    'minutes',
    'mo',
    'month',
    'months',
    'next',
    'now',
    'of',
    'one',
    'past',
    'previous',
    'recent',
    'recently',
    'since',
    'so',
    'far',
    'the',
    'this',
    'time',
    'to',
    'today',
    'until',
    'w',
    'week',
    'weekend',
    'weeks',
    'y',
    'year',
    'years',
    'yesterday'
]);

const DATE_PATTERN = /\d{4}-\d{2}(?:-\d{2})?/g;
const DATETIME_PATTERN =
    /^\d{4}-\d{2}-\d{2}[t ]\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:z|[+-]\d{2}:?\d{2})?$/;

function summarizeTimePhrase(value: string): string {
    const lowered = value.toLowerCase();
    if ((lowered.match(DATE_PATTERN)?.length ?? 0) >= 2) {
        return '<range>';
    }
    if (DATETIME_PATTERN.test(lowered)) {
        return '<datetime>';
    }
    if (/[^\x20-\x7e]/.test(value)) {
        return '<non_ascii>';
    }
    const words = lowered.split(/\s+/);
    if (words.length > 6) {
        return '<long>';
    }
    if (words.length < 2) {
        return '<text>';
    }
    return words
        .map((word) =>
            /^\d{1,4}[a-z]{0,2}$/.test(word) || TIME_PHRASE_WORDS.has(word)
                ? word
                : '<word>'
        )
        .join(' ');
}

function summarizeArgValue(key: string, value: unknown): string {
    if (value === null) {
        return 'null';
    }
    if (typeof value === 'boolean') {
        return value ? 'true' : 'false';
    }
    if (typeof value === 'number' && Number.isFinite(value)) {
        return String(value);
    }
    if (typeof value === 'string') {
        const trimmed = value.trim();
        if (
            SAFE_STRING_ARG_KEYS.has(key) &&
            /^[A-Za-z0-9_.:-]{1,32}$/.test(trimmed)
        ) {
            return trimmed;
        }
        if (TIME_PHRASE_ARG_KEYS.has(key)) {
            return summarizeTimePhrase(trimmed);
        }
        return '<text>';
    }
    if (Array.isArray(value)) {
        return '<array>';
    }
    if (typeof value === 'object') {
        return '<object>';
    }
    return '<value>';
}

function summarizeToolArgs(args?: string): string | undefined {
    if (!args?.trim()) {
        return undefined;
    }
    let parsed: unknown;
    try {
        parsed = JSON.parse(args);
    } catch {
        return 'args=<text>';
    }
    if (!isRecord(parsed)) {
        return 'args=<value>';
    }
    const entries = Object.entries(parsed)
        .sort(([left], [right]) => left.localeCompare(right))
        .slice(0, 8)
        .map(([key, value]) => `${key}=${summarizeArgValue(key, value)}`);
    return entries.length ? entries.join(', ') : undefined;
}

function classifyToolResult(summary?: string): string | undefined {
    const normalized = summary?.trim().toLowerCase();
    if (!normalized) {
        return undefined;
    }
    if (
        /\bwas not run: the response hit the output token limit\b/.test(
            normalized
        )
    ) {
        return 'truncated';
    }
    if (
        /\bwas not run: its arguments are not a valid json object\b/.test(
            normalized
        )
    ) {
        return 'malformed_args';
    }
    if (
        /\b(time(?:d)? out|timeout|deadline|elapsed)\b/.test(normalized) ||
        /\bexceeded \d+ seconds?\b/.test(normalized)
    ) {
        return 'timeout';
    }
    if (/\b(unknown tool|method not found)\b/.test(normalized)) {
        return 'invalid_tool';
    }
    if (
        /\b(invalid|malformed|bad request|schema|argument|arguments|args)\b/.test(
            normalized
        ) ||
        /\b(missing field|invalid type|unknown variant)\b/.test(normalized) ||
        /\bfailed to deserialize parameters\b/.test(normalized) ||
        /\b(unrecognized timewindow|timewindow(?:\.[a-z]+| calendar year)? must be)\b/.test(
            normalized
        )
    ) {
        return 'invalid_args';
    }
    if (
        /\brequires an active realtime vrchat session\b/.test(normalized) ||
        /\bcurrent user unknown\b/.test(normalized) ||
        /\bnot configured\b/.test(normalized)
    ) {
        return 'precondition';
    }
    if (
        /\b(not found|no match|no matching|notfound)\b/.test(normalized) ||
        /\bno\b.{0,48}\bmatched\b/.test(normalized)
    ) {
        return 'not_found';
    }
    if (/\b(database|sqlite|sql|db|connection)\b/.test(normalized)) {
        return 'db_error';
    }
    return 'error';
}

function buildToolErrorSummary(
    input: AssistantToolErrorInput
): string | undefined {
    const result = classifyToolResult(input.summary);
    const parts = [
        summarizeToolArgs(input.args),
        result ? `result=${result}` : undefined
    ].filter((part): part is string => Boolean(part));
    return parts.length ? parts.join('; ') : undefined;
}

function nullableTrimmed(value: string | undefined): string | null {
    const trimmed = value?.trim();
    return trimmed ? trimmed : null;
}

export function recordAssistantToolError(input: AssistantToolErrorInput): void {
    recordTelemetryEvent({
        type: 'assistantToolError',
        source: nullableTrimmed(input.source),
        summary: buildToolErrorSummary(input) ?? null
    });
}

export function recordAssistantTurnError(code: string, summary?: string): void {
    if (code === 'cancelled') {
        return;
    }
    recordTelemetryEvent({
        type: 'assistantTurnError',
        code,
        summary: nullableTrimmed(summary)
    });
}
