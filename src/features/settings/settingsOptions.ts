import type { TranslationProvider } from '@/platform/tauri/bindings';
import { AVATAR_AUTO_CLEANUP_OPTIONS } from '@/shared/constants/settings';
import { SETTINGS_TABS } from '@/shared/constants/settingsManifest';

export const notificationLayoutOptions = [
    [
        'notification-center',
        'view.settings.notifications.notifications.layout_notification_center'
    ],
    ['table', 'view.settings.notifications.notifications.layout_table']
] as const;

export const desktopWidgetOrderOptions = [
    [
        'top',
        'view.settings.notifications.notifications.desktop_widget.order_newest_top'
    ],
    [
        'bottom',
        'view.settings.notifications.notifications.desktop_widget.order_newest_bottom'
    ]
] as const;

export const desktopToastOptions = [
    ['Never', 'view.settings.notifications.notifications.conditions.never'],
    [
        'Desktop Mode',
        'view.settings.notifications.notifications.conditions.desktop'
    ],
    [
        'Inside VR',
        'view.settings.notifications.notifications.conditions.inside_vr'
    ],
    [
        'Outside VR',
        'view.settings.notifications.notifications.conditions.outside_vr'
    ],
    [
        'Game Running',
        'view.settings.notifications.notifications.conditions.inside_vrchat'
    ],
    [
        'Game Closed',
        'view.settings.notifications.notifications.conditions.outside_vrchat'
    ],
    ['Always', 'view.settings.notifications.notifications.conditions.always']
] as const;

export const groupInviteAutoDeclineOptions = [
    ['Off', 'view.settings.social.interaction.auto_decline_group_invites_off'],
    [
        'NonFriends',
        'view.settings.social.interaction.auto_decline_group_invites_non_friends'
    ],
    [
        'Everyone',
        'view.settings.social.interaction.auto_decline_group_invites_everyone'
    ]
] as const;

export const overlayToastOptions = [
    ['Never', 'view.settings.notifications.notifications.conditions.never'],
    [
        'Game Running',
        'view.settings.notifications.notifications.conditions.inside_vrchat'
    ],
    [
        'Game Closed',
        'view.settings.notifications.notifications.conditions.outside_vrchat'
    ],
    ['Always', 'view.settings.notifications.notifications.conditions.always']
] as const;

export const notificationTtsOptions = [
    ['Never', 'view.settings.notifications.notifications.conditions.never'],
    [
        'Inside VR',
        'view.settings.notifications.notifications.conditions.inside_vr'
    ],
    [
        'Game Running',
        'view.settings.notifications.notifications.conditions.inside_vrchat'
    ],
    [
        'Game Closed',
        'view.settings.notifications.notifications.conditions.outside_vrchat'
    ],
    ['Always', 'view.settings.notifications.notifications.conditions.always']
] as const;

export const notificationTtsNameModeOptions = [
    [
        'username',
        'view.settings.notifications.notifications.text_to_speech.name_mode_username'
    ],
    [
        'note',
        'view.settings.notifications.notifications.text_to_speech.name_mode_note'
    ],
    [
        'usernameAndNote',
        'view.settings.notifications.notifications.text_to_speech.name_mode_username_and_note'
    ]
] as const;

export const avatarAutoCleanupOptions = AVATAR_AUTO_CLEANUP_OPTIONS;

export const sqliteTableSizeRows = [
    ['gps', 'view.settings.advanced.advanced.sqlite_table_size.gps'],
    ['status', 'view.settings.advanced.advanced.sqlite_table_size.status'],
    ['bio', 'view.settings.advanced.advanced.sqlite_table_size.bio'],
    ['avatar', 'view.settings.advanced.advanced.sqlite_table_size.avatar'],
    [
        'onlineOffline',
        'view.settings.advanced.advanced.sqlite_table_size.online_offline'
    ],
    [
        'friendLogHistory',
        'view.settings.advanced.advanced.sqlite_table_size.friend_log_history'
    ],
    [
        'notification',
        'view.settings.advanced.advanced.sqlite_table_size.notification'
    ],
    ['location', 'view.settings.advanced.advanced.sqlite_table_size.location'],
    [
        'joinLeave',
        'view.settings.advanced.advanced.sqlite_table_size.join_leave'
    ],
    [
        'portalSpawn',
        'view.settings.advanced.advanced.sqlite_table_size.portal_spawn'
    ],
    [
        'videoPlay',
        'view.settings.advanced.advanced.sqlite_table_size.video_play'
    ],
    ['event', 'view.settings.advanced.advanced.sqlite_table_size.event']
] as const;

export const translationProviderOptions = [
    {
        value: 'google',
        labelKey: 'dialog.translation_api.mode_google'
    },
    {
        value: 'openai',
        labelKey: 'dialog.translation_api.mode_llm'
    },
    {
        value: 'deepl',
        labelKey: 'dialog.translation_api.mode_deepl'
    }
] satisfies ReadonlyArray<{
    value: TranslationProvider;
    label?: string;
    labelKey?: string;
}>;

export const settingsTabs = SETTINGS_TABS;

export function resolveActiveSettingsTab(
    requestedTab: string,
    lastSettingsTab: string
): string {
    if (settingsTabs.some(([value]) => value === requestedTab)) {
        return requestedTab;
    }
    if (settingsTabs.some(([value]) => value === lastSettingsTab)) {
        return lastSettingsTab;
    }
    return 'system';
}
