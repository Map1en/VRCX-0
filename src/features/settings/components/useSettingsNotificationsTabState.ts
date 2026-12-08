import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';

import { commands } from '@/platform/tauri/bindings';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import { useSettingsPageSection } from '../SettingsPageStateContext';

export function useSettingsNotificationsTabState() {
    const { t } = useTranslation();
    const notifications = useSettingsPageSection('notifications');
    const prefs = usePreferencesStore(
        useShallow((state) => ({
            notificationLayout: state.notificationLayout,
            notificationIconDot: state.notificationIconDot,
            taskbarIconDot: state.taskbarIconDot,
            friendLogNotificationDot: state.friendLogNotificationDot,
            desktopToast: state.desktopToast,
            afkDesktopToast: state.afkDesktopToast,
            desktopNotificationSound: state.desktopNotificationSound,
            queueReadySoundFollowsNotificationSound:
                state.queueReadySoundFollowsNotificationSound,
            desktopNotificationAvatars: state.desktopNotificationAvatars,
            notificationDoNotDisturbEndOnGameStart:
                state.notificationDoNotDisturbEndOnGameStart,
            busyStatusDoNotDisturb: state.busyStatusDoNotDisturb,
            hideVideoErrorNotifications: state.hideVideoErrorNotifications,
            notificationTTS: state.notificationTTS,
            notificationTTSVoiceNative: state.notificationTTSVoiceNative,
            notificationTTSVolume: state.notificationTTSVolume,
            notificationTTSNameMode: state.notificationTTSNameMode,
            notificationTTSNickName: state.notificationTTSNickName,
            desktopWidgetOpacity: state.desktopWidgetOpacity,
            desktopWidgetNewestOnTop: state.desktopWidgetNewestOnTop
        }))
    );
    const showTaskbarIconDot = useRuntimeStore(
        (state) => state.hostCapabilities.platform === 'windows'
    );
    const showDesktopWidget = useRuntimeStore(
        (state) => state.desktopWidget.supported
    );
    const {
        notificationLayoutOptions,
        onNotificationLayoutChange,
        onNotificationIconDotChange,
        onTaskbarIconDotChange,
        onFriendLogNotificationDotChange,
        desktopToastOptions,
        notificationTtsOptions,
        notificationTtsNameModeOptions,
        ttsVoices,
        notificationTtsTestVisible,
        notificationTtsTest,
        setDesktopNotificationsDialogOpen,
        setDesktopWidgetDialogOpen,
        setTtsNotificationsDialogOpen,
        saveStringPreference,
        saveBoolPreference,
        savePreferenceValue,
        setIntConfigPreference,
        saveNotificationTtsMode,
        saveNotificationTtsVoice,
        setNotificationTtsTestVisible,
        setNotificationTtsTest,
        speakNotificationTts
    } = notifications;

    return {
        prefs,
        notificationLayoutOptions,
        showTaskbarIconDot,
        showDesktopWidget,
        onNotificationLayoutChange,
        onNotificationIconDotChange,
        onTaskbarIconDotChange,
        onFriendLogNotificationDotChange,
        desktopToastOptions,
        notificationTtsOptions,
        notificationTtsNameModeOptions,
        ttsVoices,
        notificationTtsTestVisible,
        notificationTtsTest,
        onOpenDesktopNotificationFiltersDialog: () =>
            setDesktopNotificationsDialogOpen(true),
        onOpenDesktopWidgetFiltersDialog: () =>
            setDesktopWidgetDialogOpen(true),
        onOpenTtsNotificationFiltersDialog: () =>
            setTtsNotificationsDialogOpen(true),
        onDesktopWidgetOpacityChange: (value: number) => {
            const opacity = Math.min(100, Math.max(0, Math.round(value)));
            savePreferenceValue('desktopWidgetOpacity', opacity, () =>
                setIntConfigPreference('desktopWidgetOpacity', opacity, {
                    min: 0,
                    max: 100,
                    fallback: 55
                })
            );
        },
        onDesktopWidgetOrderChange: (value: string) => {
            saveBoolPreference(
                'desktopWidgetNewestOnTop',
                'desktopWidgetNewestOnTop',
                value !== 'bottom'
            );
        },
        onDesktopToastChange: (value: string) => {
            saveStringPreference('desktopToast', 'desktopToast', value);
        },
        onAfkDesktopToastChange: (enabled: boolean) => {
            saveBoolPreference('afkDesktopToast', 'afkDesktopToast', enabled);
        },
        onDesktopNotificationSoundChange: (enabled: boolean) => {
            saveBoolPreference(
                'desktopNotificationSound',
                'desktopNotificationSound',
                enabled
            );
        },
        onQueueReadySoundFollowsNotificationSoundChange: (enabled: boolean) => {
            saveBoolPreference(
                'queueReadySoundFollowsNotificationSound',
                'queueReadySoundFollowsNotificationSound',
                enabled
            );
        },
        onDesktopNotificationAvatarsChange: (enabled: boolean) => {
            saveBoolPreference(
                'desktopNotificationAvatars',
                'desktopNotificationAvatars',
                enabled
            );
        },
        onNotificationDoNotDisturbEndOnGameStartChange: (enabled: boolean) => {
            saveBoolPreference(
                'notificationDoNotDisturbEndOnGameStart',
                'notificationDoNotDisturbEndOnGameStart',
                enabled
            );
        },
        onBusyStatusDoNotDisturbChange: (enabled: boolean) => {
            saveBoolPreference(
                'busyStatusDoNotDisturb',
                'busyStatusDoNotDisturb',
                enabled
            );
        },
        onHideVideoErrorNotificationsChange: (enabled: boolean) => {
            saveBoolPreference(
                'hideVideoErrorNotifications',
                'hideVideoErrorNotifications',
                enabled
            );
        },
        onNotificationTtsModeChange: (value: string) => {
            saveNotificationTtsMode(value);
        },
        onNotificationTtsVoiceChange: (value: string) => {
            saveNotificationTtsVoice(value);
        },
        onNotificationTtsVolumeChange: (value: number) => {
            const volume = Math.min(100, Math.max(0, Math.round(value)));
            savePreferenceValue('notificationTTSVolume', volume, () =>
                setIntConfigPreference('notificationTTSVolume', volume, {
                    min: 0,
                    max: 100,
                    fallback: 100
                })
            );
        },
        onNotificationTtsNameModeChange: (value: string) => {
            saveStringPreference(
                'notificationTTSNameMode',
                'notificationTTSNameMode',
                value
            );
        },
        onSendTestNotification: () => {
            commands
                .appNotificationTestSend(
                    t(
                        'view.settings.notifications.notifications.test_notification.message'
                    )
                )
                .catch((error) => {
                    console.warn('Failed to send test notification', error);
                });
        },
        onNotificationTtsTestVisibleChange: setNotificationTtsTestVisible,
        onNotificationTtsTestChange: setNotificationTtsTest,
        onSpeakNotificationTts: (message: string) =>
            speakNotificationTts(
                message ||
                    t(
                        'view.settings.notifications.notifications.text_to_speech.tts_test_placeholder'
                    )
            )
    };
}
