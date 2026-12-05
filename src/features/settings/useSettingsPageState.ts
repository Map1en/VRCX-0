import { useCallback, useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router';
import { useShallow } from 'zustand/react/shallow';

import { useStableCommands } from '@/lib/useStableCommands';
import type { AppDataDirState, TtsVoice } from '@/platform/tauri/bindings';
import {
    setAccessibleStatusIndicatorsPreference,
    setAppLanguagePreference,
    setDataTableStripedPreference,
    setNotificationLayoutPreference,
    setProfileBioScanMinAgeMinutesPreference,
    setRecentActionCooldownEnabledPreference,
    setRecentActionCooldownMinutesPreference,
    setShowNewDashboardButtonPreference,
    setScreenshotHelperCopyToClipboardPreference,
    setScreenshotHelperModifyFilenamePreference,
    setScreenshotHelperPreference,
    setCloseToTrayPreference,
    setIntConfigPreference,
    setSaveInstanceEmojiPreference,
    setSaveInstancePrintsPreference,
    setSaveInstanceStickersPreference,
    setStartAsMinimizedPreference,
    setStartAtWindowsStartupPreference,
    setSystemWindowFramePreference,
    setTableDensityPreference,
    setTranslationApiEnabledPreference,
    setYoutubeApiEnabledPreference,
    setZoomLevelPreference
} from '@/services/preferencesService';
import {
    DEFAULT_MAX_TABLE_SIZE,
    DEFAULT_SEARCH_LIMIT
} from '@/shared/constants/settings';
import { MINUTES_PER_DAY } from '@/shared/constants/time';
import { useFavoriteStore } from '@/state/favoriteStore';
import {
    DEFAULT_PREFERENCES,
    normalizePreferenceSnapshot,
    usePreferencesStore,
    type PreferencesSnapshot
} from '@/state/preferencesStore';
import { useShellStore } from '@/state/shellStore';

import { buildFavoriteFriendGroupOptions } from './settingsFavoriteGroupOptions';
import { resolveActiveSettingsTab } from './settingsOptions';
import { buildSettingsPageStateSections } from './settingsPageStateSections';
import {
    useAvatarProviderConfig,
    type AvatarProviderConfig
} from './useAvatarProviderConfig';
import { useSettingsActions } from './useSettingsActions';
import { useSettingsCommit } from './useSettingsCommit';
import { useSettingsEffects } from './useSettingsEffects';
import {
    useSettingsIntegrations,
    type SettingsIntegrationPrefs
} from './useSettingsIntegrations';

const SETTINGS_PREFERENCE_KEYS = Object.keys(DEFAULT_PREFERENCES) as Array<
    keyof PreferencesSnapshot
>;

type SettingsSqliteTableSizes = Record<string, unknown>;
type SettingsConfigTreeData = Record<string, unknown>;
type SettingsTableLimitsDraft = {
    maxTableSize: string;
    searchLimit: string;
};
type PreferenceAction = () => void;
type SettingsIntegrationBoolKey = Extract<
    keyof SettingsIntegrationPrefs,
    'translationAPI' | 'youtubeAPI'
>;

export function useSettingsPageState() {
    const locale = useShellStore((state) => state.locale);
    const zoomLevel = useShellStore((state) => state.zoomLevel);
    const lastSettingsTab = useShellStore((state) => state.lastSettingsTab);
    const setLastSettingsTab = useShellStore(
        (state) => state.setLastSettingsTab
    );
    const favoriteFriendGroups = useFavoriteStore(
        (state) => state.favoriteFriendGroups
    );
    const localFriendFavoriteGroups = useFavoriteStore(
        (state) => state.localFriendFavoriteGroups
    );
    const preferenceState = usePreferencesStore(
        useShallow((state) => {
            const snapshot: Record<string, unknown> = {};
            for (const key of SETTINGS_PREFERENCE_KEYS) {
                snapshot[key] = state[key];
            }
            return snapshot;
        })
    );
    const prefs = useMemo(
        () => normalizePreferenceSnapshot(preferenceState),
        [preferenceState]
    );
    const setPrefs = useCallback(
        (
            value:
                | PreferencesSnapshot
                | ((current: PreferencesSnapshot) => Record<string, unknown>)
        ) => {
            const store = usePreferencesStore.getState();
            const current = normalizePreferenceSnapshot(store);
            const next = typeof value === 'function' ? value(current) : value;
            store.patchPreferences(normalizePreferenceSnapshot(next));
        },
        []
    );
    const [sqliteTableSizes, setSqliteTableSizes] =
        useState<SettingsSqliteTableSizes>({});
    const [appDataDirState, setAppDataDirState] =
        useState<AppDataDirState | null>(null);
    const [purgeDialogOpen, setPurgeDialogOpen] = useState(false);
    const [purgePeriod, setPurgePeriod] = useState('180');
    const [purgeInProgress, setPurgeInProgress] = useState(false);
    const [onlineVisitCount, setOnlineVisitCount] = useState<number | null>(
        null
    );
    const [configTreeData, setConfigTreeData] =
        useState<SettingsConfigTreeData>({});
    const localFavoriteFriendsGroups = prefs.localFavoriteFriendsGroups;
    const setLocalFavoriteFriendsGroups = useCallback((groups: string[]) => {
        usePreferencesStore.getState().patchPreferences({
            localFavoriteFriendsGroups: groups
        });
    }, []);
    const [zoomInput, setZoomInput] = useState('100');
    const [ttsVoices, setTtsVoices] = useState<TtsVoice[]>([]);
    const [notificationTtsTest, setNotificationTtsTest] = useState('');
    const [customFontDialogOpen, setCustomFontDialogOpen] = useState(false);
    const [customFontDraft, setCustomFontDraft] = useState({
        primary: '',
        secondary: '',
        override: ''
    });
    const [customFontOptions, setCustomFontOptions] = useState<string[]>([]);
    const [customFontOptionsLoading, setCustomFontOptionsLoading] =
        useState(false);
    const [searchParams, setSearchParams] = useSearchParams();
    const requestedTab = searchParams.get('tab') ?? '';
    const activeSettingsTab = resolveActiveSettingsTab(
        requestedTab,
        lastSettingsTab
    );

    useEffect(() => {
        if (
            requestedTab === activeSettingsTab &&
            requestedTab !== lastSettingsTab
        ) {
            setLastSettingsTab(requestedTab);
        }
    }, [activeSettingsTab, lastSettingsTab, requestedTab, setLastSettingsTab]);

    function setActiveSettingsTab(tab: string) {
        setLastSettingsTab(tab);
        setSearchParams(
            (current) => {
                current.set('tab', tab);
                return current;
            },
            { replace: true }
        );
    }
    const [
        wristFeedNotificationsDialogOpen,
        setWristFeedNotificationsDialogOpen
    ] = useState(false);
    const [vrNotificationsDialogOpen, setVrNotificationsDialogOpen] =
        useState(false);
    const [hmdNotificationsDialogOpen, setHmdNotificationsDialogOpen] =
        useState(false);
    const [desktopNotificationsDialogOpen, setDesktopNotificationsDialogOpen] =
        useState(false);
    const [desktopWidgetDialogOpen, setDesktopWidgetDialogOpen] =
        useState(false);
    const [webhookNotificationsDialogOpen, setWebhookNotificationsDialogOpen] =
        useState(false);
    const [ttsNotificationsDialogOpen, setTtsNotificationsDialogOpen] =
        useState(false);
    const [notificationTtsTestVisible, setNotificationTtsTestVisible] =
        useState(false);
    const [tablePageSizesDialogOpen, setTablePageSizesDialogOpen] =
        useState(false);
    const [tableLimitsDialogOpen, setTableLimitsDialogOpen] = useState(false);
    const [tableLimitsDraft, setTableLimitsDraft] =
        useState<SettingsTableLimitsDraft>({
            maxTableSize: String(DEFAULT_MAX_TABLE_SIZE),
            searchLimit: String(DEFAULT_SEARCH_LIMIT)
        });
    const [avatarProviderDialogOpen, setAvatarProviderDialogOpen] =
        useState(false);
    const commit = useSettingsCommit();

    const {
        discordPrefs,
        translationDefaultModel,
        integrationPrefs,
        integrationStatus,
        llmEndpoints,
        openTranslationApiDialog,
        openYoutubeApiDialog,
        saveDiscordBoolPreference,
        saveDiscordListeningText,
        saveTranslationApiConfig,
        saveYoutubeApiKey,
        setIntegrationValue,
        setTranslationApiDialogOpen,
        setTranslationDraftValue,
        setYoutubeApiDialogOpen,
        setYoutubeApiKeyDraft,
        testTranslationApiConfig,
        translationApiDialogOpen,
        translationDraft,
        youtubeApiDialogOpen,
        youtubeApiKeyDraft
    } = useSettingsIntegrations({
        commit
    });
    const {
        addAvatarProvider,
        applyAvatarProviderConfig,
        avatarProviderConfig,
        avatarProviderConfigRef,
        removeAvatarProvider,
        saveAvatarProviderConfig,
        saveAvatarProviderField,
        updateAvatarProvider
    } = useAvatarProviderConfig({
        commit
    });

    const {
        addFeedHiddenUser,
        savePreferenceValue,
        saveBoolPreference,
        saveStringPreference,
        saveFontFamilyPreference,
        selectCjkFontPack,
        openCustomFontDialog,
        saveCustomFontFamily,
        saveTrustColor,
        resetTrustColors,
        refreshSqliteTableSizes,
        refreshConfigTreeData,
        refreshOnlineVisits,
        openTablePageSizesDialog,
        openTableLimitsDialog,
        saveTableLimitsDialog,
        toggleLocalFavoriteFriendsGroup,
        speakNotificationTts,
        saveNotificationTtsMode,
        saveNotificationTtsVoice,
        deleteAllScreenshotMetadata,
        promptAutoLoginDelaySeconds,
        promptBackgroundModeDelayMinutes,
        resetUgcFolder,
        purgeAvatarFeedData,
        openUgcFolderSelector,
        handleCropInstancePrintsChange,
        handleGameLogDisabledChange,
        handleFeedPersistenceDisabledChange,
        migrateLegacyVrcxData,
        openAppDataDirSelector,
        resetAppDataDir,
        cleanupAppDataDir,
        dismissAppDataDirCleanup,
        removeFeedHiddenUser,
        saveOverlayActivityFilters,
        saveVrNotificationActivityFilters,
        saveHmdNotificationActivityFilters,
        saveDesktopNotificationActivityFilters,
        saveDesktopWidgetActivityFilters,
        saveWebhookActivityFilters,
        saveTtsNotificationActivityFilters,
        saveWristOverlayEnabled,
        setProxyEnabledPreference: saveProxyEnabledPreference,
        searchLimitError,
        tableLimitsSaveDisabled,
        tableMaxSizeError
    } = useSettingsActions({
        commit,
        customFontDraft,
        localFavoriteFriendsGroups,
        prefs,
        purgePeriod,
        setAppDataDirState,
        setConfigTreeData,
        setCustomFontDialogOpen,
        setCustomFontDraft,
        setCustomFontOptions,
        setCustomFontOptionsLoading,
        setLocalFavoriteFriendsGroups,
        setOnlineVisitCount,
        setPrefs,
        setPurgeDialogOpen,
        setPurgeInProgress,
        setSqliteTableSizes,
        setTableLimitsDialogOpen,
        setTableLimitsDraft,
        setTablePageSizesDialogOpen,
        tableLimitsDraft
    });
    useSettingsEffects({
        applyAvatarProviderConfig,
        notificationTtsVoiceNative: prefs.notificationTTSVoiceNative,
        resetNotificationTtsVoice: () => {
            void saveStringPreference(
                'notificationTTSVoiceNative',
                'notificationTTSVoiceNative',
                ''
            );
        },
        setAppDataDirState,
        setTtsVoices,
        setZoomInput,
        zoomLevel
    });
    const {
        favoriteFriendGroupOptions,
        localFavoriteFriendGroupOptions,
        remoteFavoriteFriendGroupOptions,
        selectedFavoriteFriendGroupLabel
    } = useMemo(
        () =>
            buildFavoriteFriendGroupOptions({
                favoriteFriendGroups,
                localFriendFavoriteGroups,
                localFavoriteFriendsGroups
            }),
        [
            favoriteFriendGroups,
            localFavoriteFriendsGroups,
            localFriendFavoriteGroups
        ]
    );

    function normalizeProfileBioScanMinAgeMinutes(value: string) {
        const parsed = Number.parseInt(value, 10);
        if (!Number.isFinite(parsed)) {
            return 720;
        }
        return Math.min(MINUTES_PER_DAY, Math.max(5, parsed));
    }

    function normalizeRecentActionCooldownMinutes(value: string) {
        const parsed = Number.parseInt(value, 10);
        if (!Number.isFinite(parsed)) {
            return 60;
        }
        return Math.min(MINUTES_PER_DAY, Math.max(1, parsed));
    }

    async function saveInterfaceZoomLevel(value: string | number) {
        let savedZoom = zoomLevel;
        const saved = await commit(async () => {
            savedZoom = await setZoomLevelPreference(value);
        });
        if (saved) {
            setZoomInput(String(savedZoom));
        }
    }

    function saveIntegrationBoolPreference(
        key: SettingsIntegrationBoolKey,
        value: boolean,
        action: PreferenceAction
    ) {
        commit(action, () => {
            const previous = integrationPrefs[key];
            setIntegrationValue(key, value);
            return () => setIntegrationValue(key, previous);
        });
    }

    const { saveAvatarProviderEnabled } = useStableCommands({
        saveAvatarProviderEnabled: (value: boolean) => {
            const previousConfig = avatarProviderConfigRef.current;
            const nextConfig: AvatarProviderConfig = {
                ...previousConfig,
                enabled: value
            };
            commit(
                () => saveAvatarProviderConfig(nextConfig),
                () => {
                    applyAvatarProviderConfig(nextConfig);
                    return () => applyAvatarProviderConfig(previousConfig);
                }
            );
        }
    });

    return buildSettingsPageStateSections({
        activeSettingsTab,
        addFeedHiddenUser,
        addAvatarProvider,
        appDataDirState,
        applyAvatarProviderConfig,
        avatarProviderConfig,
        avatarProviderDialogOpen,
        commit,
        configTreeData,
        customFontDialogOpen,
        customFontDraft,
        customFontOptions,
        customFontOptionsLoading,
        deleteAllScreenshotMetadata,
        desktopNotificationsDialogOpen,
        desktopWidgetDialogOpen,
        discordPrefs,
        favoriteFriendGroupOptions,
        translationDefaultModel,
        handleCropInstancePrintsChange,
        handleGameLogDisabledChange,
        handleFeedPersistenceDisabledChange,
        integrationPrefs,
        integrationStatus,
        hmdNotificationsDialogOpen,
        llmEndpoints,
        locale,
        localFavoriteFriendGroupOptions,
        localFavoriteFriendsGroups,
        migrateLegacyVrcxData,
        normalizeProfileBioScanMinAgeMinutes,
        normalizeRecentActionCooldownMinutes,
        notificationTtsTest,
        notificationTtsTestVisible,
        onlineVisitCount,
        openAppDataDirSelector,
        cleanupAppDataDir,
        dismissAppDataDirCleanup,
        openCustomFontDialog,
        openTableLimitsDialog,
        openTablePageSizesDialog,
        openTranslationApiDialog,
        openUgcFolderSelector,
        openYoutubeApiDialog,
        prefs,
        promptAutoLoginDelaySeconds,
        promptBackgroundModeDelayMinutes,
        purgeAvatarFeedData,
        purgeDialogOpen,
        purgeInProgress,
        purgePeriod,
        refreshConfigTreeData,
        refreshOnlineVisits,
        refreshSqliteTableSizes,
        remoteFavoriteFriendGroupOptions,
        removeFeedHiddenUser,
        removeAvatarProvider,
        resetAppDataDir,
        resetTrustColors,
        resetUgcFolder,
        saveAvatarProviderConfig,
        saveAvatarProviderEnabled,
        saveAvatarProviderField,
        saveBoolPreference,
        saveCustomFontFamily,
        saveDiscordBoolPreference,
        saveDiscordListeningText,
        saveFontFamilyPreference,
        saveIntegrationBoolPreference,
        saveInterfaceZoomLevel,
        saveNotificationTtsMode,
        saveNotificationTtsVoice,
        savePreferenceValue,
        saveStringPreference,
        saveTableLimitsDialog,
        saveTranslationApiConfig,
        saveTrustColor,
        saveOverlayActivityFilters,
        saveVrNotificationActivityFilters,
        saveHmdNotificationActivityFilters,
        saveDesktopNotificationActivityFilters,
        saveDesktopWidgetActivityFilters,
        saveWebhookActivityFilters,
        saveTtsNotificationActivityFilters,
        saveWristOverlayEnabled,
        saveYoutubeApiKey,
        searchLimitError,
        selectCjkFontPack,
        selectedFavoriteFriendGroupLabel,
        setAccessibleStatusIndicatorsPreference,
        setActiveSettingsTab,
        setAppLanguagePreference,
        setAvatarProviderDialogOpen,
        setCloseToTrayPreference,
        setConfigTreeData,
        setCustomFontDialogOpen,
        setCustomFontDraft,
        setDataTableStripedPreference,
        setDesktopNotificationsDialogOpen,
        setDesktopWidgetDialogOpen,
        setHmdNotificationsDialogOpen,
        setIntConfigPreference,
        setIntegrationValue,
        setNotificationLayoutPreference,
        setNotificationTtsTest,
        setNotificationTtsTestVisible,
        setPrefs,
        setPurgeDialogOpen,
        setProxyEnabledPreference: saveProxyEnabledPreference,
        setPurgePeriod,
        setProfileBioScanMinAgeMinutesPreference,
        setRecentActionCooldownEnabledPreference,
        setRecentActionCooldownMinutesPreference,
        setSaveInstanceEmojiPreference,
        setSaveInstancePrintsPreference,
        setSaveInstanceStickersPreference,
        setScreenshotHelperCopyToClipboardPreference,
        setScreenshotHelperModifyFilenamePreference,
        setScreenshotHelperPreference,
        setShowNewDashboardButtonPreference,
        setStartAsMinimizedPreference,
        setStartAtWindowsStartupPreference,
        setSystemWindowFramePreference,
        setTableDensityPreference,
        setTableLimitsDialogOpen,
        setTableLimitsDraft,
        setTablePageSizesDialogOpen,
        setTranslationApiDialogOpen,
        setTranslationDraftValue,
        setTranslationApiEnabledPreference,
        setTtsNotificationsDialogOpen,
        setVrNotificationsDialogOpen,
        setWebhookNotificationsDialogOpen,
        setWristFeedNotificationsDialogOpen,
        setYoutubeApiDialogOpen,
        setYoutubeApiEnabledPreference,
        setYoutubeApiKeyDraft,
        setZoomInput,
        setZoomLevelPreference,
        sqliteTableSizes,
        speakNotificationTts,
        tableLimitsDialogOpen,
        tableLimitsDraft,
        tableLimitsSaveDisabled,
        tableMaxSizeError,
        tablePageSizesDialogOpen,
        testTranslationApiConfig,
        translationApiDialogOpen,
        translationDraft,
        ttsVoices,
        ttsNotificationsDialogOpen,
        toggleLocalFavoriteFriendsGroup,
        updateAvatarProvider,
        vrNotificationsDialogOpen,
        webhookNotificationsDialogOpen,
        wristFeedNotificationsDialogOpen,
        youtubeApiDialogOpen,
        youtubeApiKeyDraft,
        zoomInput,
        zoomLevel
    });
}
