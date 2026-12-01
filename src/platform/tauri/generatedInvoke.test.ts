import {
    afterEach,
    beforeEach,
    describe,
    expect,
    expectTypeOf,
    it,
    vi
} from 'vitest';

const mocks = vi.hoisted(() => ({
    invokeTauri: vi.fn(),
    normalizePlatformError: vi.fn(),
    notifySQLiteError: vi.fn(),
    queueTelemetryEvent: vi.fn(),
    recordErrorLog: vi.fn()
}));

vi.mock('../../services/errorLogService', () => ({
    recordErrorLog: mocks.recordErrorLog
}));

vi.mock('../../shared/sqliteErrorEvents', () => ({
    notifySQLiteError: mocks.notifySQLiteError
}));

vi.mock('./errors', () => ({
    normalizePlatformError: mocks.normalizePlatformError
}));

vi.mock('./invoke', () => ({
    invokeTauri: mocks.invokeTauri
}));

vi.mock('./telemetryQueue', () => ({
    queueTelemetryEvent: mocks.queueTelemetryEvent
}));

import { invoke } from './generatedInvoke';
import { noteLongAnimationFrame } from './mainThreadBlocking';

async function settleSlowCommand(
    command: string,
    args?: Record<string, unknown>
) {
    await invoke(command, args);
    await Promise.resolve();
    vi.advanceTimersByTime(1_000);
}

describe('generatedInvoke', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        vi.useFakeTimers();
    });

    afterEach(() => {
        vi.useRealTimers();
        vi.unstubAllGlobals();
    });

    it('returns successful command results without error side effects', async () => {
        mocks.invokeTauri.mockResolvedValue({ ok: true });

        await expect(invoke('app__example')).resolves.toEqual({ ok: true });
        expect(mocks.recordErrorLog).not.toHaveBeenCalled();
        expect(mocks.notifySQLiteError).not.toHaveBeenCalled();
    });

    it('types command promise rejections as Error', () => {
        type RejectionHandler = NonNullable<
            Parameters<ReturnType<typeof invoke>['catch']>[0]
        >;
        type Rejection = Parameters<RejectionHandler>[0];

        expectTypeOf<Rejection>().toEqualTypeOf<Error>();
    });

    it('notifies SQLite listeners and rethrows the normalized IPC error', async () => {
        const rawError = new Error('database is locked');
        const normalizedError = new Error(
            'Tauri command failed: app__example: database is locked'
        );
        mocks.invokeTauri.mockRejectedValue(rawError);
        mocks.normalizePlatformError.mockReturnValue(normalizedError);

        await expect(invoke('app__example')).rejects.toBe(normalizedError);
        expect(mocks.normalizePlatformError).toHaveBeenCalledWith(
            rawError,
            'Tauri command failed: app__example'
        );
        expect(mocks.recordErrorLog).toHaveBeenCalledWith('rust:command', [
            'command: app__example',
            normalizedError
        ]);
        expect(mocks.notifySQLiteError).toHaveBeenCalledWith(normalizedError);
    });

    it('reports commands that take at least 200ms as slow command telemetry', async () => {
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(1_000).mockReturnValueOnce(1_350.4);
        mocks.invokeTauri.mockResolvedValue(null);

        await settleSlowCommand('app__example');

        expect(mocks.queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'slowCommand',
            command: 'app__example',
            duration_ms: 350
        });
        now.mockRestore();
    });

    it('reports slow game log queries under their query kind', async () => {
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(0).mockReturnValueOnce(900);
        mocks.invokeTauri.mockResolvedValue(null);

        await settleSlowCommand('app__game_log_query', {
            query: {
                kind: 'previousDisplayNamesByUserId',
                params: { userId: 'usr_a' }
            }
        });

        expect(mocks.queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'slowCommand',
            command: 'app__game_log_query__previous_display_names_by_user_id',
            duration_ms: 900
        });
        now.mockRestore();
    });

    it('subtracts main thread blocking from slow command durations', async () => {
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(10_000).mockReturnValueOnce(11_000);
        mocks.invokeTauri.mockResolvedValue(null);
        noteLongAnimationFrame(9_900, 400);
        noteLongAnimationFrame(10_500, 200);

        await settleSlowCommand('app__example');

        expect(mocks.queueTelemetryEvent).toHaveBeenCalledWith({
            type: 'slowCommand',
            command: 'app__example',
            duration_ms: 500
        });
        now.mockRestore();
    });

    it('drops slow commands that were mostly main thread blocking', async () => {
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(20_000).mockReturnValueOnce(21_000);
        mocks.invokeTauri.mockResolvedValue(null);
        noteLongAnimationFrame(20_100, 850);

        await settleSlowCommand('app__example');

        expect(mocks.queueTelemetryEvent).not.toHaveBeenCalled();
        now.mockRestore();
    });

    it('drops slow commands while the window is hidden', async () => {
        vi.stubGlobal('document', { visibilityState: 'hidden' });
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(30_000).mockReturnValueOnce(31_000);
        mocks.invokeTauri.mockResolvedValue(null);

        await settleSlowCommand('app__example');

        expect(mocks.queueTelemetryEvent).not.toHaveBeenCalled();
        now.mockRestore();
    });

    it('does not report fast commands', async () => {
        const now = vi.spyOn(performance, 'now');
        now.mockReturnValueOnce(0).mockReturnValueOnce(150);
        mocks.invokeTauri.mockResolvedValue(null);

        await settleSlowCommand('app__example');

        expect(mocks.queueTelemetryEvent).not.toHaveBeenCalled();
        now.mockRestore();
    });
});
