import { ClockIcon } from 'lucide-react';
import {
    memo,
    useCallback,
    useEffect,
    useEffectEvent,
    useMemo,
    useState,
    type ComponentType
} from 'react';
import { useTranslation } from 'react-i18next';
import { useShallow } from 'zustand/react/shallow';
import { shallow } from 'zustand/shallow';

import { resolveSidebarStatusDotClassName } from '@/components/friends/friendStatusModel';
import type { FriendRosterById } from '@/domain/friends/types';
import type { InstanceRosterRow } from '@/domain/instances/instanceRoster';
import { useStableCommands } from '@/lib/useStableCommands';
import { openAvatarDialog, openGroupDialog } from '@/services/dialogService';
import {
    convertFileUrlToImageUrl,
    openExternalLink
} from '@/services/entityMediaService';
import { isActionRecent } from '@/services/recentActionService';
import { MINUTE_MS } from '@/shared/constants/time';
import { vrchatUserUrl } from '@/shared/constants/vrchatWebUrls';
import { parseLocation } from '@/shared/utils/location';
import { replaceBioSymbols } from '@/shared/utils/string';
import { usePreferencesStore } from '@/state/preferencesStore';

import {
    EntityDialogScaffold,
    EntityDialogTwoColumnLayout
} from './EntityDialogScaffold';
import { UserDialogHeaderSection } from './user-dialog/components/UserDialogHeaderSection';
import { UserDialogProfileEditPanel } from './user-dialog/components/UserDialogProfileEditPanel';
import { UserDialogTabsSection } from './user-dialog/components/UserDialogTabsSection';
import type {
    resolveFriendRequestState,
    resolvePlatformMeta
} from './user-dialog/userDialogContentHelpers';
import { buildUserDialogLocationUsers } from './user-dialog/userDialogLocationUsers';
import {
    applyUserDialogProfileAppearanceOverrides,
    resolveUserDialogBannerColor,
    resolveUserDialogBannerUrl
} from './user-dialog/userDialogProfileAppearance';
import {
    isOfflineLikeValue,
    normalizedText
} from './user-dialog/userDialogRows';
import type { UserDialogLoadStatus } from './user-dialog/userDialogTabService';
import {
    buildUserDialogGroupSummary,
    buildUserDialogProfileSummary
} from './user-dialog/userDialogViewData';
import { useUserDialogAvatarAuthorAction } from './user-dialog/useUserDialogAvatarAuthorAction';
import { useUserDialogClipboardActions } from './user-dialog/useUserDialogClipboardActions';
import type { useUserDialogLocationPanel } from './user-dialog/useUserDialogLocationPanel';
import type {
    AvatarOverrideState,
    ExtendedModerationState,
    ModerationState
} from './user-dialog/useUserDialogModerationState';
import { useUserDialogProfileAppearance } from './user-dialog/useUserDialogProfileAppearance';
import { useUserDialogProfileDecorations } from './user-dialog/useUserDialogProfileDecorations';
import type { UserDialogProfileRecord } from './user-dialog/useUserDialogProfileResource';
import { useUserDialogTabbedRuntimeState } from './user-dialog/useUserDialogRuntimeState';
import type { useUserDialogSelfActions } from './user-dialog/useUserDialogSelfActions';
import type { useUserDialogSupplementalData } from './user-dialog/useUserDialogSupplementalData';
import { useUserDialogTabData } from './user-dialog/useUserDialogTabData';
import type {
    AvatarOverrideType,
    ExtendedModerationType,
    ModerationType
} from './user-dialog/useUserModerationActions';

type SupplementalData = ReturnType<typeof useUserDialogSupplementalData>;
type SelfControls = ReturnType<typeof useUserDialogSelfActions>['actions'];
type SelfProfileDetails = ReturnType<
    typeof useUserDialogSelfActions
>['profileDetails'];
type LocationPanelController = ReturnType<typeof useUserDialogLocationPanel>;

interface UserDialogTabbedViewProps {
    profile: UserDialogProfileRecord;
    resource: {
        memo: string;
        detail: string;
        imageUrl: string;
        loadStatus: string;
        actionStatus: string;
        recentActionVersion?: number;
        reloadToken?: number;
        initialAction?: string;
    };
    relationship: {
        moderationState: ModerationState;
        extendedModerationState?: ExtendedModerationState;
        avatarOverrideState?: AvatarOverrideState;
        isCurrentUser: boolean;
        isFriend: boolean;
        isFavorite: boolean;
        friendRequestState: ReturnType<typeof resolveFriendRequestState>;
        friendsById: FriendRosterById;
    };
    platformInfo: {
        platform: ReturnType<typeof resolvePlatformMeta>;
        platformIcon: ComponentType | null;
    };
    presence: {
        presenceLocation: string;
        currentAvatarTarget: string;
        homeLocationTarget: string;
        canInviteFromCurrentLocation: boolean;
        currentUserHasSharedConnectionsOptOut: boolean;
        currentUserBoopingEnabled: boolean;
        currentUserAccountStanding: string;
        userStats?: SupplementalData['userStats'];
        loadPreviousInstances?: SupplementalData['loadPreviousInstances'];
        previousInstances?: SupplementalData['previousInstances'];
        previousInstancesError?: SupplementalData['previousInstancesError'];
        previousInstancesStatus?: SupplementalData['previousInstancesStatus'];
        representedGroup?: SupplementalData['representedGroup'];
        representedGroupStatus?: string;
        hideUserNotes?: boolean;
        hideUserMemos?: boolean;
    };
    locationPanel: {
        sameInstanceUsers?: InstanceRosterRow[];
        locationOwnerUser?: Record<string, unknown> | null;
        locationOwnerGroup?: Record<string, unknown> | null;
        locationInstance?: Record<string, unknown> | null;
        locationFriendCount?: number;
        locationPlayerCount?: number;
        onRefreshLocation?: LocationPanelController['refreshLocationPanel'];
        onPreviousInstancesChange: SupplementalData['setPreviousInstances'];
    };
    profileControls: {
        onRefresh: () => void;
        onEditMemo: () => void | Promise<void>;
        onShowVrchatAccount: () => void;
    };
    friendControls: {
        onFriendRequest: (action: string) => void;
        onInvite: () => void;
        onInviteMessage: () => void;
        onInviteRequest: () => void;
        onInviteRequestMessage: () => void;
        onBoop: () => void;
        onUnfriend: () => void;
        onModeration: (type: ModerationType, enabled: boolean) => void;
        onExtendedModeration: (
            type: ExtendedModerationType,
            enabled: boolean
        ) => void;
        onAvatarOverride: (type: AvatarOverrideType) => void;
        onReportUser: () => void;
        onInviteToGroup: () => void;
        onGroupModeration: () => void;
    };
    selfControls: SelfControls;
    selfProfileDetails: SelfProfileDetails;
}

function record(value: unknown): Record<string, unknown> {
    return value && typeof value === 'object'
        ? Object.fromEntries(Object.entries(value))
        : {};
}

const SELF_PANELS = ['profile-edit'] as const;
type SelfPanel = '' | (typeof SELF_PANELS)[number];

function isSelfPanel(value: string): value is Exclude<SelfPanel, ''> {
    return SELF_PANELS.some((panel) => panel === value);
}

const VRC_PLUS_SUMMARY_SNAPSHOT = Object.freeze({ $isVRCPlus: true });
const DEFAULT_EXTENDED_MODERATION_STATE = {
    interactOff: false,
    muteChat: false
};
const DEFAULT_AVATAR_OVERRIDE_STATE = { hideAvatar: false, showAvatar: false };
const EMPTY_USER_STATS = {};
const EMPTY_PREVIOUS_INSTANCES: NonNullable<
    SupplementalData['previousInstances']
> = [];
const EMPTY_INSTANCE_USERS: InstanceRosterRow[] = [];

const MemoUserDialogHeaderSection = memo(
    UserDialogHeaderSection,
    (prev, next) =>
        prev.headerCommands === next.headerCommands &&
        shallow(prev.headerModel, next.headerModel)
);

const MemoUserDialogTabsSection = memo(
    UserDialogTabsSection,
    (prev, next) =>
        prev.tabsCommands === next.tabsCommands &&
        Object.entries(next.tabsModel).every(([key, model]) =>
            shallow(prev.tabsModel[key as keyof typeof prev.tabsModel], model)
        )
);

function finiteTabCount(value: number | undefined) {
    return value !== undefined && Number.isFinite(value) && value >= 0
        ? value
        : undefined;
}

function loadedTabCount(
    status: UserDialogLoadStatus | undefined,
    rows: readonly unknown[]
) {
    return status === 'ready' ? rows.length : undefined;
}

function resolveTabCount(
    primary: number | undefined,
    fallback: number | undefined
) {
    return finiteTabCount(primary) ?? finiteTabCount(fallback);
}

export function UserDialogTabbedView({
    profile,
    friendControls,
    locationPanel,
    platformInfo,
    presence,
    profileControls,
    relationship,
    resource,
    selfControls,
    selfProfileDetails
}: UserDialogTabbedViewProps) {
    const {
        memo,
        detail,
        imageUrl,
        loadStatus,
        actionStatus,
        recentActionVersion = 0,
        reloadToken = 0,
        initialAction = ''
    } = resource;
    const appearanceVisibility = usePreferencesStore(
        useShallow((state) => ({
            profileBackground: state.showUserDialogProfileBackground,
            avatarFrame: state.showUserDialogAvatarFrame,
            profileEffect: state.showUserDialogProfileEffect,
            nameplateEffect: state.showUserDialogNameplateEffect
        }))
    );
    const [selfPanel, setSelfPanel] = useState<SelfPanel>('');
    const activeSelfPanel: SelfPanel = relationship.isCurrentUser
        ? selfPanel
        : '';
    const canonicalProfileAppearance = useUserDialogProfileAppearance({
        profile,
        visibility: appearanceVisibility
    });
    const profileDecorations = useUserDialogProfileDecorations({
        enabled: activeSelfPanel === 'profile-edit',
        onProfileUpdated: profileControls.onRefresh
    });
    const profileAppearance = relationship.isCurrentUser
        ? applyUserDialogProfileAppearanceOverrides(
              canonicalProfileAppearance,
              profileDecorations.appearanceOverrides
          )
        : canonicalProfileAppearance;
    const {
        moderationState,
        extendedModerationState = DEFAULT_EXTENDED_MODERATION_STATE,
        avatarOverrideState = DEFAULT_AVATAR_OVERRIDE_STATE,
        isCurrentUser,
        isFriend,
        friendRequestState,
        friendsById
    } = relationship;
    const { platform, platformIcon: PlatformIcon } = platformInfo;
    const {
        presenceLocation,
        currentAvatarTarget,
        homeLocationTarget,
        canInviteFromCurrentLocation,
        currentUserHasSharedConnectionsOptOut,
        currentUserBoopingEnabled,
        currentUserAccountStanding,
        userStats = EMPTY_USER_STATS,
        loadPreviousInstances,
        previousInstances = EMPTY_PREVIOUS_INSTANCES,
        previousInstancesError = '',
        previousInstancesStatus = 'idle',
        representedGroup = null,
        representedGroupStatus = 'idle',
        hideUserNotes = false,
        hideUserMemos = false
    } = presence;
    const {
        sameInstanceUsers = EMPTY_INSTANCE_USERS,
        locationOwnerUser = null,
        locationOwnerGroup = null,
        locationInstance = null,
        locationFriendCount = 0,
        locationPlayerCount = 0,
        onRefreshLocation,
        onPreviousInstancesChange
    } = locationPanel;
    const { onRefresh, onEditMemo, onShowVrchatAccount } = profileControls;
    const {
        onFriendRequest,
        onInvite,
        onInviteMessage,
        onInviteRequest,
        onInviteRequestMessage,
        onBoop,
        onUnfriend,
        onModeration,
        onExtendedModeration,
        onAvatarOverride,
        onReportUser,
        onInviteToGroup,
        onGroupModeration
    } = friendControls;
    const {
        editSelfStatus: onEditSelfStatus,
        resetSelfProfileDetailsDraft,
        setSelfProfileMediaField: onSetSelfProfileMediaField,
        setSelfBannerColor: onSetSelfBannerColor,
        toggleSelfAvatarCopying: onToggleSelfAvatarCopying,
        toggleSelfBooping: onToggleSelfBooping,
        toggleSelfSharedConnections: onToggleSelfSharedConnections,
        toggleSelfAgeVerification: onToggleSelfAgeVerification,
        toggleSelfDiscordConnections: onToggleSelfDiscordConnections,
        toggleBadgeVisibility: onToggleBadgeVisibility,
        toggleBadgeShowcased: onToggleBadgeShowcased
    } = selfControls;
    const { t } = useTranslation();
    const [nowMs, setNowMs] = useState(() => Date.now());
    const {
        currentAvatarId,
        currentEndpoint,
        currentUserId,
        inGameGroupOrder,
        isLocalUserVrcPlusSupporter,
        openImagePreview,
        previousAvatarSwapTime
    } = useUserDialogTabbedRuntimeState();
    const { copyUserText, openDiscordProfile } =
        useUserDialogClipboardActions();

    useEffect(() => {
        const intervalId = window.setInterval(() => {
            setNowMs(Date.now());
        }, MINUTE_MS);
        return () => {
            window.clearInterval(intervalId);
        };
    }, []);

    const tabData = useUserDialogTabData({
        profile,
        reloadToken,
        isCurrentUser,
        currentEndpoint,
        currentUserId,
        currentAvatarId,
        previousAvatarSwapTime,
        currentUserHasSharedConnectionsOptOut,
        friendsById,
        inGameGroupOrder
    });

    const openInitialSelfPanel = useEffectEvent((panel: string) => {
        if (isCurrentUser && isSelfPanel(panel)) {
            resetSelfProfileDetailsDraft();
            setSelfPanel(panel);
        }
    });

    useEffect(() => {
        openInitialSelfPanel(initialAction);
    }, [initialAction, isCurrentUser]);

    const {
        activeTab,
        avatarReleaseStatus,
        avatarSort,
        bioLinks,
        changeAvatarReleaseStatus,
        changeAvatarSort,
        changeTab,
        changeWorldOrder,
        changeWorldSort,
        effectiveGroupSort,
        favoriteWorlds,
        filteredFavoriteWorlds,
        filteredMutualFriends,
        filteredProfileGroups,
        filteredProfileWorlds,
        groupSearchActive,
        loadTab,
        mutualFriends,
        mutualSort,
        profileAvatars,
        profileGroups,
        profileWorlds,
        remoteData,
        remoteErrors,
        remoteStatus,
        remoteTabCounts,
        search,
        setGroupSort,
        setMutualSort,
        setSearch,
        sortedProfileGroups,
        tabs,
        visibleMutualFriends,
        visibleProfileAvatars,
        vrchatConfigConstants,
        worldOrder,
        worldSort
    } = tabData;

    useEffect(() => {
        if (
            activeTab === 'instance-history' &&
            previousInstancesStatus === 'idle'
        ) {
            void loadPreviousInstances?.();
        }
    }, [activeTab, loadPreviousInstances, previousInstancesStatus]);

    const userUrl = profile.id ? vrchatUserUrl(profile.id) : '';
    const username =
        profile.username && profile.username !== profile.id
            ? profile.username
            : '';
    const profileTitle = profile.displayName || profile.username || 'User';
    const pronounsText = replaceBioSymbols(
        Array.isArray(profile.pronouns)
            ? profile.pronouns.join(', ')
            : normalizedText(profile.pronouns)
    );
    const summaryCurrentUserSnapshot = isLocalUserVrcPlusSupporter
        ? VRC_PLUS_SUMMARY_SNAPSHOT
        : null;
    const { userGroupSections, ownGroupCountText, remainingGroupCountText } =
        useMemo(
            () =>
                buildUserDialogGroupSummary({
                    profile,
                    sortedProfileGroups,
                    isCurrentUser,
                    vrchatConfigConstants,
                    currentUserSnapshot: summaryCurrentUserSnapshot
                }),
            [
                isCurrentUser,
                profile,
                sortedProfileGroups,
                summaryCurrentUserSnapshot,
                vrchatConfigConstants
            ]
        );
    const {
        previousDisplayNames,
        statusStateText,
        userTimeSpent,
        userJoinCount,
        lastSeen,
        profileLanguages,
        mutualFriendCount,
        friendNumber,
        estimatedOnlineDurationMs,
        presenceActivityAt,
        friendedAt,
        relationshipHistory
    } = useMemo(
        () =>
            buildUserDialogProfileSummary({
                profile,
                userStats: record(userStats),
                isCurrentUser,
                vrchatConfigConstants,
                currentUserSnapshot: summaryCurrentUserSnapshot,
                nowMs
            }),
        [
            isCurrentUser,
            nowMs,
            profile,
            summaryCurrentUserSnapshot,
            userStats,
            vrchatConfigConstants
        ]
    );
    const statusDotClassName = resolveSidebarStatusDotClassName(profile, {
        hideNonFriend: false
    });
    const currentAvatarDisplayName = String(
        profile.currentAvatarName || profile.avatarName || ''
    ).trim();
    const fallbackAvatarTarget =
        typeof profile.fallbackAvatar === 'string'
            ? profile.fallbackAvatar.trim()
            : '';
    const fallbackAvatarDialogArgs = {
        avatarId: fallbackAvatarTarget,
        title: 'Fallback Avatar'
    };
    const visibleHomeLocationTarget = isOfflineLikeValue(homeLocationTarget)
        ? ''
        : homeLocationTarget;
    const visiblePresenceLocation = isOfflineLikeValue(presenceLocation)
        ? ''
        : presenceLocation;
    const visiblePresenceParsedLocation = useMemo(
        () =>
            visiblePresenceLocation
                ? parseLocation(visiblePresenceLocation)
                : null,
        [visiblePresenceLocation]
    );
    const locationWorldTitle = normalizedText(
        profile.worldName || profile.$worldName
    );
    const { locationInstanceUsers, locationOwnerId } = useMemo(
        () =>
            buildUserDialogLocationUsers({
                currentUserId,
                friendsById,
                locationInstance,
                locationOwnerGroup,
                locationOwnerUser,
                profile,
                sameInstanceUsers,
                t,
                visiblePresenceParsedLocation
            }),
        [
            currentUserId,
            friendsById,
            locationInstance,
            locationOwnerGroup,
            locationOwnerUser,
            profile,
            sameInstanceUsers,
            t,
            visiblePresenceParsedLocation
        ]
    );
    const tabCounts = useMemo(
        () => ({
            'instance-history': isCurrentUser
                ? undefined
                : previousInstances.length,
            mutual: resolveTabCount(
                loadedTabCount(remoteStatus.mutual, mutualFriends),
                remoteTabCounts.mutual ?? mutualFriendCount
            ),
            groups: resolveTabCount(
                loadedTabCount(remoteStatus.groups, profileGroups),
                remoteTabCounts.groups
            ),
            worlds: resolveTabCount(
                loadedTabCount(remoteStatus.worlds, profileWorlds),
                remoteTabCounts.worlds
            ),
            'favorite-worlds': resolveTabCount(
                loadedTabCount(remoteStatus['favorite-worlds'], favoriteWorlds),
                remoteTabCounts['favorite-worlds']
            ),
            avatars: resolveTabCount(
                loadedTabCount(remoteStatus.avatars, profileAvatars),
                remoteTabCounts.avatars
            )
        }),
        [
            favoriteWorlds,
            isCurrentUser,
            mutualFriendCount,
            mutualFriends,
            previousInstances.length,
            profileAvatars,
            profileGroups,
            profileWorlds,
            remoteStatus,
            remoteTabCounts
        ]
    );
    const profileId = profile.id;
    const recentDialogShortcut = useCallback(
        (actionType: Parameters<typeof isActionRecent>[1]) =>
            recentActionVersion >= 0 &&
            nowMs > 0 &&
            isActionRecent(profileId, actionType) ? (
                <ClockIcon className="text-muted-foreground size-3.5" />
            ) : null,
        [nowMs, profileId, recentActionVersion]
    );

    const showAvatarAuthor = useUserDialogAvatarAuthorAction({
        currentAvatarTarget
    });
    const bannerUrl = convertFileUrlToImageUrl(
        resolveUserDialogBannerUrl(profile),
        1024
    );
    const bannerFallbackUrl = convertFileUrlToImageUrl(imageUrl, 1024);
    const displayedBannerUrl = bannerUrl || bannerFallbackUrl;

    function openSelfProfileEditor() {
        resetSelfProfileDetailsDraft();
        setSelfPanel('profile-edit');
    }

    function openInstanceHistory() {
        changeTab('instance-history', { allowHidden: true });
    }

    function openFeed() {
        changeTab('feed', { allowHidden: true });
    }

    function backToInfo() {
        changeTab('info');
    }

    const headerModel = {
        actionStatus,
        appearanceVisibility,
        avatarOverrideState,
        bioLinks,
        canInviteFromCurrentLocation,
        currentAvatarTarget,
        currentUserAccountStanding,
        currentUserBoopingEnabled,
        detail,
        extendedModerationState,
        fallbackAvatarTarget,
        friendNumber,
        friendRequestState,
        bannerColor: resolveUserDialogBannerColor(profile),
        bannerFallbackUrl,
        imageUrl: bannerUrl,
        isCurrentUser,
        isFriend,
        loadStatus,
        moderationState,
        platform,
        PlatformIcon,
        previousDisplayNames,
        profile,
        profileAppearance,
        profileIconUrl: imageUrl,
        profileLanguages,
        profileTitle,
        pronounsText,
        recentDialogShortcut,
        statusDotClassName,
        statusStateText,
        username,
        userUrl,
        estimatedOnlineDurationMs
    };
    const headerCommands = useStableCommands({
        onAvatarOverride,
        onBoop,
        onCopyDisplayName: (displayName: string) => {
            copyUserText(
                normalizedText(displayName),
                t('dialog.user.info.display_name')
            );
        },
        onCopyUserId: () => {
            copyUserText(normalizedText(profile.id), t('dialog.user.info.id'));
        },
        onOpenLink: openExternalLink,
        onCopyLink: (url: string) => {
            copyUserText(url, t('dialog.group.info.links'));
        },
        onCopyUserUrl: () => {
            copyUserText(userUrl, t('dialog.user.info.url'));
        },
        onCopyUsername: username
            ? () => {
                  copyUserText(username, t('dialog.user.info.username'));
              }
            : undefined,
        onEditMemo,
        onEditSelfProfile: openSelfProfileEditor,
        onEditSelfStatus,
        onExtendedModeration,
        onFriendRequest,
        onGroupModeration,
        onImageClick: () =>
            openImagePreview({
                url: displayedBannerUrl,
                title: profileTitle
            }),
        onInvite,
        onInviteMessage,
        onInviteRequest,
        onInviteRequestMessage,
        onInviteToGroup,
        onModeration,
        onOpenDiscordProfile: openDiscordProfile,
        onOpenFallbackAvatar: () => openAvatarDialog(fallbackAvatarDialogArgs),
        onOpenImagePreview: openImagePreview,
        onOpenUserIcon: () =>
            openImagePreview({
                url: imageUrl,
                title: profileTitle
            }),
        onOpenUserUrl: () => openExternalLink(userUrl),
        onRefresh,
        onReportUser,
        onShowVrchatAccount,
        onShowAvatarAuthor: showAvatarAuthor,
        onShowInstanceHistory: openInstanceHistory,
        onToggleBadgeShowcased,
        onToggleBadgeVisibility,
        onToggleSelfAgeVerification,
        onToggleSelfAvatarCopying,
        onToggleSelfBooping,
        onToggleSelfDiscordConnections,
        onToggleSelfSharedConnections,
        onUnfriend
    });
    const tabsCommands = useStableCommands({
        changeAvatarReleaseStatus,
        changeAvatarSort,
        changeTab,
        changeWorldOrder,
        changeWorldSort,
        loadTab,
        onEditMemo,
        onEditSelfProfileDetails: openSelfProfileEditor,
        onBackToInfo: backToInfo,
        onOpenFeed: openFeed,
        onOpenInstanceHistory: openInstanceHistory,
        onPreviousInstancesChange,
        onRefreshLocation,
        openGroupDialog,
        setGroupSort,
        setMutualSort,
        setSearch
    });
    const tabsModel = {
        root: {
            activeTab,
            tabCounts,
            tabs
        },
        info: {
            currentAvatarDisplayName,
            hideUserMemos,
            hideUserNotes,
            isCurrentUser,
            isFriend,
            lastSeen,
            memo,
            friendedAt,
            relationshipHistory,
            presenceActivityAt,
            profile,
            representedGroup,
            representedGroupStatus,
            userJoinCount,
            userTimeSpent,
            visibleHomeLocationTarget
        },
        presence: {
            visiblePresenceLocation,
            locationInstance,
            locationOwnerId,
            locationPlayerCount,
            currentUserId,
            currentEndpoint,
            locationWorldTitle,
            locationFriendCount,
            previousInstances,
            locationInstanceUsers
        },
        remote: {
            remoteData,
            remoteErrors,
            remoteStatus,
            search
        },
        mutual: {
            filteredMutualFriends,
            mutualFriends,
            mutualSort,
            visibleMutualFriends
        },
        groups: {
            effectiveGroupSort,
            filteredProfileGroups,
            groupSearchActive,
            ownGroupCountText,
            profileGroups,
            remainingGroupCountText,
            userGroupSections
        },
        worlds: {
            filteredProfileWorlds,
            profileWorlds,
            worldOrder,
            worldSort
        },
        favoriteWorlds: {
            favoriteWorlds,
            filteredFavoriteWorlds
        },
        avatars: {
            avatarReleaseStatus,
            avatarSort,
            currentUserId,
            profileAvatars,
            visibleProfileAvatars
        },
        history: {
            previousInstances,
            previousInstancesError,
            previousInstancesStatus
        }
    };

    return (
        <EntityDialogScaffold className="gap-3">
            <EntityDialogTwoColumnLayout
                rail={
                    <MemoUserDialogHeaderSection
                        headerModel={headerModel}
                        headerCommands={headerCommands}
                    />
                }
            >
                {activeSelfPanel === 'profile-edit' ? (
                    <UserDialogProfileEditPanel
                        profile={profile}
                        isVrcPlus={isLocalUserVrcPlusSupporter}
                        busy={actionStatus !== 'idle'}
                        details={selfProfileDetails}
                        decorations={profileDecorations}
                        statusDotClassName={statusDotClassName}
                        statusText={
                            normalizedText(profile.statusDescription) ||
                            statusStateText
                        }
                        onBack={() => setSelfPanel('')}
                        onEditStatus={onEditSelfStatus}
                        onSetMediaFile={onSetSelfProfileMediaField}
                        onSetBannerColor={onSetSelfBannerColor}
                    />
                ) : (
                    <MemoUserDialogTabsSection
                        tabsModel={tabsModel}
                        tabsCommands={tabsCommands}
                    />
                )}
            </EntityDialogTwoColumnLayout>
        </EntityDialogScaffold>
    );
}
