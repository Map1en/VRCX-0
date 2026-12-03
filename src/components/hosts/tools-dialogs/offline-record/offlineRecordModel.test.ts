import { describe, expect, it } from 'vitest';

import type { FeedLoggerSession } from '@/platform/tauri/bindings';
import { recorderStatus } from '@/test/offlineRecordFixtures';

import {
    isAutomaticBackupReady,
    resolveRecorderUpdate,
    resolveSetupStep
} from './offlineRecordModel';

const noRecorder = { address: null, savedCredentialsAvailable: false };
const savedRecorder = {
    address: 'http://127.0.0.1:8787',
    savedCredentialsAvailable: false
};

describe('setup step to show', () => {
    it('counts automatic backups as ready only when they are on and have a folder', () => {
        const backup = {
            autoEnabled: true,
            autoIntervalDays: 7,
            autoRetainExtra: 2,
            autoTargetDir: 'D:/Backups',
            lastAutoAt: null
        };

        expect(isAutomaticBackupReady(backup)).toBe(true);
        expect(isAutomaticBackupReady({ ...backup, autoEnabled: false })).toBe(
            false
        );
        expect(isAutomaticBackupReady({ ...backup, autoTargetDir: '' })).toBe(
            false
        );
        expect(isAutomaticBackupReady(null)).toBe(false);
    });

    it('starts at backups, then the address, while no recorder is saved', () => {
        expect(resolveSetupStep(noRecorder, false, null)).toBe(1);
        expect(resolveSetupStep(noRecorder, true, null)).toBe(2);
    });

    it.each([
        { state: 'noCredentials' },
        { state: 'loginFailed', reason: 'bad password' },
        { state: 'awaitingTwoFactor', methods: ['totp'] }
    ] satisfies FeedLoggerSession[])(
        'returns to the VRChat login step while the recorder is $state',
        (session) => {
            expect(
                resolveSetupStep(
                    savedRecorder,
                    true,
                    recorderStatus({ session })
                )
            ).toBe(4);
        }
    );

    it.each([
        { state: 'recording' },
        { state: 'loggingIn' },
        { state: 'reconnecting' }
    ] satisfies FeedLoggerSession[])(
        'leaves setup once the recorder is $state',
        (session) => {
            expect(
                resolveSetupStep(
                    savedRecorder,
                    true,
                    recorderStatus({ session })
                )
            ).toBeNull();
        }
    );

    it('leaves setup while a saved recorder cannot report its status', () => {
        expect(resolveSetupStep(savedRecorder, false, null)).toBeNull();
    });
});

describe('recorder update notice', () => {
    const newer = {
        latestVersion: '2.40.0',
        updateAvailable: true,
        checkedAt: 100
    };

    it('asks for one update when the recorder predates update checks', () => {
        expect(resolveRecorderUpdate(recorderStatus())).toEqual({
            state: 'legacy'
        });
    });

    it('shows nothing while the recorder has not managed to check', () => {
        expect(
            resolveRecorderUpdate(
                recorderStatus({ distribution: 'docker', updateCheck: null })
            )
        ).toBeNull();
    });

    it('says the recorder is up to date when no newer release exists', () => {
        expect(
            resolveRecorderUpdate(
                recorderStatus({
                    distribution: 'binary',
                    updateCheck: { ...newer, updateAvailable: false }
                })
            )
        ).toEqual({ state: 'upToDate' });
    });

    it('tells Docker users to pull the image again', () => {
        expect(
            resolveRecorderUpdate(
                recorderStatus({ distribution: 'docker', updateCheck: newer })
            )
        ).toEqual({ state: 'available', version: '2.40.0', method: 'docker' });
    });

    it('links Windows users to the permanent download of the exe', () => {
        expect(
            resolveRecorderUpdate(
                recorderStatus({ distribution: 'windows', updateCheck: newer })
            )
        ).toEqual({
            state: 'available',
            version: '2.40.0',
            method: 'download',
            downloads: [
                {
                    file: 'vrcx-0-logger_windows_x86_64.exe',
                    url: 'https://github.com/Map1en/VRCX-0/releases/latest/download/vrcx-0-logger_windows_x86_64.exe'
                }
            ]
        });
    });

    it.each(['binary', 'snap'])(
        'links a %s recorder to both Linux downloads',
        (distribution) => {
            const update = resolveRecorderUpdate(
                recorderStatus({ distribution, updateCheck: newer })
            );

            expect(
                update?.state === 'available' && update.method === 'download'
                    ? update.downloads.map((download) => download.url)
                    : []
            ).toEqual([
                'https://github.com/Map1en/VRCX-0/releases/latest/download/vrcx-0-logger_linux_x86_64',
                'https://github.com/Map1en/VRCX-0/releases/latest/download/vrcx-0-logger_linux_aarch64'
            ]);
        }
    );
});
