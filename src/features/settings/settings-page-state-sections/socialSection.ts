import { normalizeGroupInviteAutoDecline } from '@/state/preferencesStore';

import type { SettingsSectionInput } from '../settingsPageStateSectionTypes';

type SocialSectionInput = SettingsSectionInput<
    | 'prefs'
    | 'selectedFavoriteFriendGroupLabel'
    | 'favoriteFriendGroupOptions'
    | 'remoteFavoriteFriendGroupOptions'
    | 'localFavoriteFriendGroupOptions'
    | 'localFavoriteFriendsGroups'
    | 'commit'
    | 'addFeedHiddenUser'
    | 'removeFeedHiddenUser'
    | 'setRecentActionCooldownEnabledPreference'
    | 'setRecentActionCooldownMinutesPreference'
    | 'toggleLocalFavoriteFriendsGroup'
    | 'setPrefs'
    | 'saveBoolPreference'
    | 'saveStringPreference'
    | 'savePreferenceValue'
    | 'normalizeRecentActionCooldownMinutes'
>;

export function buildSocialSection({
    prefs,
    selectedFavoriteFriendGroupLabel,
    favoriteFriendGroupOptions,
    remoteFavoriteFriendGroupOptions,
    localFavoriteFriendGroupOptions,
    localFavoriteFriendsGroups,
    commit,
    addFeedHiddenUser,
    removeFeedHiddenUser,
    setRecentActionCooldownEnabledPreference,
    setRecentActionCooldownMinutesPreference,
    toggleLocalFavoriteFriendsGroup,
    setPrefs,
    saveBoolPreference,
    saveStringPreference,
    savePreferenceValue,
    normalizeRecentActionCooldownMinutes
}: SocialSectionInput) {
    return {
        selectedFavoriteFriendGroupLabel,
        favoriteFriendGroupOptions,
        remoteFavoriteFriendGroupOptions,
        localFavoriteFriendGroupOptions,
        localFavoriteFriendsGroups,
        feedHiddenUsers: prefs.feedHiddenUsers,
        commit,
        onAddFeedHiddenUser: addFeedHiddenUser,
        onRemoveFeedHiddenUser: removeFeedHiddenUser,
        onFeedHiddenUsersHideNotificationsChange: (checked: boolean) => {
            saveBoolPreference(
                'feedHiddenUsersHideNotifications',
                'feedHiddenUsersHideNotifications',
                checked
            );
        },
        onFeedHiddenUsersHideAllChange: (checked: boolean) => {
            saveBoolPreference(
                'feedHiddenUsersHideAll',
                'feedHiddenUsersHideAll',
                checked
            );
        },
        onAutoDeclineFriendRequestsChange: (checked: boolean) => {
            saveBoolPreference(
                'autoDeclineFriendRequests',
                'autoDeclineFriendRequests',
                checked
            );
        },
        onAutoDeclineGroupInvitesChange: (value: string) => {
            saveStringPreference(
                'autoDeclineGroupInvites',
                'autoDeclineGroupInvites',
                normalizeGroupInviteAutoDecline(value)
            );
        },
        onHidePrivateFromFeedChange: (checked: boolean) => {
            saveBoolPreference(
                'hidePrivateFromFeed',
                'hidePrivateFromFeed',
                checked
            );
        },
        setRecentActionCooldownEnabledPreference,
        setRecentActionCooldownMinutesPreference,
        toggleLocalFavoriteFriendsGroup,
        setPrefs,
        onHideUnfriendsChange: (checked: boolean) => {
            saveBoolPreference('hideUnfriends', 'hideUnfriends', checked);
        },
        onProfileBioScanEnabledChange: (checked: boolean) => {
            saveBoolPreference(
                'profileBioScanEnabled',
                'profileBioScanEnabled',
                checked
            );
        },
        onRecentActionCooldownEnabledChange: (checked: boolean) => {
            savePreferenceValue('recentActionCooldownEnabled', checked, () =>
                setRecentActionCooldownEnabledPreference(checked)
            );
        },
        onRecentActionCooldownMinutesChange: (value: string) => {
            setPrefs((current) => ({
                ...current,
                recentActionCooldownMinutes: value
            }));
        },
        onRecentActionCooldownMinutesBlur: (value: string) => {
            const nextValue = normalizeRecentActionCooldownMinutes(value);
            savePreferenceValue('recentActionCooldownMinutes', nextValue, () =>
                setRecentActionCooldownMinutesPreference(nextValue)
            );
        },
        onToggleLocalFavoriteFriendsGroup: (
            groupKey: string,
            checked: boolean
        ) => {
            toggleLocalFavoriteFriendsGroup(groupKey, checked);
        }
    };
}
