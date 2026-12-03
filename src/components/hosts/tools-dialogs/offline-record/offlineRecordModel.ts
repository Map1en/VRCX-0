import { formatDateTime } from '@/lib/dateTime';
import {
    commands,
    type FeedLoggerSettingsView,
    type FeedLoggerStatus
} from '@/platform/tauri/bindings';
import type { ProfileBackupSettings } from '@/services/profileBackupService';

export type RunAction = (action: () => Promise<unknown>) => Promise<void>;

export type SetupStep = 1 | 2 | 3 | 4;

export const SETUP_STEPS = 4;

const RECORDER_DOWNLOAD_URL =
    'https://github.com/Map1en/VRCX-0/releases/latest/download/';
const WINDOWS_RECORDER_FILES = ['vrcx-0-logger_windows_x86_64.exe'];
const LINUX_RECORDER_FILES = [
    'vrcx-0-logger_linux_x86_64',
    'vrcx-0-logger_linux_aarch64'
];

export type RecorderDownload = { file: string; url: string };

export type RecorderUpdate =
    | { state: 'legacy' }
    | { state: 'upToDate' }
    | { state: 'available'; version: string; method: 'docker' }
    | {
          state: 'available';
          version: string;
          method: 'download';
          downloads: RecorderDownload[];
      };

export function resolveRecorderUpdate(
    status: FeedLoggerStatus
): RecorderUpdate | null {
    if (status.distribution === undefined || status.distribution === null) {
        return { state: 'legacy' };
    }
    const check = status.updateCheck;
    if (!check) {
        return null;
    }
    if (!check.updateAvailable) {
        return { state: 'upToDate' };
    }
    if (status.distribution === 'docker') {
        return {
            state: 'available',
            version: check.latestVersion,
            method: 'docker'
        };
    }
    const files =
        status.distribution === 'windows'
            ? WINDOWS_RECORDER_FILES
            : LINUX_RECORDER_FILES;
    return {
        state: 'available',
        version: check.latestVersion,
        method: 'download',
        downloads: files.map((file) => ({
            file,
            url: `${RECORDER_DOWNLOAD_URL}${file}`
        }))
    };
}

export function runThenRefreshStatus(
    run: RunAction,
    action: () => Promise<unknown>
) {
    return run(async () => {
        await action();
        await commands.appFeedLoggerStatus();
    });
}

export function formatUnixTime(seconds: number | null) {
    if (seconds === null) {
        return '-';
    }
    return formatDateTime(new Date(seconds * 1000).toISOString(), {
        dateStyle: 'medium',
        timeStyle: 'short'
    });
}

export function isAutomaticBackupReady(
    backup: ProfileBackupSettings | null
): boolean {
    return Boolean(backup?.autoEnabled && backup.autoTargetDir);
}

export function resolveSetupStep(
    settings: FeedLoggerSettingsView | null,
    backupReady: boolean,
    status: FeedLoggerStatus | null
): SetupStep | null {
    if (settings && !settings.address) {
        return backupReady ? 2 : 1;
    }
    const session = status?.session.state;
    if (
        session === 'noCredentials' ||
        session === 'loginFailed' ||
        session === 'awaitingTwoFactor'
    ) {
        return 4;
    }
    return null;
}
