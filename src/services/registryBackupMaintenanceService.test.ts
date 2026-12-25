import { beforeEach, expect, it, vi } from 'vitest';

import type { RegistryBackupMaintenanceOutcome } from '@/platform/tauri/bindings';

const mocks = vi.hoisted(() => ({
    appEnsureMainWindow: vi.fn(),
    appRegistryBackupMaintenanceRun: vi.fn(),
    appRegistryBackupRestorePromptAcknowledge: vi.fn(),
    applyServerEntry: vi.fn(),
    alert: vi.fn(),
    setSystemHostOpen: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appEnsureMainWindow: mocks.appEnsureMainWindow,
        appRegistryBackupMaintenanceRun: mocks.appRegistryBackupMaintenanceRun,
        appRegistryBackupRestorePromptAcknowledge:
            mocks.appRegistryBackupRestorePromptAcknowledge
    }
}));
vi.mock('@/platform/tauri/webview', () => ({
    focusWindow: vi.fn(async () => undefined)
}));
vi.mock('@/repositories/configRepository', () => ({
    default: { applyServerEntry: mocks.applyServerEntry }
}));
vi.mock('@/services/hostCapabilityService', () => ({
    isHostCapabilityAvailable: () => true
}));
vi.mock('@/services/i18nService', () => ({
    default: { t: (key: string) => key }
}));
vi.mock('@/state/modalStore', () => ({
    useModalStore: { getState: () => ({ alert: mocks.alert }) }
}));
vi.mock('@/state/runtimeStore', () => ({
    useRuntimeStore: {
        getState: () => ({ setSystemHostOpen: mocks.setSystemHostOpen })
    }
}));
vi.mock('./runtimeJobTelemetryService', () => ({
    runRuntimeTelemetryJob: vi.fn()
}));

import { runForegroundUpdateRegistryBackupMaintenance } from './registryBackupMaintenanceService';

function maintenanceReturns(outcome: RegistryBackupMaintenanceOutcome) {
    mocks.appRegistryBackupMaintenanceRun.mockResolvedValue({
        outcome,
        detail: ''
    });
}

beforeEach(() => {
    vi.clearAllMocks();
    mocks.appEnsureMainWindow.mockResolvedValue(undefined);
    mocks.appRegistryBackupRestorePromptAcknowledge.mockImplementation(
        async (backupDate: string) => backupDate
    );
});

it('offers the restore and records which backup was shown', async () => {
    const backupDate = '2026-08-01T00:00:00.000Z';
    maintenanceReturns({ kind: 'restorePromptNeeded', backupDate });

    await runForegroundUpdateRegistryBackupMaintenance();

    expect(mocks.alert).toHaveBeenCalledTimes(1);
    expect(mocks.setSystemHostOpen).toHaveBeenCalledWith(
        'registryBackupOpen',
        true
    );
    expect(mocks.applyServerEntry).toHaveBeenCalledWith(
        'VRChatRegistryLastRestoreCheck',
        backupDate
    );
});

it.each<RegistryBackupMaintenanceOutcome>([
    { kind: 'idle' },
    { kind: 'backupCreated' },
    { kind: 'restorePromptDeferred' }
])('stays silent for $kind', async (outcome) => {
    maintenanceReturns(outcome);

    await runForegroundUpdateRegistryBackupMaintenance();

    expect(mocks.alert).not.toHaveBeenCalled();
    expect(
        mocks.appRegistryBackupRestorePromptAcknowledge
    ).not.toHaveBeenCalled();
});
