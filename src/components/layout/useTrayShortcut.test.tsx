// @vitest-environment jsdom

import { act, renderHook, waitFor } from '@testing-library/react';
import type { PropsWithChildren } from 'react';
import { MemoryRouter, useNavigate } from 'react-router';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

const mocks = vi.hoisted(() => ({
    takeStartupFailure: vi.fn(),
    addToast: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appTakeTrayShortcutStartupFailure: mocks.takeStartupFailure }
}));
vi.mock('@/services/trayShortcutService', () => ({
    initializeTrayShortcut: () => Promise.resolve()
}));
vi.mock('@/services/toastService', () => ({
    toast: { add: mocks.addToast }
}));
vi.mock('@/services/windowModeService', () => ({
    runAfterRestoringNormalWindow: (action: () => void) => action()
}));
vi.mock('react-i18next', () => ({
    useTranslation: () => ({ t: (key: string) => key })
}));

import { useTrayShortcut } from './useTrayShortcut';

const runtimeState = useRuntimeStore.getState();
const sessionState = useSessionStore.getState();

beforeEach(() => {
    mocks.takeStartupFailure.mockReset().mockResolvedValue(true);
    mocks.addToast.mockReset();
    useRuntimeStore.setState({
        hostCapabilities: {
            ...runtimeState.hostCapabilities,
            platform: 'windows'
        }
    });
    useSessionStore.setState({ sessionPhase: 'ready' });
});

afterEach(() => {
    useRuntimeStore.setState(runtimeState, true);
    useSessionStore.setState(sessionState, true);
});

it('reports a startup failure once however often the page changes', async () => {
    const { result } = renderHook(
        () => {
            useTrayShortcut();
            return useNavigate();
        },
        {
            wrapper: ({ children }: PropsWithChildren) => (
                <MemoryRouter>{children}</MemoryRouter>
            )
        }
    );
    await waitFor(() => expect(mocks.addToast).toHaveBeenCalledOnce());

    await act(async () => {
        await result.current('/feed');
    });
    await act(async () => {
        await result.current('/game-log');
    });

    expect(mocks.takeStartupFailure).toHaveBeenCalledOnce();
});
