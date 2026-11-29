import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TelemetryClientEvent } from '@/platform/tauri/bindings';

afterEach(() => {
    vi.resetModules();
    vi.clearAllMocks();
});

function mockTelemetryQueue() {
    const queueTelemetryEvent = vi.fn((event: TelemetryClientEvent) => {
        void event;
    });
    vi.doMock('@/platform/tauri/telemetryQueue', () => ({
        queueTelemetryEvent
    }));
    return { queueTelemetryEvent };
}

describe('assistant health telemetry', () => {
    it('forwards assistant tool errors with sanitized argument summaries', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'recall_encounter',
            args: JSON.stringify({
                query: 'Alice at https://example.com/world/usr_123',
                limit: 3,
                includeNonFriends: true,
                nested: { unsafe: 'wrld_secret' }
            }),
            summary:
                'tool failed for Alice in Blue Room usr_123 at https://example.com/chat'
        });

        expect(queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'assistantToolError',
            source: 'recall_encounter',
            summary:
                'includeNonFriends=true, limit=3, nested=<object>, query=<text>; result=error'
        });
    });

    it('keeps time phrase vocabulary in time window args and masks other words', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            args: JSON.stringify({
                groupBy: 'friend_world',
                timeWindow: 'Past 30 days',
                period: 'since I met Alice',
                query: 'this week'
            }),
            summary: "unrecognized timeWindow string 'Past 30 days'"
        });

        expect(queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary:
                'groupBy=friend_world, period=since <word> <word> <word>, query=<text>, timeWindow=past 30 days; result=invalid_args'
        });
    });

    it.each([
        ['2026-11-28T00:00:00+08:00', '<datetime>'],
        ['2026-11-28 00:00', '<datetime>'],
        ['2026-11-01/2026-11-29', '<range>'],
        ['from 2026-11-01 to 2026-11-29', '<range>'],
        ['最近一周', '<non_ascii>'],
        ['最近 7 天', '<non_ascii>'],
        ['all of the worlds I visited last month please', '<long>'],
        ['recently!', '<text>']
    ])(
        'reports the shape of unparseable time window %s',
        async (timeWindow, shape) => {
            const { queueTelemetryEvent } = mockTelemetryQueue();
            const mod = await import('./telemetryAssistantHealth');

            mod.recordAssistantToolError({
                source: 'search_worlds_visited',
                args: JSON.stringify({ timeWindow }),
                summary: `unrecognized timeWindow string '${timeWindow}'`
            });

            expect(queueTelemetryEvent).toHaveBeenCalledWith({
                type: 'assistantToolError',
                source: 'search_worlds_visited',
                summary: `timeWindow=${shape}; result=invalid_args`
            });
        }
    );

    it('classifies assistant tool result summaries without sending result text', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'search_worlds_visited',
            summary: 'request timed out after 30s'
        });
        mod.recordAssistantToolError({
            source: 'get_friend_profile',
            summary: 'No local-history user matched "Alice"'
        });
        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            summary: 'invalid arguments: limit must be positive'
        });
        mod.recordAssistantToolError({
            source: 'get_friend_log',
            summary: 'sqlite database is unavailable'
        });
        mod.recordAssistantToolError({
            source: 'find_user',
            summary: 'missing field `name`'
        });
        mod.recordAssistantToolError({
            source: 'get_best_time_to_playget_best_time_to_play',
            summary: 'tool error: method not found'
        });
        mod.recordAssistantToolError({
            source: 'get_activity_timeline',
            summary:
                'This tool requires an active realtime VRChat session (current user unknown).'
        });
        mod.recordAssistantToolError({
            source: 'search_friend_feed',
            summary:
                'search_friend_feed exceeded 25 seconds; narrow target, eventTypes, or timeWindow'
        });
        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            summary:
                'failed to deserialize parameters: provided string was not `true` or `false`'
        });

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(1, {
            type: 'assistantToolError',
            source: 'search_worlds_visited',
            summary: 'result=timeout'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'assistantToolError',
            source: 'get_friend_profile',
            summary: 'result=not_found'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(3, {
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary: 'result=invalid_args'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(4, {
            type: 'assistantToolError',
            source: 'get_friend_log',
            summary: 'result=db_error'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(5, {
            type: 'assistantToolError',
            source: 'find_user',
            summary: 'result=invalid_args'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(6, {
            type: 'assistantToolError',
            source: 'get_best_time_to_playget_best_time_to_play',
            summary: 'result=invalid_tool'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(7, {
            type: 'assistantToolError',
            source: 'get_activity_timeline',
            summary: 'result=precondition'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(8, {
            type: 'assistantToolError',
            source: 'search_friend_feed',
            summary: 'result=timeout'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(9, {
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary: 'result=invalid_args'
        });
    });

    it('keeps safe bucket values in tool diagnostics', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'get_activity_timeline',
            args: JSON.stringify({ bucket: 'day', utcOffsetMinutes: 600 }),
            summary: 'unknown variant `day`'
        });

        expect(queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'assistantToolError',
            source: 'get_activity_timeline',
            summary: 'bucket=day, utcOffsetMinutes=600; result=invalid_args'
        });
    });

    it('classifies time window parser failures as invalid arguments', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            summary:
                'timeWindow must be a relative string or an object with from/to bounds'
        });
        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            summary: "unrecognized timeWindow string 'the year 2026'"
        });
        mod.recordAssistantToolError({
            source: 'get_copresence_summary',
            summary: 'timeWindow calendar year must be between 1000 and 9998'
        });

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(1, {
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary: 'result=invalid_args'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary: 'result=invalid_args'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(3, {
            type: 'assistantToolError',
            source: 'get_copresence_summary',
            summary: 'result=invalid_args'
        });
    });

    it('separates truncated responses from malformed tool arguments', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantToolError({
            source: 'get_activity_timeline',
            args: '{"bucket":"mon',
            summary:
                'tool error: tool `get_activity_timeline` was not run: the response hit the output token limit, so its arguments may be cut off. Re-issue the call with complete arguments.'
        });
        mod.recordAssistantToolError({
            source: 'get_activity_timeline',
            args: "{bucket: 'month', note: 'timeout'}",
            summary:
                "tool error: tool `get_activity_timeline` was not run: its arguments are not a valid JSON object (key must be a string at line 1 column 2). Received arguments: {bucket: 'month', note: 'timeout'}. Re-issue the call with a valid JSON object."
        });

        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(1, {
            type: 'assistantToolError',
            source: 'get_activity_timeline',
            summary: 'args=<text>; result=truncated'
        });
        expect(queueTelemetryEvent).toHaveBeenNthCalledWith(2, {
            type: 'assistantToolError',
            source: 'get_activity_timeline',
            summary: 'args=<text>; result=malformed_args'
        });
    });

    it('forwards assistant turn errors and ignores user cancellations', async () => {
        const { queueTelemetryEvent } = mockTelemetryQueue();
        const mod = await import('./telemetryAssistantHealth');

        mod.recordAssistantTurnError('cancelled', 'user stopped');
        mod.recordAssistantTurnError(
            'provider_error',
            'Provider failed for usr_123 at https://example.com/chat'
        );

        expect(queueTelemetryEvent).toHaveBeenCalledOnce();
        expect(queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'assistantTurnError',
            code: 'provider_error',
            summary: 'Provider failed for usr_123 at https://example.com/chat'
        });
    });
});
