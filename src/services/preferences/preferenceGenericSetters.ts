import { STORAGE_KEYS, writeStoredText } from '@/lib/browserStorage';
import { normalizeLanguageCode } from '@/localization/locales';
import { commands } from '@/platform/tauri/bindings';
import configRepository from '@/repositories/configRepository';
import storageRepository from '@/repositories/storageRepository';
import {
    APP_CJK_FONT_PACK_DEFAULT_KEY,
    APP_FONT_DEFAULT_KEY
} from '@/shared/constants/fonts';
import { MINUTES_PER_DAY } from '@/shared/constants/time';
import { TRUST_COLOR_DEFAULTS } from '@/shared/constants/trustColors';
import {
    isValidTrustColor,
    normalizeTrustColors
} from '@/shared/utils/trustColors';
import { useFeedLiveStore } from '@/state/feedLiveStore';
import { normalizeFeedHiddenUsers } from '@/state/preferencesStore';
import type { TrustColorKey } from '@/state/preferencesStore';
import { usePreferencesStore } from '@/state/preferencesStore';
import {
    normalizeNavWidth,
    type NotificationLayout,
    type TableDensity,
    type ThemeMode,
    useShellStore
} from '@/state/shellStore';

import {
    configureRecentActionCooldown,
    readRecentActionCooldown
} from '../recentActionService';
import {
    removeShellMenuNotify,
    setShellNotificationIconDot,
    setShellNotificationLayout,
    setShellTaskbarIconDot
} from '../shellNotificationDotService';
import {
    applyAppFontPreferences,
    applyThemeColor,
    applyThemeMode,
    applyZoomLevel,
    getCommunityThemeAppearanceThemeMode,
    isCommunityThemeAppearanceControlled,
    normalizeZoomLevel,
    resolveThemeColor
} from '../themeService';
import { applyTrustColorClasses } from '../trustColorService';
import {
    DEFAULT_TABLE_PAGE_SIZE,
    DEFAULT_TABLE_PAGE_SIZES
} from './preferencesConstants';
import {
    appLanguageChanged,
    applyAccessibleStatusClass,
    applyDataTableStripedClass,
    applyReducedMotionAndBlurClass,
    applyTableDensityClass,
    normalizePreferenceKey,
    normalizeStringList,
    normalizeTableLimits,
    normalizeTablePageSize,
    normalizeTablePageSizes,
    patchPreferences,
    patchPreferenceValue,
    publishPreferenceChanged,
    resolveTablePageSize,
    setDocumentLanguage
} from './preferencesCore';
import type {
    BoolConfigPreferenceKey,
    IntConfigPreferenceKey,
    IntConfigPreferenceOptions,
    ProxyPreferenceOptions,
    ProxyServerPreferenceOptions,
    StringConfigPreferenceKey
} from './preferencesTypes';

export async function setAppLanguagePreference(language: string | null) {
    const nextLanguage = normalizeLanguageCode(language);
    useShellStore.getState().setLocale(nextLanguage);
    setDocumentLanguage(nextLanguage);
    await configRepository.setString('appLanguage', nextLanguage);
    const [fontFamily, cjkFontPack, customFontFamily] = await Promise.all([
        configRepository.getString('VRCX_fontFamily', APP_FONT_DEFAULT_KEY),
        configRepository.getString(
            'VRCX_cjkFontPack',
            APP_CJK_FONT_PACK_DEFAULT_KEY
        ),
        configRepository.getString('customFontFamily', '')
    ]);
    applyAppFontPreferences({
        fontFamily,
        customFontFamily,
        cjkFontPack,
        locale: nextLanguage
    });
    await appLanguageChanged(nextLanguage);
}

export async function setThemeModePreference(themeMode: ThemeMode) {
    if (isCommunityThemeAppearanceControlled()) {
        return getCommunityThemeAppearanceThemeMode();
    }

    const nextThemeMode = themeMode;
    await configRepository.setString('ThemeMode', nextThemeMode);
    if (nextThemeMode !== 'system' && nextThemeMode !== 'light') {
        await configRepository.setString('lastDarkTheme', nextThemeMode);
    }
    await applyThemeMode(nextThemeMode);
}

export async function setThemeColorPreference(themeColor: string) {
    const nextThemeColor = resolveThemeColor(themeColor);
    await configRepository.setString('VRCX_themeColor', nextThemeColor);
    applyThemeColor(nextThemeColor);
    return nextThemeColor;
}

export async function setZoomLevelPreference(value: string | number) {
    const zoomLevel = normalizeZoomLevel(value);
    await configRepository.setString('VRCX_ZoomLevel', String(zoomLevel));
    await applyZoomLevel(zoomLevel);
    return zoomLevel;
}

export async function setNavbarCollapsedPreference(collapsed: boolean) {
    const isCollapsed = collapsed;
    useShellStore.getState().setSidebarOpen(!isCollapsed);
    await configRepository.setBool('navIsCollapsed', isCollapsed);
    patchPreferences({ navIsCollapsed: isCollapsed });
}

export async function setRightSidebarOpenPreference(open: boolean) {
    const isOpen = open;
    useShellStore.getState().setRightSidebarOpen(isOpen);
    await configRepository.setBool('rightSidebarOpen', isOpen);
}

export async function setNavWidthPreference(value: string | number) {
    const width = normalizeNavWidth(value);
    useShellStore.getState().setNavWidth(width);
    writeStoredText(STORAGE_KEYS.navPanelWidth, String(width));
    patchPreferences({ navPanelWidth: width });
    return width;
}

export async function setNotificationLayoutPreference(
    layout: NotificationLayout
) {
    await configRepository.setString('notificationLayout', layout);
    setShellNotificationLayout(layout);
    patchPreferences({ notificationLayout: layout });
    publishPreferenceChanged('notificationLayout', layout);
    return layout;
}

export async function setDataTableStripedPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('dataTableStriped', enabled);
    applyDataTableStripedClass(enabled);
    patchPreferences({ dataTableStriped: enabled });
    publishPreferenceChanged('dataTableStriped', enabled);
}

export async function setTableDensityPreference(value: TableDensity) {
    useShellStore.getState().setTableDensity(value);
    applyTableDensityClass(value);
    await configRepository.setString('VRCX_tableDensity', value);
    patchPreferences({ tableDensity: value });
}

export async function setAccessibleStatusIndicatorsPreference(value: boolean) {
    applyAccessibleStatusClass(value);
    await configRepository.setBool('VRCX_accessibleStatusIndicators', value);
    patchPreferences({ accessibleStatusIndicators: value });
}

export async function setShowNewDashboardButtonPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_showNewDashboardButton', enabled);
    patchPreferences({ showNewDashboardButton: enabled });
    publishPreferenceChanged('VRCX_showNewDashboardButton', enabled);
}

export async function setRecentActionCooldownEnabledPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('recentActionCooldownEnabled', enabled);
    configureRecentActionCooldown({ enabled });
    patchPreferences({ recentActionCooldownEnabled: enabled });
    publishPreferenceChanged('recentActionCooldownEnabled', enabled);
}

export async function setRecentActionCooldownMinutesPreference(
    value: string | number
) {
    const parsed = Number.parseInt(String(value), 10);
    const minutes = Number.isNaN(parsed)
        ? 60
        : Math.min(MINUTES_PER_DAY, Math.max(1, parsed));
    await configRepository.setInt('recentActionCooldownMinutes', minutes);
    configureRecentActionCooldown({
        ...readRecentActionCooldown(),
        minutes
    });
    patchPreferences({ recentActionCooldownMinutes: minutes });
    publishPreferenceChanged('recentActionCooldownMinutes', minutes);
    return minutes;
}

/**
 * Staleness threshold of the friend-bio scanner, in minutes.
 *
 * Mirrors the Rust clamp (`PROFILE_BIO_SCAN_MIN_AGE_MINUTES_MIN/MAX`): below 5
 * the scanner would hammer VRChat, above one day the setting stops making
 * sense.
 */
export async function setProfileBioScanMinAgeMinutesPreference(
    value: string | number
) {
    const parsed = Number.parseInt(String(value), 10);
    const minutes = Number.isNaN(parsed)
        ? 720
        : Math.min(MINUTES_PER_DAY, Math.max(5, parsed));
    await configRepository.setInt('profileBioScanMinAgeMinutes', minutes);
    patchPreferences({ profileBioScanMinAgeMinutes: minutes });
    publishPreferenceChanged('profileBioScanMinAgeMinutes', minutes);
    return minutes;
}

export async function setScreenshotHelperPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_screenshotHelper', enabled);
    patchPreferences({ screenshotHelper: enabled });
}

export async function setScreenshotHelperModifyFilenamePreference(
    value: boolean
) {
    const enabled = value;
    await configRepository.setBool(
        'VRCX_screenshotHelperModifyFilename',
        enabled
    );
    patchPreferences({ screenshotHelperModifyFilename: enabled });
}

export async function setScreenshotHelperCopyToClipboardPreference(
    value: boolean
) {
    const enabled = value;
    await configRepository.setBool(
        'VRCX_screenshotHelperCopyToClipboard',
        enabled
    );
    patchPreferences({ screenshotHelperCopyToClipboard: enabled });
}

export async function setSaveInstancePrintsPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_saveInstancePrints', enabled);
    patchPreferences({ saveInstancePrints: enabled });
}

export async function setCropInstancePrintsPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_cropInstancePrints', enabled);
    patchPreferences({ cropInstancePrints: enabled });
}

export async function setSaveInstanceStickersPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_saveInstanceStickers', enabled);
    patchPreferences({ saveInstanceStickers: enabled });
}

export async function setSaveInstanceEmojiPreference(value: boolean) {
    const enabled = value;
    await configRepository.setBool('VRCX_saveInstanceEmoji', enabled);
    patchPreferences({ saveInstanceEmoji: enabled });
}

export async function setUserGeneratedContentPathPreference(value: string) {
    const nextPath = value;
    await configRepository.setString('userGeneratedContentPath', nextPath);
    patchPreferences({ userGeneratedContentPath: nextPath });
    return nextPath;
}

export async function setStartAtWindowsStartupPreference(value: boolean) {
    const enabled = await commands.appSetStartup(value);
    configRepository.applyServerEntry('StartAtWindowsStartup', String(enabled));
    patchPreferences({ isStartAtWindowsStartup: enabled });
    publishPreferenceChanged('StartAtWindowsStartup', enabled);
}

export async function setStartAsMinimizedPreference(value: boolean) {
    const enabled = value;
    await storageRepository.setString(
        'VRCX_StartAsMinimizedState',
        String(enabled)
    );
    patchPreferences({ isStartAsMinimizedState: enabled });
    publishPreferenceChanged('VRCX_StartAsMinimizedState', enabled);
}

export async function setCloseToTrayPreference(value: boolean) {
    const enabled = value;
    await storageRepository.setString('VRCX_CloseToTray', String(enabled));
    patchPreferences({ isCloseToTray: enabled });
    publishPreferenceChanged('VRCX_CloseToTray', enabled);
}

export async function setSystemWindowFramePreference(value: boolean) {
    const enabled = value;
    await storageRepository.setString(
        'VRCX_SystemWindowFrame',
        String(enabled)
    );
    await storageRepository.flush();
    patchPreferences({ systemWindowFrame: enabled });
    publishPreferenceChanged('VRCX_SystemWindowFrame', enabled);
}

export async function setBoolConfigPreference(
    key: BoolConfigPreferenceKey,
    value: boolean
) {
    const enabled = value;
    await configRepository.setBool(key, enabled);
    const normalizedKey = normalizePreferenceKey(key);
    if (normalizedKey === 'notificationIconDot') {
        setShellNotificationIconDot(enabled);
    } else if (normalizedKey === 'taskbarIconDot') {
        setShellTaskbarIconDot(enabled);
    } else if (normalizedKey === 'friendLogNotificationDot' && !enabled) {
        removeShellMenuNotify('friend-log');
    } else if (normalizedKey === 'hideNicknames') {
        useShellStore.getState().setAppearancePreferences({
            hideNicknames: enabled
        });
    } else if (normalizedKey === 'dtHour12') {
        const state = useShellStore.getState();
        state.setDatePreferences({
            dateCulture: state.dateCulture,
            dateIsoFormat: state.dateIsoFormat,
            dateHour12: enabled
        });
    } else if (normalizedKey === 'dtIsoFormat') {
        const state = useShellStore.getState();
        state.setDatePreferences({
            dateCulture: state.dateCulture,
            dateIsoFormat: enabled,
            dateHour12: state.dateHour12
        });
    } else if (normalizedKey === 'reducedMotionAndBlur') {
        applyReducedMotionAndBlurClass(enabled);
    }
    patchPreferenceValue(key, enabled);
    publishPreferenceChanged(key, enabled);
}

export async function setGameLogPersistenceDisabledPreference(
    disabled: boolean
) {
    await commands.appGameLogPersistenceSetDisabled(disabled);
    patchPreferenceValue('gameLogDisabled', disabled);
    publishPreferenceChanged('gameLogDisabled', disabled);
}

export async function setFeedPersistenceDisabledPreference(disabled: boolean) {
    await commands.appFeedPersistenceSetDisabled(disabled);
    useFeedLiveStore.getState().resetFeedLive();
    patchPreferenceValue('feedPersistenceDisabled', disabled);
    publishPreferenceChanged('feedPersistenceDisabled', disabled);
}

export async function setStringConfigPreference(
    key: StringConfigPreferenceKey,
    value: string
) {
    await configRepository.setString(key, value);
    patchPreferenceValue(key, value);
    publishPreferenceChanged(key, value);
}

export async function setIntConfigPreference(
    key: IntConfigPreferenceKey,
    value: string | number,
    {
        min = Number.MIN_SAFE_INTEGER,
        max = Number.MAX_SAFE_INTEGER,
        fallback = 0
    }: IntConfigPreferenceOptions = {}
) {
    const parsed = Number.parseInt(String(value), 10);
    const nextValue = Number.isNaN(parsed)
        ? fallback
        : Math.min(max, Math.max(min, parsed));
    await configRepository.setInt(key, nextValue);
    patchPreferenceValue(key, nextValue);
    publishPreferenceChanged(key, nextValue);
    return nextValue;
}

export async function setProxyServerPreference(
    value: string,
    { restart = false }: ProxyServerPreferenceOptions = {}
) {
    const nextProxyServer = String(value ?? '').trim();
    await storageRepository.setString('VRCX_ProxyServer', nextProxyServer);
    patchPreferences({ proxyServer: nextProxyServer });
    publishPreferenceChanged('VRCX_ProxyServer', nextProxyServer);
    if (restart) {
        await commands.appRestartApplication();
    }
    return nextProxyServer;
}

export async function setProxyEnabledPreference(
    value: boolean,
    { restart = false }: ProxyPreferenceOptions = {}
) {
    const proxyEnabled = value === true;
    await storageRepository.setString(
        'VRCX_ProxyEnabled',
        String(proxyEnabled)
    );
    patchPreferences({ proxyEnabled });
    publishPreferenceChanged('VRCX_ProxyEnabled', proxyEnabled);
    if (restart) {
        await commands.appRestartApplication();
    }
    return proxyEnabled;
}

export async function setTablePageSizesPreference(value: unknown) {
    const tablePageSizes = normalizeTablePageSizes(value);
    const currentTablePageSize = normalizeTablePageSize(
        usePreferencesStore.getState().preferencesHydrated
            ? usePreferencesStore.getState().tablePageSize
            : await configRepository.getInt(
                  'VRCX_tablePageSize',
                  DEFAULT_TABLE_PAGE_SIZE
              )
    );
    const nextTablePageSize = resolveTablePageSize(
        currentTablePageSize,
        tablePageSizes
    );
    const entries: Array<[string, string]> = [
        ['VRCX_tablePageSizes', JSON.stringify(tablePageSizes)]
    ];
    if (nextTablePageSize !== currentTablePageSize) {
        entries.push(['VRCX_tablePageSize', String(nextTablePageSize)]);
    }
    await configRepository.setMany(entries);
    patchPreferences({
        tablePageSize: nextTablePageSize,
        tablePageSizes
    });
    publishPreferenceChanged('VRCX_tablePageSizes', tablePageSizes);
    if (nextTablePageSize !== currentTablePageSize) {
        publishPreferenceChanged('VRCX_tablePageSize', nextTablePageSize);
    }
    return tablePageSizes;
}

export async function getTablePageSizePreference(
    fallback: number = DEFAULT_TABLE_PAGE_SIZE
) {
    const preferenceState = usePreferencesStore.getState();
    if (preferenceState.preferencesHydrated) {
        return preferenceState.tablePageSize;
    }
    return configRepository.getInt('VRCX_tablePageSize', fallback);
}

export async function getTablePageSizesPreference(
    fallback: number[] = DEFAULT_TABLE_PAGE_SIZES
) {
    const preferenceState = usePreferencesStore.getState();
    if (preferenceState.preferencesHydrated) {
        return preferenceState.tablePageSizes;
    }
    return configRepository.getArray('VRCX_tablePageSizes', fallback);
}

export async function setTableLimitsPreference(value: unknown) {
    const tableLimits = normalizeTableLimits(value);
    await configRepository.setMany([
        ['maxTableSize_v2', String(tableLimits.maxTableSize)],
        ['searchLimit', String(tableLimits.searchLimit)]
    ]);
    patchPreferences({ tableLimits });
    publishPreferenceChanged('maxTableSize_v2', tableLimits.maxTableSize);
    publishPreferenceChanged('searchLimit', tableLimits.searchLimit);
    return tableLimits;
}

export async function loadTrustColorPreference() {
    const trustColor = normalizeTrustColors(
        await configRepository
            .getObject('VRCX_trustColor', TRUST_COLOR_DEFAULTS)
            .catch(() => TRUST_COLOR_DEFAULTS)
    );
    applyTrustColorClasses(trustColor);
    patchPreferences({ trustColor });
    publishPreferenceChanged('VRCX_trustColor', trustColor);
    return trustColor;
}

export async function setTrustColorPreference(
    key: TrustColorKey,
    value: string
) {
    if (
        !Object.prototype.hasOwnProperty.call(TRUST_COLOR_DEFAULTS, key) ||
        !isValidTrustColor(value)
    ) {
        throw new Error('Invalid color. Use #RRGGBB.');
    }
    const trustColor = normalizeTrustColors({
        ...usePreferencesStore.getState().trustColor,
        [key]: value
    });
    await configRepository.setObject('VRCX_trustColor', trustColor);
    applyTrustColorClasses(trustColor);
    patchPreferences({ trustColor });
    publishPreferenceChanged('VRCX_trustColor', trustColor);
    return trustColor;
}

export async function resetTrustColorsPreference() {
    const trustColor = normalizeTrustColors(TRUST_COLOR_DEFAULTS);
    await configRepository.setObject('VRCX_trustColor', trustColor);
    applyTrustColorClasses(trustColor);
    patchPreferences({ trustColor });
    publishPreferenceChanged('VRCX_trustColor', trustColor);
    return trustColor;
}

export async function setLocalFavoriteFriendsGroupsPreference(value: string[]) {
    const localFavoriteFriendsGroups = normalizeStringList(value);
    await configRepository.setArray(
        'localFavoriteFriendsGroups',
        localFavoriteFriendsGroups
    );
    patchPreferences({ localFavoriteFriendsGroups });
    publishPreferenceChanged(
        'localFavoriteFriendsGroups',
        localFavoriteFriendsGroups
    );
    return localFavoriteFriendsGroups;
}

async function setFeedHiddenUsersPreference(value: string[]) {
    const feedHiddenUsers = normalizeFeedHiddenUsers(value);
    await configRepository.setString(
        'feedHiddenUsers',
        JSON.stringify(feedHiddenUsers)
    );
    patchPreferences({ feedHiddenUsers });
    publishPreferenceChanged('feedHiddenUsers', feedHiddenUsers);
    return feedHiddenUsers;
}

export async function addFeedHiddenUserPreference(userId: string) {
    const current = normalizeFeedHiddenUsers(
        usePreferencesStore.getState().feedHiddenUsers
    );
    const [normalizedUserId] = normalizeFeedHiddenUsers([userId]);
    if (!normalizedUserId || current.includes(normalizedUserId)) {
        return current;
    }
    return setFeedHiddenUsersPreference([...current, normalizedUserId]);
}

export async function removeFeedHiddenUserPreference(userId: string) {
    const [normalizedUserId] = normalizeFeedHiddenUsers([userId]);
    const current = normalizeFeedHiddenUsers(
        usePreferencesStore.getState().feedHiddenUsers
    );
    const next = normalizedUserId
        ? current.filter((id) => id !== normalizedUserId)
        : current;
    if (next.length === current.length) {
        return current;
    }
    return setFeedHiddenUsersPreference(next);
}
