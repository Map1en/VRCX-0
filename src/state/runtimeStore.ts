import { create } from 'zustand';

import type { GroupInstanceRecord } from '@/domain/entities/group';
import type { CurrentInstanceRosterPlayer } from '@/domain/instances/currentInstanceRoster';
import type {
    AuthenticatedSessionProjection,
    AppUpdateReleaseSnapshot,
    BackendRuntimeSnapshot,
    CapabilityStatus,
    DatabaseUpgradeStage,
    DesktopWidgetSnapshot,
    FriendProfileBulkLoadStatus,
    GameIsolationSnapshot,
    HostCapabilities,
    MutualGraphFetchStatus,
    NotificationDoNotDisturbSnapshot,
    PrivacyLockSnapshot,
    RuntimeOperationStatus,
    SavedAuthAutoLoginStatus,
    RuntimeGroupInstancesStatus,
    VrcStatusSnapshot
} from '@/platform/tauri/bindings';
import { MINUTE_MS } from '@/shared/constants/time';

type TaskState = {
    status: RuntimeOperationStatus;
    detail: string;
    updatedAt: string | null;
};

type RuntimeEventState = {
    count: number;
    lastPayload: unknown;
    lastReceivedAt: string | null;
};

type TransportState = {
    websocketConnected: boolean;
    websocketDomain: string;
    lastConnectedAt: string | null;
    lastDisconnectedAt: string | null;
    interrupted: boolean;
    retryWaiting: boolean;
    retryAt: string | null;
    retryAttempt: number;
    lastError: string | null;
    outageStartedAt: string | null;
};

export type MutualGraphState = Omit<
    MutualGraphFetchStatus,
    'startedAt' | 'updatedAt'
> & {
    startedAt: string | null;
    updatedAt: string | null;
};

export type FriendProfileLoadStatus = FriendProfileBulkLoadStatus;

export type FriendProfileLoadState = {
    runId: number;
    status: FriendProfileLoadStatus;
    ownerUserId: string;
    ownerEndpoint: string;
    totalFriends: number;
    processedFriends: number;
    loadedFriends: number;
    failedFriends: number;
    cancelRequested: boolean;
    dialogOpen: boolean;
    startedAt: string | null;
    updatedAt: string | null;
    finishedAt: string | null;
};

export type InstanceQueueState = {
    active: boolean;
    instanceLocation: string;
    position: number;
    queueSize: number;
    label: string;
    updatedAt: string | null;
};

export type NowPlayingState = {
    url: string | null;
    name: string | null;
    source: string | null;
    displayName: string | null;
    thumbnailUrl: string | null;
    length: number | null;
    position: number | null;
    startedAt: string | null;
    paused: boolean | null;
    updatedAt: string | null;
};

export type DatabaseUpgradePhase =
    | 'idle'
    | 'running'
    | 'restarting'
    | 'completed'
    | 'error'
    | 'newer-schema'
    | 'confirm-legacy-migration';

export type VrcStatusState = VrcStatusSnapshot;
export type { CapabilityStatus };

export type CurrentUserSnapshotState = Record<string, unknown> & {
    id?: string;
    endpoint?: string;
    updatedAt?: string;
    displayName?: string;
    username?: string;
    status?: string;
    developerType?: string;
    currentAvatar?: string;
    currentAvatarImageUrl?: string;
    currentAvatarThumbnailImageUrl?: string;
    currentAvatarName?: string;
    profilePicOverride?: string;
    iconUrl?: string;
    userIcon?: string;
    homeLocation?: string | null;
    location?: string;
    $locationTag?: string;
    tags?: string[];
    platform?: string;
    last_platform?: string;
    $isVRCPlus?: boolean;
    $previousAvatarSwapTime?: number | null;
    presence?: Record<string, unknown> & {
        platform?: string;
    };
    onlineFriends?: string[];
    activeFriends?: string[];
};

type UpdateLoopRelease = AppUpdateReleaseSnapshot & {
    currentVersion: string;
    latestVersion: string;
    title: string;
};

type GroupInstancesState = {
    status: RuntimeGroupInstancesStatus;
    userId: string;
    endpoint: string;
    instances: GroupInstanceRecord[];
    groupOrder: string[];
    fetchedAt: string | null;
    lastLoadedAt: string | null;
    error: string;
};

type RuntimeStore = {
    startup: Record<string, TaskState>;
    hostCapabilities: HostCapabilities;
    auth: {
        currentUserId: string | null;
        currentUserDisplayName: string;
        currentUserEndpoint: string;
        currentUserWebsocket: string;
        currentUserSnapshot: CurrentUserSnapshotState | null;
        lastUserLoggedIn: string | null;
        savedCredentialCount: number;
        autoLoginStatus: SavedAuthAutoLoginStatus | 'idle';
        autoLoginReason: string;
        autoLoginDelayEnabled: boolean;
        autoLoginDelaySeconds: number;
    };
    updateLoop: {
        isRunning: boolean;
        tickCount: number;
        lastTickAt: string | null;
        lastGameLogSyncAt: string | null;
        lastGameLogSyncDetail: string;
        hasAvailableUpdate: boolean;
        lastUpdaterCheckAt: string | null;
        lastUpdaterCheckDetail: string;
        latestUpdaterRelease: UpdateLoopRelease | null;
        autoDownloadState:
            | 'idle'
            | 'downloading'
            | 'downloaded'
            | 'installing'
            | 'error';
        downloadedVersion: string | null;
        downloadProgress: number;
        downloadedBytes: number;
        autoDownloadStartedAt: string | null;
        autoDownloadUiVisible: boolean;
    };
    mutualGraph: MutualGraphState;
    friendProfileLoad: FriendProfileLoadState;
    transport: TransportState;
    gameState: {
        isGameRunning: boolean | null;
        isSteamVRRunning: boolean | null;
        isGameNoVR: boolean;
        currentLocation: string;
        currentWorldId: string;
        currentWorldName: string;
        currentDestination: string;
        currentLocationStartedAt: string | null;
        currentLocationPlayerIds: string[];
        currentLocationPlayers: CurrentInstanceRosterPlayer[];
        lastGameStateChangedAt: string | null;
        lastGameStartedAt: string | null;
        lastGameLogAt: string | null;
        lastGameLogType: string;
        lastScreenshotPath: string;
        lastBrowserFocusAt: string | null;
    };
    nowPlaying: NowPlayingState;
    instanceQueue: InstanceQueueState;
    vrcStatus: VrcStatusState;
    groupInstances: GroupInstancesState;
    systemHosts: Record<string, boolean>;
    changelogTargetVersion: string;
    databaseUpgrade: {
        open: boolean;
        phase: DatabaseUpgradePhase;
        fromVersion: number;
        toVersion: number;
        stage: DatabaseUpgradeStage | '';
        progressCompleted: number;
        progressTotal: number;
        detail: string;
        failureReason: string;
        legacyMigrationAvailable: boolean;
        retryable: boolean;
        freshStartAvailable: boolean;
        failureLogPath: string;
        failedWorkDbPath: string;
    };
    databaseMaintenanceActive: boolean;
    runtimeEvents: Record<string, RuntimeEventState>;
    backendRuntime: BackendRuntimeSnapshot | null;
    notificationDoNotDisturb: NotificationDoNotDisturbSnapshot;
    gameIsolation: GameIsolationSnapshot;
    privacyLock: PrivacyLockSnapshot;
    desktopWidget: DesktopWidgetSnapshot;
    authenticatedSession: AuthenticatedSessionProjection;
    shell: {
        backendRuntimeSnapshotHydrated: boolean;
        backendRuntimeSessionHydrating: boolean;
    };
    setStartupTask(
        task: string,
        status: RuntimeOperationStatus,
        detail?: string
    ): void;
    setAuthBootstrap(payload: Partial<RuntimeStore['auth']>): void;
    setHostCapabilities(payload?: HostCapabilities | null): void;
    setUpdateLoopState(patch: Partial<RuntimeStore['updateLoop']>): void;
    setMutualGraphState(patch: Partial<MutualGraphState>): void;
    resetMutualGraphState(): void;
    setFriendProfileLoadState(patch: Partial<FriendProfileLoadState>): void;
    resetFriendProfileLoadState(): void;
    setTransportState(patch: Partial<TransportState>): void;
    resetTransportState(): void;
    recordRuntimeEvent(name: string, payload: unknown): void;
    setBackendRuntimeSnapshot(snapshot: BackendRuntimeSnapshot | null): void;
    setNotificationDoNotDisturb(
        snapshot: NotificationDoNotDisturbSnapshot
    ): void;
    setGameIsolation(snapshot: GameIsolationSnapshot): void;
    setPrivacyLock(snapshot: PrivacyLockSnapshot): void;
    setDesktopWidget(snapshot: DesktopWidgetSnapshot): void;
    setAuthenticatedSessionProjection(
        projection: AuthenticatedSessionProjection
    ): boolean;
    setShellState(patch: Partial<RuntimeStore['shell']>): void;
    setGameState(patch: Partial<RuntimeStore['gameState']>): void;
    setNowPlayingState(patch: Partial<RuntimeStore['nowPlaying']>): void;
    resetNowPlayingState(): void;
    setInstanceQueueState(patch: Partial<InstanceQueueState>): void;
    clearInstanceQueueState(): void;
    setVrcStatusState(patch: Partial<VrcStatusState>): void;
    setGroupInstancesState(
        patch: Partial<RuntimeStore['groupInstances']>
    ): void;
    setChangelogTargetVersion(version: string): void;
    setSystemHostOpen(name: string, value: boolean): void;
    setDatabaseUpgradeState(
        patch: Partial<RuntimeStore['databaseUpgrade']>
    ): void;
    setDatabaseMaintenanceActive(active: boolean): void;
    resetRuntimeState(): void;
};

function createTaskState(): TaskState {
    return {
        status: 'idle',
        detail: '',
        updatedAt: null
    };
}

function sameStringList(left: unknown, right: unknown): boolean {
    if (left === right) {
        return true;
    }
    if (!Array.isArray(left) || !Array.isArray(right)) {
        return false;
    }
    if (left.length !== right.length) {
        return false;
    }
    return left.every((value, index) => value === right[index]);
}

function isRosterPlayerLike(
    value: unknown
): value is Partial<CurrentInstanceRosterPlayer> {
    return typeof value === 'object' && value !== null;
}

function sameRosterPlayers(left: unknown, right: unknown): boolean {
    if (left === right) {
        return true;
    }
    if (!Array.isArray(left) || !Array.isArray(right)) {
        return false;
    }
    if (left.length !== right.length) {
        return false;
    }
    return left.every((player, index) => {
        const other = right[index];
        if (!isRosterPlayerLike(player) || !isRosterPlayerLike(other)) {
            return false;
        }
        return (
            player.id === other.id &&
            player.userId === other.userId &&
            player.displayName === other.displayName &&
            player.joinedAt === other.joinedAt &&
            player.joinedAtMs === other.joinedAtMs &&
            player.lastDurationMs === other.lastDurationMs &&
            player.source === other.source
        );
    });
}

function preservedRosterRefs(
    current: RuntimeStore['gameState'],
    patch: Partial<RuntimeStore['gameState']>
): Partial<RuntimeStore['gameState']> {
    const preserved: Partial<RuntimeStore['gameState']> = {};
    if (
        patch.currentLocationPlayerIds &&
        sameStringList(
            current.currentLocationPlayerIds,
            patch.currentLocationPlayerIds
        )
    ) {
        preserved.currentLocationPlayerIds = current.currentLocationPlayerIds;
    }
    if (
        patch.currentLocationPlayers &&
        sameRosterPlayers(
            current.currentLocationPlayers,
            patch.currentLocationPlayers
        )
    ) {
        preserved.currentLocationPlayers = current.currentLocationPlayers;
    }
    return preserved;
}

function createRuntimeEventState(): RuntimeEventState {
    return {
        count: 0,
        lastPayload: null,
        lastReceivedAt: null
    };
}

function createTransportState(): TransportState {
    return {
        websocketConnected: false,
        websocketDomain: '',
        lastConnectedAt: null,
        lastDisconnectedAt: null,
        interrupted: false,
        retryWaiting: false,
        retryAt: null,
        retryAttempt: 0,
        lastError: null,
        outageStartedAt: null
    };
}

function createMutualGraphState(): MutualGraphState {
    return {
        runId: 0,
        revision: 0,
        status: 'idle',
        ownerUserId: '',
        totalFriends: 0,
        processedFriends: 0,
        currentFriendId: '',
        fetchedFriends: 0,
        optedOutFriends: 0,
        failedFriends: 0,
        cancelRequested: false,
        startedAt: null,
        updatedAt: null,
        finishedAt: null,
        lastError: null
    };
}

function createFriendProfileLoadState(): FriendProfileLoadState {
    return {
        runId: 0,
        status: 'idle',
        ownerUserId: '',
        ownerEndpoint: '',
        totalFriends: 0,
        processedFriends: 0,
        loadedFriends: 0,
        failedFriends: 0,
        cancelRequested: false,
        dialogOpen: false,
        startedAt: null,
        updatedAt: null,
        finishedAt: null
    };
}

function createNowPlayingState(): RuntimeStore['nowPlaying'] {
    return {
        url: '',
        name: '',
        source: '',
        displayName: '',
        thumbnailUrl: '',
        length: 0,
        position: 0,
        startedAt: null,
        paused: false,
        updatedAt: null
    };
}

function createInstanceQueueState(): InstanceQueueState {
    return {
        active: false,
        instanceLocation: '',
        position: 0,
        queueSize: 0,
        label: '',
        updatedAt: null
    };
}

export function createGroupInstancesState(): GroupInstancesState {
    return {
        status: 'idle',
        userId: '',
        endpoint: '',
        instances: [],
        groupOrder: [],
        fetchedAt: null,
        lastLoadedAt: null,
        error: ''
    };
}

function createCapabilityStatus(reason: string): CapabilityStatus {
    return {
        state: 'unsupported',
        reason
    };
}

export function createUnavailableHostCapabilities(
    reason: string = 'Host capabilities have not loaded.'
): HostCapabilities {
    return {
        platform: 'unknown',
        arch: 'unknown',
        linuxPackageKind: 'unknown',
        localDatabase: createCapabilityStatus(reason),
        websocketRuntime: createCapabilityStatus(reason),
        gameLogWatcher: createCapabilityStatus(reason),
        runtimeGameLogIngest: createCapabilityStatus(reason),
        runtimeGameLogSideEffects: createCapabilityStatus(reason),
        runtimeGameClientLifecycle: createCapabilityStatus(reason),
        runtimeRealtimeTransport: createCapabilityStatus(reason),
        gameProcessMonitor: createCapabilityStatus(reason),
        vrchatPathDiscovery: createCapabilityStatus(reason),
        steamLibraryDiscovery: createCapabilityStatus(reason),
        steamRuntimeIntegration: createCapabilityStatus(reason),
        registryPrefs: createCapabilityStatus(reason),
        gameLaunch: createCapabilityStatus(reason),
        vrchatLaunchPipe: createCapabilityStatus(reason),
        screenshotCache: createCapabilityStatus(reason)
    };
}

type RuntimeStoreState = Omit<
    RuntimeStore,
    | 'setStartupTask'
    | 'setAuthBootstrap'
    | 'setHostCapabilities'
    | 'setUpdateLoopState'
    | 'setMutualGraphState'
    | 'resetMutualGraphState'
    | 'setFriendProfileLoadState'
    | 'resetFriendProfileLoadState'
    | 'setTransportState'
    | 'resetTransportState'
    | 'recordRuntimeEvent'
    | 'setGameState'
    | 'setBackendRuntimeSnapshot'
    | 'setNotificationDoNotDisturb'
    | 'setGameIsolation'
    | 'setPrivacyLock'
    | 'setDesktopWidget'
    | 'setAuthenticatedSessionProjection'
    | 'setShellState'
    | 'setNowPlayingState'
    | 'resetNowPlayingState'
    | 'setInstanceQueueState'
    | 'clearInstanceQueueState'
    | 'setVrcStatusState'
    | 'setGroupInstancesState'
    | 'setChangelogTargetVersion'
    | 'setSystemHostOpen'
    | 'setDatabaseUpgradeState'
    | 'setDatabaseMaintenanceActive'
    | 'resetRuntimeState'
>;

const initialState: RuntimeStoreState = {
    startup: {
        capabilities: createTaskState(),
        config: createTaskState(),
        auth: createTaskState(),
        services: createTaskState(),
        updateLoop: createTaskState()
    },
    hostCapabilities: createUnavailableHostCapabilities(),
    auth: {
        currentUserId: null,
        currentUserDisplayName: '',
        currentUserEndpoint: '',
        currentUserWebsocket: '',
        currentUserSnapshot: null,
        lastUserLoggedIn: null,
        savedCredentialCount: 0,
        autoLoginStatus: 'idle',
        autoLoginReason: '',
        autoLoginDelayEnabled: false,
        autoLoginDelaySeconds: 0
    },
    updateLoop: {
        isRunning: false,
        tickCount: 0,
        lastTickAt: null,
        lastGameLogSyncAt: null,
        lastGameLogSyncDetail: '',
        hasAvailableUpdate: false,
        lastUpdaterCheckAt: null,
        lastUpdaterCheckDetail: '',
        latestUpdaterRelease: null,
        autoDownloadState: 'idle',
        downloadedVersion: null,
        downloadProgress: 0,
        downloadedBytes: 0,
        autoDownloadStartedAt: null,
        autoDownloadUiVisible: false
    },
    mutualGraph: createMutualGraphState(),
    friendProfileLoad: createFriendProfileLoadState(),
    transport: createTransportState(),
    gameState: {
        isGameRunning: null,
        isSteamVRRunning: null,
        isGameNoVR: false,
        currentLocation: '',
        currentWorldId: '',
        currentWorldName: '',
        currentDestination: '',
        currentLocationStartedAt: null,
        currentLocationPlayerIds: [],
        currentLocationPlayers: [],
        lastGameStateChangedAt: null,
        lastGameStartedAt: null,
        lastGameLogAt: null,
        lastGameLogType: '',
        lastScreenshotPath: '',
        lastBrowserFocusAt: null
    },
    nowPlaying: createNowPlayingState(),
    instanceQueue: createInstanceQueueState(),
    vrcStatus: {
        status: '',
        indicator: '',
        summary: '',
        updatedAt: null,
        lastFetchedAt: null,
        pollingIntervalMs: 15 * MINUTE_MS,
        refreshing: false,
        error: ''
    },
    groupInstances: createGroupInstancesState(),
    systemHosts: {
        databaseUpgradeOpen: false,
        updaterOpen: false,
        changelogOpen: false,
        keyboardShortcutsOpen: false,
        proxySettingsOpen: false,
        registryBackupOpen: false,
        appLauncherOpen: false,
        launchOptionsOpen: false,
        vrchatConfigOpen: false,
        presenceScheduleOpen: false,
        presenceRoomRulesOpen: false,
        presenceInviteRequestsOpen: false,
        groupCalendarOpen: false,
        exportDiscordNamesOpen: false,
        noteExportOpen: false,
        exportFriendsListOpen: false,
        exportAvatarsListOpen: false,
        editInviteMessagesOpen: false,
        moderationReportsOpen: false,
        purchaseHistoryOpen: false,
        llmEndpointsOpen: false,
        profileBackupOpen: false,
        offlineRecordOpen: false
    },
    changelogTargetVersion: '',
    databaseUpgrade: {
        open: false,
        phase: 'idle',
        fromVersion: 0,
        toVersion: 0,
        stage: '',
        progressCompleted: 0,
        progressTotal: 0,
        detail: '',
        failureReason: '',
        legacyMigrationAvailable: false,
        retryable: false,
        freshStartAvailable: false,
        failureLogPath: '',
        failedWorkDbPath: ''
    },
    databaseMaintenanceActive: false,
    backendRuntime: null,
    notificationDoNotDisturb: {
        revision: 0,
        mode: 'off',
        endsAt: null
    },
    gameIsolation: {
        revision: 0,
        enabled: false,
        localGameAccount: null
    },
    privacyLock: {
        revision: 0,
        userId: '',
        locked: false,
        hasPassword: false
    },
    desktopWidget: {
        supported: false,
        enabled: false,
        pinned: true,
        clickThrough: false
    },
    authenticatedSession: {
        revision: 0,
        session: null
    },
    shell: {
        backendRuntimeSnapshotHydrated: false,
        backendRuntimeSessionHydrating: false
    },
    runtimeEvents: {
        addGameLogEvent: createRuntimeEventState(),
        backendRuntimeTelemetry: createRuntimeEventState(),
        gameLogPersistenceFallback: createRuntimeEventState(),
        gameLogProjection: createRuntimeEventState(),
        gameLogSideEffect: createRuntimeEventState(),
        runtimeGroupInstancesProjection: createRuntimeEventState(),
        friendProfileLoadStatus: createRuntimeEventState(),
        realtimeWsStatus: createRuntimeEventState(),
        realtimeFriendProjection: createRuntimeEventState(),
        realtimeFeedProjection: createRuntimeEventState(),
        realtimeNotificationProjection: createRuntimeEventState(),
        realtimeCurrentUserProjection: createRuntimeEventState(),
        realtimeInstanceClosedProjection: createRuntimeEventState(),
        realtimeInstanceQueueProjection: createRuntimeEventState(),
        updateIsGameRunning: createRuntimeEventState(),
        browserFocus: createRuntimeEventState()
    }
};

export const useRuntimeStore = create<RuntimeStore>((set, get) => ({
    ...initialState,
    setStartupTask(
        task: string,
        status: RuntimeOperationStatus,
        detail: string = ''
    ) {
        set((state) => ({
            startup: {
                ...state.startup,
                [task]: {
                    status,
                    detail,
                    updatedAt: new Date().toISOString()
                }
            }
        }));
    },
    setAuthBootstrap(payload: Partial<RuntimeStore['auth']>) {
        set((state) => {
            const auth = {
                ...state.auth,
                ...payload
            };
            const scopeChanged =
                String(state.auth.currentUserId || '') !==
                    String(auth.currentUserId || '') ||
                String(state.auth.currentUserEndpoint || '') !==
                    String(auth.currentUserEndpoint || '');
            return {
                auth,
                groupInstances: scopeChanged
                    ? createGroupInstancesState()
                    : state.groupInstances,
                friendProfileLoad: scopeChanged
                    ? createFriendProfileLoadState()
                    : state.friendProfileLoad
            };
        });
    },
    setHostCapabilities(payload?: HostCapabilities | null) {
        set({
            hostCapabilities: payload || createUnavailableHostCapabilities()
        });
    },
    setUpdateLoopState(patch: Partial<RuntimeStore['updateLoop']>) {
        set((state) => ({
            updateLoop: {
                ...state.updateLoop,
                ...patch
            }
        }));
    },
    setMutualGraphState(patch: Partial<MutualGraphState>) {
        set((state) => ({
            mutualGraph: {
                ...state.mutualGraph,
                ...patch,
                updatedAt: patch?.updatedAt || new Date().toISOString()
            }
        }));
    },
    resetMutualGraphState() {
        set({
            mutualGraph: createMutualGraphState()
        });
    },
    setFriendProfileLoadState(patch: Partial<FriendProfileLoadState>) {
        set((state) => ({
            friendProfileLoad: {
                ...state.friendProfileLoad,
                ...patch,
                updatedAt: patch.updatedAt || new Date().toISOString()
            }
        }));
    },
    resetFriendProfileLoadState() {
        set({
            friendProfileLoad: createFriendProfileLoadState()
        });
    },
    setTransportState(patch: Partial<TransportState>) {
        set((state) => ({
            transport: {
                ...state.transport,
                ...patch
            }
        }));
    },
    resetTransportState() {
        set({
            transport: createTransportState()
        });
    },
    recordRuntimeEvent(name: string, payload: unknown) {
        set((state) => {
            const current =
                state.runtimeEvents[name] ?? createRuntimeEventState();
            return {
                runtimeEvents: {
                    ...state.runtimeEvents,
                    [name]: {
                        count: current.count + 1,
                        lastPayload: payload,
                        lastReceivedAt: new Date().toISOString()
                    }
                }
            };
        });
    },
    setGameState(patch: Partial<RuntimeStore['gameState']>) {
        set((state) => ({
            gameState: {
                ...state.gameState,
                ...patch,
                ...preservedRosterRefs(state.gameState, patch)
            }
        }));
    },
    setBackendRuntimeSnapshot(snapshot: BackendRuntimeSnapshot | null) {
        set({ backendRuntime: snapshot });
    },
    setNotificationDoNotDisturb(snapshot: NotificationDoNotDisturbSnapshot) {
        if (snapshot.revision < get().notificationDoNotDisturb.revision) {
            return;
        }
        set({ notificationDoNotDisturb: snapshot });
    },
    setGameIsolation(snapshot: GameIsolationSnapshot) {
        if (snapshot.revision < get().gameIsolation.revision) {
            return;
        }
        set({ gameIsolation: snapshot });
    },
    setPrivacyLock(snapshot: PrivacyLockSnapshot) {
        if (snapshot.revision < get().privacyLock.revision) {
            return;
        }
        set({ privacyLock: snapshot });
    },
    setDesktopWidget(snapshot: DesktopWidgetSnapshot) {
        set({ desktopWidget: snapshot });
    },
    setAuthenticatedSessionProjection(projection) {
        if (projection.revision < get().authenticatedSession.revision) {
            return false;
        }
        set({ authenticatedSession: projection });
        return true;
    },
    setShellState(patch: Partial<RuntimeStore['shell']>) {
        set((state) => ({
            shell: {
                ...state.shell,
                ...patch
            }
        }));
    },
    setNowPlayingState(patch: Partial<RuntimeStore['nowPlaying']>) {
        set((state) => ({
            nowPlaying: {
                ...state.nowPlaying,
                ...patch
            }
        }));
    },
    resetNowPlayingState() {
        set({
            nowPlaying: {
                ...createNowPlayingState(),
                updatedAt: new Date().toISOString()
            }
        });
    },
    setInstanceQueueState(patch: Partial<InstanceQueueState>) {
        set((state) => ({
            instanceQueue: {
                ...state.instanceQueue,
                ...patch
            }
        }));
    },
    clearInstanceQueueState() {
        set({
            instanceQueue: createInstanceQueueState()
        });
    },
    setVrcStatusState(patch: Partial<VrcStatusState>) {
        set((state) => ({
            vrcStatus: {
                ...state.vrcStatus,
                ...patch
            }
        }));
    },
    setGroupInstancesState(patch: Partial<RuntimeStore['groupInstances']>) {
        set((state) => ({
            groupInstances: {
                ...state.groupInstances,
                ...patch
            }
        }));
    },
    setChangelogTargetVersion(version: string) {
        set({
            changelogTargetVersion: version.trim()
        });
    },
    setSystemHostOpen(name: string, value: boolean) {
        set((state) => ({
            systemHosts: {
                ...state.systemHosts,
                [name]: value
            }
        }));
    },
    setDatabaseUpgradeState(patch: Partial<RuntimeStore['databaseUpgrade']>) {
        set((state) => ({
            databaseUpgrade: {
                ...state.databaseUpgrade,
                ...patch
            },
            systemHosts: {
                ...state.systemHosts,
                databaseUpgradeOpen:
                    typeof patch?.open === 'boolean'
                        ? patch.open
                        : state.systemHosts.databaseUpgradeOpen
            }
        }));
    },
    setDatabaseMaintenanceActive(active: boolean) {
        set({ databaseMaintenanceActive: active });
    },
    resetRuntimeState() {
        set(initialState);
    }
}));
