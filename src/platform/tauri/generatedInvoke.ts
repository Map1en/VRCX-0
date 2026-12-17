import type { InvokeOptions } from '@tauri-apps/api/core';

import { recordErrorLog } from '../../services/errorLogService';
import { notifySQLiteError } from '../../shared/sqliteErrorEvents';
import { normalizePlatformError } from './errors';
import { invokeTauri } from './invoke';
import { blockedMsBetween } from './mainThreadBlocking';
import { queueTelemetryEvent } from './telemetryQueue';

export interface CommandPromise<TResult> extends Promise<TResult> {
    catch<TResult2 = never>(
        onrejected?:
            | ((reason: Error) => TResult2 | PromiseLike<TResult2>)
            | null
    ): Promise<TResult | TResult2>;
}

const SLOW_COMMAND_MS = 200;
const SLOW_COMMAND_SETTLE_MS = 1_000;

function slowCommandName(
    command: string,
    args: Record<string, unknown> | undefined
): string {
    if (command !== 'app__game_log_query') {
        return command;
    }
    const query = args?.query;
    const kind =
        typeof query === 'object' && query !== null && 'kind' in query
            ? query.kind
            : undefined;
    if (typeof kind !== 'string' || kind === '') {
        return command;
    }
    return `${command}__${kind.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)}`;
}

function isPageVisible(): boolean {
    return (
        typeof document === 'undefined' ||
        document.visibilityState === 'visible'
    );
}

function recordSlowCommand(
    command: string,
    startedAt: number,
    visibleAtStart: boolean
): void {
    const endedAt = performance.now();
    if (
        endedAt - startedAt < SLOW_COMMAND_MS ||
        !visibleAtStart ||
        !isPageVisible()
    ) {
        return;
    }
    setTimeout(() => {
        const duration =
            endedAt - startedAt - blockedMsBetween(startedAt, endedAt);
        if (duration < SLOW_COMMAND_MS) {
            return;
        }
        queueTelemetryEvent({
            type: 'slowCommand',
            command,
            duration_ms: Math.round(duration)
        });
    }, SLOW_COMMAND_SETTLE_MS);
}

export function invoke<TReturn = unknown>(
    command: string,
    args?: Record<string, unknown>,
    options?: InvokeOptions
): CommandPromise<TReturn> {
    const startedAt = performance.now();
    const visibleAtStart = isPageVisible();
    const request = invokeTauri<TReturn>(command, args, options);
    const telemetryName = slowCommandName(command, args);
    void request.then(
        () => recordSlowCommand(telemetryName, startedAt, visibleAtStart),
        () => recordSlowCommand(telemetryName, startedAt, visibleAtStart)
    );
    return request.catch((error) => {
        const normalizedError = normalizePlatformError(
            error,
            `Tauri command failed: ${command}`
        );

        recordErrorLog('rust:command', [
            `command: ${command}`,
            normalizedError
        ]);
        notifySQLiteError(normalizedError);

        throw normalizedError;
    });
}
