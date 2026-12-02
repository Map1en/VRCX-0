import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    getInstanceShortName: vi.fn(),
    resolveVrcLaunchUrl: vi.fn(),
    joinInstanceWithFallback: vi.fn(),
    sendSelfInviteToInstance: vi.fn(),
    checkLaunchProfile: vi.fn(),
    startGame: vi.fn(),
    getConfigString: vi.fn(),
    confirm: vi.fn()
}));

vi.mock('@/services/toastService', () => ({
    toast: { add: vi.fn() }
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appCheckGameLaunchProfile: mocks.checkLaunchProfile,
        appStartGame: mocks.startGame
    }
}));

vi.mock('@/state/modalStore', () => ({
    useModalStore: { getState: () => ({ confirm: mocks.confirm }) }
}));

vi.mock('@/repositories/configRepository', () => ({
    default: { getString: mocks.getConfigString }
}));

vi.mock('@/repositories/vrchatInstanceRepository', () => ({
    default: {
        getInstanceShortName: mocks.getInstanceShortName
    }
}));

vi.mock('@/services/directAccessService', () => ({
    resolveVrcLaunchUrl: mocks.resolveVrcLaunchUrl
}));

vi.mock('@/services/hostCapabilityService', () => ({
    requireHostCapabilitySupported: vi.fn()
}));

vi.mock('@/services/i18nService', () => ({
    default: {
        t: (key: string) => key
    }
}));

vi.mock('@/services/instanceActionService', () => ({
    joinInstanceWithFallback: mocks.joinInstanceWithFallback,
    sendSelfInviteToInstance: mocks.sendSelfInviteToInstance
}));

import {
    attachRunningVrchat,
    launchVrchat,
    resolveLaunchDialogDetails,
    selfInviteToInstance
} from './launchService';

const WORLD_ID = 'wrld_12345678-1234-1234-1234-1234567890ab';
const INSTANCE_ID = '12345~hidden(usr_owner)~region(jp)';
const LOCATION = `${WORLD_ID}:${INSTANCE_ID}`;

describe('launchService', () => {
    it('does not fabricate a short URL for a secure-only launch token', async () => {
        const details = await resolveLaunchDialogDetails(
            LOCATION,
            '',
            'secureToken'
        );
        expect(details).toMatchObject({
            shortName: '',
            shortUrl: '',
            launchToken: 'secureToken'
        });
        expect(mocks.getInstanceShortName).not.toHaveBeenCalled();
    });
    beforeEach(() => {
        vi.clearAllMocks();
        mocks.joinInstanceWithFallback.mockResolvedValue({ status: 'opened' });
        mocks.resolveVrcLaunchUrl.mockResolvedValue(
            `vrchat://launch?id=${LOCATION}`
        );
    });

    it('uses the canonical instance location when attaching from a web launch URL', async () => {
        const launchUrl = `https://vrchat.com/home/launch?worldId=${WORLD_ID}&instanceId=${encodeURIComponent(INSTANCE_ID)}&shortName=freshTok`;

        await attachRunningVrchat(launchUrl);

        expect(mocks.joinInstanceWithFallback).toHaveBeenCalledWith(
            LOCATION,
            'freshTok'
        );
    });

    it('uses the canonical instance location when self-inviting from a vrchat launch URL', async () => {
        const launchUrl = `vrchat://launch?id=${encodeURIComponent(LOCATION)}&shortName=freshTok`;

        await selfInviteToInstance(launchUrl);

        expect(mocks.sendSelfInviteToInstance).toHaveBeenCalledWith(
            LOCATION,
            'freshTok'
        );
    });

    it('keeps location-only launch details when short-name resolution fails', async () => {
        mocks.getInstanceShortName.mockRejectedValue(
            new Error('short-name service unavailable')
        );

        await expect(
            resolveLaunchDialogDetails(LOCATION)
        ).resolves.toMatchObject({
            tag: LOCATION,
            location: LOCATION,
            shortName: '',
            launchToken: '',
            vrcUrl: `vrchat://launch?id=${LOCATION}`
        });
    });

    it('resolves details for a web launch URL instead of treating the URL as an instance tag', async () => {
        const launchUrl = `https://vrchat.com/home/launch?worldId=${WORLD_ID}&instanceId=${encodeURIComponent(INSTANCE_ID)}&shortName=freshTok`;
        mocks.resolveVrcLaunchUrl.mockResolvedValue(
            `vrchat://launch?id=${LOCATION}&shortName=freshTok`
        );

        await expect(
            resolveLaunchDialogDetails(launchUrl)
        ).resolves.toMatchObject({
            tag: launchUrl,
            location: LOCATION,
            shortName: 'freshTok',
            launchToken: 'freshTok'
        });
    });
});

describe('launchVrchat profile guard', () => {
    function configure(launchArguments: string) {
        mocks.getConfigString.mockImplementation(async (key: string) =>
            key === 'launchArguments' ? launchArguments : ''
        );
    }

    beforeEach(() => {
        vi.clearAllMocks();
        mocks.resolveVrcLaunchUrl.mockResolvedValue(
            `vrchat://launch?id=${LOCATION}`
        );
        mocks.checkLaunchProfile.mockResolvedValue({ status: 'available' });
        mocks.startGame.mockResolvedValue(true);
        configure('');
    });

    it('replaces the configured profile with the chosen one', async () => {
        configure('--fps=90 "--profile=0"');

        await expect(
            launchVrchat(LOCATION, '', true, { profile: 2 })
        ).resolves.toBe(true);

        const expected = `vrchat://launch?id=${LOCATION} --fps=90 --profile=2 --no-vr`;
        expect(mocks.checkLaunchProfile).toHaveBeenCalledWith(expected);
        expect(mocks.startGame).toHaveBeenCalledWith(expected);
    });

    it('keeps the configured arguments when no profile is chosen', async () => {
        configure('--profile=1');

        await launchVrchat(LOCATION);

        expect(mocks.startGame).toHaveBeenCalledWith(
            `vrchat://launch?id=${LOCATION} --profile=1`
        );
    });

    it('refuses to start a profile that is already running', async () => {
        mocks.checkLaunchProfile.mockResolvedValue({
            status: 'alreadyRunning',
            profile: 1
        });
        const beforeLaunch = vi.fn();

        await expect(
            launchVrchat(LOCATION, '', false, { profile: 1, beforeLaunch })
        ).rejects.toThrow('dialog.launch.profile.already_running');

        expect(beforeLaunch).not.toHaveBeenCalled();
        expect(mocks.startGame).not.toHaveBeenCalled();
    });

    it('asks before launching when running profiles cannot be read', async () => {
        mocks.checkLaunchProfile.mockResolvedValue({ status: 'unknown' });
        mocks.confirm.mockResolvedValue({ ok: false });

        await expect(launchVrchat(LOCATION)).resolves.toBe(false);
        expect(mocks.startGame).not.toHaveBeenCalled();

        mocks.confirm.mockResolvedValue({ ok: true });
        await expect(launchVrchat(LOCATION)).resolves.toBe(true);
        expect(mocks.startGame).toHaveBeenCalledTimes(1);
    });

    it('does not start the game when the pre-launch step fails', async () => {
        const beforeLaunch = vi
            .fn()
            .mockRejectedValue(new Error('avatar switch timed out'));

        await expect(
            launchVrchat(LOCATION, '', false, { beforeLaunch })
        ).rejects.toThrow('avatar switch timed out');

        expect(mocks.startGame).not.toHaveBeenCalled();
    });
});
