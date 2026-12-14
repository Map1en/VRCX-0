// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { HeartRateStatus } from '@/platform/tauri/bindings';
import { useChatboxStore } from '@/state/chatboxStore';

const mocks = vi.hoisted(() => ({
    appHeartRateStatusGet: vi.fn(),
    appHeartRateConnectedSet: vi.fn(),
    appHeartRateSendParametersSet: vi.fn(),
    appHeartRateSourceSet: vi.fn(),
    appHeartRatePulsoidSignInStart: vi.fn(),
    appHeartRatePulsoidSignInWait: vi.fn(),
    appHeartRatePulsoidSignInCancel: vi.fn(),
    appHeartRatePulsoidSignOut: vi.fn(),
    appHeartRateParametersGet: vi.fn(),
    appHeartRateParametersSet: vi.fn(),
    openExternalLink: vi.fn(),
    toastAdd: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appHeartRateStatusGet: mocks.appHeartRateStatusGet,
        appHeartRateConnectedSet: mocks.appHeartRateConnectedSet,
        appHeartRateSendParametersSet: mocks.appHeartRateSendParametersSet,
        appHeartRateSourceSet: mocks.appHeartRateSourceSet,
        appHeartRatePulsoidSignInStart: mocks.appHeartRatePulsoidSignInStart,
        appHeartRatePulsoidSignInWait: mocks.appHeartRatePulsoidSignInWait,
        appHeartRatePulsoidSignInCancel: mocks.appHeartRatePulsoidSignInCancel,
        appHeartRatePulsoidSignOut: mocks.appHeartRatePulsoidSignOut,
        appHeartRateParametersGet: mocks.appHeartRateParametersGet,
        appHeartRateParametersSet: mocks.appHeartRateParametersSet
    }
}));

vi.mock('@/services/i18nService', () => ({
    default: { t: (key: string) => key }
}));

vi.mock('@/services/entityMediaService', () => ({
    openExternalLink: mocks.openExternalLink
}));

vi.mock('@/services/toastService', () => ({
    toast: { add: mocks.toastAdd }
}));

import { ChatboxHeartRateCard } from './ChatboxHeartRateCard';

function status(overrides: Partial<HeartRateStatus>): HeartRateStatus {
    return {
        enabled: false,
        source: 'bluetooth',
        pulsoidTokenSet: false,
        phase: 'off',
        deviceName: null,
        bpm: null,
        problem: null,
        sendParameters: true,
        ...overrides
    };
}

describe('ChatboxHeartRateCard', () => {
    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
        useChatboxStore.setState({ heartRate: null, pulsoidSignIn: null });
    });

    it('shows the live reading and disconnects on click', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({
                enabled: true,
                phase: 'connected',
                deviceName: 'Band',
                bpm: 72
            })
        );
        mocks.appHeartRateConnectedSet.mockResolvedValue(
            status({ deviceName: 'Band' })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.connected');
        expect(screen.getByText('72')).toBeTruthy();
        fireEvent.click(
            screen.getByRole('switch', {
                name: 'view.tools.chatbox.heart_rate.connect'
            })
        );

        await waitFor(() =>
            expect(mocks.appHeartRateConnectedSet).toHaveBeenCalledWith(false)
        );
        await waitFor(() =>
            expect(
                screen
                    .getByRole('switch', {
                        name: 'view.tools.chatbox.heart_rate.connect'
                    })
                    .getAttribute('aria-checked')
            ).toBe('false')
        );
    });

    it('disables the connect switch without Bluetooth', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ phase: 'unavailable' })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.unavailable');

        expect(
            screen
                .getByRole('switch', {
                    name: 'view.tools.chatbox.heart_rate.connect'
                })
                .hasAttribute('data-disabled')
        ).toBe(true);
    });

    it('can still be turned off when Bluetooth drops while connected', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ enabled: true, phase: 'unavailable' })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.unavailable');

        const toggle = screen.getByRole('switch', {
            name: 'view.tools.chatbox.heart_rate.connect'
        });
        expect(toggle.getAttribute('aria-checked')).toBe('true');
        expect(toggle.hasAttribute('data-disabled')).toBe(false);
    });

    it('explains why it stopped when the device has no heart rate', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ problem: 'incompatible' })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.incompatible');
    });

    it('stops avatar parameters without disconnecting the device', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ enabled: true, phase: 'connected', bpm: 72 })
        );
        mocks.appHeartRateSendParametersSet.mockResolvedValue(
            status({
                enabled: true,
                phase: 'connected',
                bpm: 72,
                sendParameters: false
            })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.connected');
        fireEvent.click(
            screen.getByRole('switch', {
                name: /view\.tools\.chatbox\.heart_rate\.send_parameters/
            })
        );

        await waitFor(() =>
            expect(mocks.appHeartRateSendParametersSet).toHaveBeenCalledWith(
                false
            )
        );
        expect(mocks.appHeartRateConnectedSet).not.toHaveBeenCalled();
        await waitFor(() =>
            expect(
                screen
                    .getByRole('button', {
                        name: 'view.tools.chatbox.heart_rate.parameters.open',
                        hidden: true
                    })
                    .hasAttribute('disabled')
            ).toBe(true)
        );
    });

    it('switches the source to Pulsoid', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(status({}));
        mocks.appHeartRateSourceSet.mockResolvedValue(
            status({ source: 'pulsoid', deviceName: 'Pulsoid' })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText('view.tools.chatbox.heart_rate.off');
        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.chatbox.heart_rate.source_pulsoid',
                hidden: true
            })
        );

        await waitFor(() =>
            expect(mocks.appHeartRateSourceSet).toHaveBeenCalledWith('pulsoid')
        );
        await screen.findByText(
            'view.tools.chatbox.heart_rate.pulsoid_devices'
        );
    });

    it('signs in to Pulsoid in the browser and connects once allowed', async () => {
        mocks.appHeartRateStatusGet
            .mockResolvedValueOnce(status({ source: 'pulsoid' }))
            .mockResolvedValue(
                status({
                    source: 'pulsoid',
                    pulsoidTokenSet: true,
                    enabled: true,
                    phase: 'waiting',
                    deviceName: 'Pulsoid'
                })
            );
        mocks.appHeartRatePulsoidSignInStart.mockResolvedValue({
            status: 'pending',
            attemptId: '1',
            verificationUrl: 'https://pulsoid.net/consent?user_code=uc'
        });
        mocks.appHeartRatePulsoidSignInWait.mockResolvedValue({
            status: 'authorized'
        });
        render(<ChatboxHeartRateCard />);

        const toggle = await screen.findByRole('switch', {
            name: 'view.tools.chatbox.heart_rate.connect'
        });
        await waitFor(() =>
            expect(toggle.hasAttribute('data-disabled')).toBe(true)
        );
        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in',
                hidden: true
            })
        );

        await waitFor(() =>
            expect(mocks.openExternalLink).toHaveBeenCalledWith(
                'https://pulsoid.net/consent?user_code=uc'
            )
        );
        expect(mocks.appHeartRatePulsoidSignInWait).toHaveBeenCalledWith('1');
        await waitFor(() =>
            expect(toggle.getAttribute('aria-checked')).toBe('true')
        );
        await screen.findByRole('button', {
            name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in_again',
            hidden: true
        });
    });

    it('tells the user when Pulsoid access was not allowed', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ source: 'pulsoid' })
        );
        mocks.appHeartRatePulsoidSignInStart.mockResolvedValue({
            status: 'pending',
            attemptId: '1',
            verificationUrl: 'https://pulsoid.net/consent'
        });
        mocks.appHeartRatePulsoidSignInWait.mockResolvedValue({
            status: 'denied'
        });
        render(<ChatboxHeartRateCard />);

        fireEvent.click(
            await screen.findByRole('button', {
                name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in',
                hidden: true
            })
        );

        await waitFor(() =>
            expect(mocks.toastAdd).toHaveBeenCalledWith({
                type: 'error',
                title: 'view.tools.chatbox.heart_rate.pulsoid_sign_in_denied'
            })
        );
        await screen.findByRole('button', {
            name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in',
            hidden: true
        });
    });

    it('keeps waiting for Pulsoid after leaving the page and can reopen the page', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ source: 'pulsoid' })
        );
        mocks.appHeartRatePulsoidSignInStart.mockResolvedValue({
            status: 'pending',
            attemptId: '1',
            verificationUrl: 'https://pulsoid.net/consent'
        });
        mocks.appHeartRatePulsoidSignInWait.mockReturnValue(
            new Promise(() => {})
        );
        const first = render(<ChatboxHeartRateCard />);
        fireEvent.click(
            await screen.findByRole('button', {
                name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in',
                hidden: true
            })
        );
        await waitFor(() =>
            expect(mocks.openExternalLink).toHaveBeenCalledTimes(1)
        );

        first.unmount();
        render(<ChatboxHeartRateCard />);

        expect(mocks.appHeartRatePulsoidSignInCancel).not.toHaveBeenCalled();
        fireEvent.click(
            await screen.findByRole('button', {
                name: 'view.tools.chatbox.heart_rate.pulsoid_open_again',
                hidden: true
            })
        );
        expect(mocks.openExternalLink).toHaveBeenLastCalledWith(
            'https://pulsoid.net/consent'
        );
        fireEvent.click(
            screen.getByRole('button', {
                name: /common\.actions\.cancel/,
                hidden: true
            })
        );
        expect(mocks.appHeartRatePulsoidSignInCancel).toHaveBeenCalled();
    });

    it('signs out of Pulsoid', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({ source: 'pulsoid', pulsoidTokenSet: true })
        );
        mocks.appHeartRatePulsoidSignOut.mockResolvedValue(
            status({ source: 'pulsoid' })
        );
        render(<ChatboxHeartRateCard />);

        fireEvent.click(
            await screen.findByRole('button', {
                name: 'view.tools.chatbox.heart_rate.pulsoid_sign_out',
                hidden: true
            })
        );

        await screen.findByRole('button', {
            name: 'view.tools.chatbox.heart_rate.pulsoid_sign_in',
            hidden: true
        });
        expect(mocks.appHeartRatePulsoidSignOut).toHaveBeenCalled();
    });

    it('explains when Pulsoid rejects the token', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(
            status({
                source: 'pulsoid',
                pulsoidTokenSet: true,
                problem: 'pulsoidUnauthorized'
            })
        );
        render(<ChatboxHeartRateCard />);

        await screen.findByText(
            'view.tools.chatbox.heart_rate.pulsoid_unauthorized'
        );
    });

    it('saves custom avatar parameter names from the gear dialog', async () => {
        mocks.appHeartRateStatusGet.mockResolvedValue(status({}));
        mocks.appHeartRateParametersGet.mockResolvedValue({
            parameters: {
                value: ['HR'],
                beat: ['isHRBeat'],
                connected: [],
                percent: []
            },
            defaults: {
                value: ['HR'],
                beat: ['isHRBeat'],
                connected: [],
                percent: []
            }
        });
        mocks.appHeartRateParametersSet.mockImplementation((parameters) =>
            Promise.resolve(parameters)
        );
        render(<ChatboxHeartRateCard />);

        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.chatbox.heart_rate.parameters.open',
                hidden: true
            })
        );
        const value = await screen.findByDisplayValue('HR');
        fireEvent.change(value, { target: { value: 'HR, HeartRateInt' } });
        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.save' })
        );

        await waitFor(() =>
            expect(mocks.appHeartRateParametersSet).toHaveBeenCalledWith({
                value: ['HR', 'HeartRateInt'],
                beat: ['isHRBeat'],
                connected: [],
                percent: []
            })
        );
    });
});
