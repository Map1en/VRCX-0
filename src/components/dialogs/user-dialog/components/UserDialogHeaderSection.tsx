import type { TFunction } from 'i18next';
import {
    ClockIcon,
    CopyIcon,
    ExternalLinkIcon,
    GemIcon,
    GlobeIcon,
    PencilIcon,
    UserPlusIcon,
    UserRoundIcon
} from 'lucide-react';
import {
    isValidElement,
    type ComponentType,
    type CSSProperties,
    type ReactNode,
    useLayoutEffect,
    useRef
} from 'react';
import { useTranslation } from 'react-i18next';

import { useLanguageNames } from '@/components/language/useLanguageNames';
import { UserStatusDot } from '@/components/UserStatusDot';
import type { UserBadgeRecord } from '@/domain/entities/user';
import { formatDateTime } from '@/lib/dateTime';
import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { cn } from '@/lib/utils';
import type { RecentActionType } from '@/services/recentActionService';
import { useResolvedThemeMode } from '@/services/themeService';
import { OWNER_USER_ID } from '@/shared/constants/user';
import { Button } from '@/ui/shadcn/button';
import { CardTitle } from '@/ui/shadcn/card';
import { Separator } from '@/ui/shadcn/separator';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

import {
    EntityFactAction,
    EntityFactList,
    EntityFactRow,
    EntityFactValue,
    EntityLinkFactRow,
    EntityOverviewCard
} from '../../EntityDialogScaffold';
import { useProfileDecorationPlayback } from '../useProfileDecorationPlayback';
import type {
    resolveFriendRequestState,
    resolvePlatformMeta
} from '../userDialogContentHelpers';
import {
    normalizeProfileAppearanceColor,
    resolveProfileGradientScrimAlpha,
    resolveUserDialogBackgroundTextureUrl,
    resolveProfileDecorationAssetUrls,
    type UserDialogProfileAppearance,
    type UserDialogProfileAppearanceVisibility
} from '../userDialogProfileAppearance';
import {
    formatStatsDuration,
    normalizePreviousDisplayNames
} from '../userDialogRows';
import { PreviousDisplayNamesBadge } from '../UserDialogViewParts';
import { deriveUserRelationshipBadges } from '../userRelationshipBadges';
import type {
    AvatarOverrideState,
    ExtendedModerationState,
    ModerationState
} from '../useUserDialogModerationState';
import type { UserDialogProfileRecord } from '../useUserDialogProfileResource';
import type {
    AvatarOverrideType,
    ExtendedModerationType,
    ModerationType
} from '../useUserModerationActions';
import { UserDialogHeaderActions } from './UserDialogHeaderActions';
import {
    hasRenderableUserProfileBadges,
    UserDialogHeaderAttributes,
    UserDialogHeaderFlags,
    UserDialogHeaderMediaBadges
} from './UserDialogHeaderBadges';
import { UserDialogHeaderMedia } from './UserDialogHeaderMedia';
import { UserDialogProfileDecorationImage } from './UserDialogProfileDecorationImage';

const displayNameMaxFontSizePx = 18;
const displayNameMinFontSizePx = 12;

function AutoFitDisplayName({ text }: { text: string }) {
    const textRef = useRef<HTMLSpanElement>(null);

    useLayoutEffect(() => {
        const element = textRef.current;
        if (!element) {
            return undefined;
        }

        const updateFontSize = () => {
            element.style.fontSize = `${displayNameMaxFontSizePx}px`;
            const availableWidth = element.clientWidth;
            const requiredWidth = element.scrollWidth;
            if (
                !availableWidth ||
                !requiredWidth ||
                requiredWidth <= availableWidth
            ) {
                return;
            }

            const fontSize = Math.max(
                displayNameMinFontSizePx,
                Math.floor(
                    (displayNameMaxFontSizePx * availableWidth) / requiredWidth
                )
            );
            element.style.fontSize = `${fontSize}px`;
        };

        updateFontSize();
        if (typeof ResizeObserver === 'function') {
            const resizeObserver = new ResizeObserver(updateFontSize);
            resizeObserver.observe(element);
            return () => resizeObserver.disconnect();
        }

        window.addEventListener('resize', updateFontSize);
        return () => window.removeEventListener('resize', updateFontSize);
    }, [text]);

    return (
        <span ref={textRef} className="min-w-0 flex-1 truncate">
            {text}
        </span>
    );
}

function linearGradientStyle(
    angle: number,
    start: string,
    end: string
): CSSProperties | undefined {
    if (!start || !end) {
        return undefined;
    }
    return {
        backgroundImage: `linear-gradient(${angle}deg, ${start}, ${end})`
    };
}

function resolveProfileBackgroundStyle(
    profile: UserDialogProfileRecord,
    isDarkTheme: boolean
): CSSProperties | undefined {
    if (profile.backgroundType === 'gradient') {
        const start = normalizeProfileAppearanceColor(
            profile.backgroundGradientTop
        );
        const end = normalizeProfileAppearanceColor(
            profile.backgroundGradientBottom
        );
        if (!start || !end) {
            return undefined;
        }
        const gradient = `linear-gradient(180deg, ${start}, ${end})`;
        const scrimPercent = Math.round(
            resolveProfileGradientScrimAlpha(start, end, isDarkTheme) * 100
        );
        if (!scrimPercent) {
            return { backgroundImage: gradient };
        }
        const overlay = `color-mix(in oklch, var(--card) ${scrimPercent}%, transparent)`;
        return {
            backgroundImage: `linear-gradient(${overlay}, ${overlay}), ${gradient}`
        };
    }
    if (profile.backgroundType === 'texture') {
        const url = resolveUserDialogBackgroundTextureUrl(profile);
        if (url) {
            const overlay = 'color-mix(in oklch, var(--card) 55%, transparent)';
            const lowerOverlay =
                'color-mix(in oklch, var(--card) 82%, transparent)';
            return {
                backgroundImage: `linear-gradient(${overlay} 0, ${overlay} 20rem, ${lowerOverlay} 34rem), url("${url}")`,
                backgroundPosition: 'top center',
                backgroundRepeat: 'no-repeat',
                backgroundSize: 'cover'
            };
        }
    }
    return undefined;
}

export interface UserHeaderModel {
    actionStatus: string;
    appearanceVisibility: UserDialogProfileAppearanceVisibility;
    avatarOverrideState: AvatarOverrideState;
    bioLinks: string[];
    bannerColor: string;
    bannerFallbackUrl: string;
    canInviteFromCurrentLocation: boolean;
    currentAvatarTarget: string;
    currentUserAccountStanding: string;
    currentUserBoopingEnabled: boolean;
    detail: string;
    extendedModerationState: ExtendedModerationState;
    fallbackAvatarTarget: string;
    estimatedOnlineDurationMs?: number;
    friendNumber?: number | string;
    friendRequestState: ReturnType<typeof resolveFriendRequestState>;
    imageUrl: string;
    isCurrentUser: boolean;
    isFriend: boolean;
    loadStatus: string;
    moderationState: ModerationState;
    platform: ReturnType<typeof resolvePlatformMeta>;
    PlatformIcon: ComponentType | null;
    previousDisplayNames: ReturnType<typeof normalizePreviousDisplayNames>;
    profile: UserDialogProfileRecord;
    profileAppearance: UserDialogProfileAppearance;
    profileIconUrl: string;
    profileLanguages: { key: string; value: string }[];
    profileTitle: string;
    pronounsText?: string;
    recentDialogShortcut: (actionType: RecentActionType) => ReactNode;
    statusDotClassName: string;
    statusStateText: string;
    username: string;
    userUrl: string;
}

export interface UserHeaderCommands {
    onAvatarOverride: (type: AvatarOverrideType) => void;
    onBoop: () => void;
    onCopyDisplayName: (displayName: string) => void;
    onCopyUserId: () => void;
    onCopyUsername?: () => void;
    onCopyUserUrl: () => void;
    onCopyLink: (url: string) => void;
    onOpenLink: (url: string) => void;
    onEditMemo: () => void;
    onEditSelfProfile: () => void;
    onEditSelfStatus: () => void;
    onExtendedModeration: (
        type: ExtendedModerationType,
        enabled: boolean
    ) => void;
    onFriendRequest: (action: string) => void;
    onGroupModeration: () => void;
    onImageClick: () => void;
    onInvite: () => void;
    onInviteMessage: () => void;
    onInviteRequest: () => void;
    onInviteRequestMessage: () => void;
    onInviteToGroup: () => void;
    onModeration: (type: ModerationType, enabled: boolean) => void;
    onOpenDiscordProfile: (discordId: string) => void | Promise<void>;
    onOpenFallbackAvatar: () => void;
    onOpenImagePreview: (options?: Record<string, unknown>) => void;
    onOpenUserIcon: () => void;
    onOpenUserUrl: () => void;
    onRefresh: () => void;
    onReportUser: () => void;
    onShowVrchatAccount: () => void;
    onShowAvatarAuthor: () => void;
    onShowInstanceHistory: () => void;
    onToggleBadgeShowcased: (
        badge: UserBadgeRecord,
        showcased: boolean
    ) => void;
    onToggleBadgeVisibility: (badge: UserBadgeRecord, hidden: boolean) => void;
    onToggleSelfAgeVerification: () => void;
    onToggleSelfAvatarCopying: () => void;
    onToggleSelfBooping: () => void;
    onToggleSelfDiscordConnections: () => void;
    onToggleSelfSharedConnections: () => void;
    onUnfriend: () => void;
}

function preferenceLabel(value: boolean, t: TFunction) {
    return value
        ? t('dialog.user.info.avatar_cloning_allow')
        : t('dialog.user.info.avatar_cloning_deny');
}

function HeaderRowIcon({
    icon,
    className
}: {
    icon: ReactNode;
    className?: string;
}) {
    return (
        <span
            className={cn(
                'flex size-4 shrink-0 items-center justify-center opacity-70 [&_svg]:size-3.5',
                className
            )}
        >
            {icon}
        </span>
    );
}

function HeaderMetaRow({
    icon,
    children
}: {
    icon?: ReactNode;
    children: ReactNode;
}) {
    return (
        <div className="flex min-w-0 items-center gap-2">
            {icon ? <HeaderRowIcon icon={icon} /> : null}
            <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-1 gap-y-0.5">
                {children}
            </div>
        </div>
    );
}

function HeaderPreferenceRow({
    checked,
    disabled,
    label,
    onToggle
}: {
    checked: boolean;
    disabled: boolean;
    label: ReactNode;
    onToggle?: () => void;
}) {
    const { t } = useTranslation();
    const value = preferenceLabel(checked, t);

    if (!onToggle) {
        return <EntityFactRow label={label} value={value} />;
    }

    return (
        <EntityFactRow label={label}>
            <Button
                type="button"
                variant="ghost"
                size="sm"
                aria-pressed={checked}
                disabled={disabled}
                onClick={onToggle}
                className="text-muted-foreground hover:text-foreground h-auto min-w-0 px-1 py-0 text-xs"
            >
                <span className="min-w-0 truncate text-right">{value}</span>
            </Button>
        </EntityFactRow>
    );
}

function compactUserId(userId: string) {
    if (!userId || userId.length <= 18) {
        return userId || '';
    }
    return `${userId.slice(0, 12)}\u2026${userId.slice(-4)}`;
}

function compactUrl(url: string) {
    if (!url) {
        return '';
    }

    const displayUrl = url.replace(/^https?:\/\//, '');
    if (displayUrl.length <= 18) {
        return displayUrl;
    }

    return `${displayUrl.slice(0, 12)}\u2026${displayUrl.slice(-4)}`;
}

function UserDialogHeaderFacts({
    factsModel: model,
    factsCommands: commands
}: {
    factsModel: Pick<
        UserHeaderModel,
        | 'actionStatus'
        | 'bioLinks'
        | 'isCurrentUser'
        | 'profile'
        | 'username'
        | 'userUrl'
    >;
    factsCommands: Pick<
        UserHeaderCommands,
        | 'onCopyUserId'
        | 'onCopyUsername'
        | 'onCopyUserUrl'
        | 'onCopyLink'
        | 'onOpenLink'
        | 'onOpenDiscordProfile'
        | 'onOpenUserUrl'
        | 'onToggleSelfAgeVerification'
        | 'onToggleSelfAvatarCopying'
        | 'onToggleSelfBooping'
        | 'onToggleSelfDiscordConnections'
        | 'onToggleSelfSharedConnections'
    >;
}) {
    const { i18n, t } = useTranslation();
    const {
        actionStatus = 'idle',
        bioLinks,
        isCurrentUser,
        profile = {},
        username,
        userUrl
    } = model;
    const dateJoined = profile.date_joined
        ? formatDateTime(
              profile.date_joined,
              { dateStyle: 'medium' },
              {
                  appLocale: i18n.resolvedLanguage || i18n.language,
                  fallback: ''
              }
          )
        : '';
    const {
        onCopyUserId,
        onCopyUsername,
        onCopyUserUrl,
        onCopyLink,
        onOpenLink,
        onOpenDiscordProfile,
        onOpenUserUrl,
        onToggleSelfAgeVerification,
        onToggleSelfAvatarCopying,
        onToggleSelfBooping,
        onToggleSelfDiscordConnections,
        onToggleSelfSharedConnections
    } = commands;
    const actionsDisabled = actionStatus !== 'idle';
    const discordId =
        typeof profile.discordId === 'string' ? profile.discordId : '';

    return (
        <EntityFactList className="border-stroke-subtle border-t pt-3">
            {isCurrentUser ? (
                <>
                    <HeaderPreferenceRow
                        label={t('dialog.user.info.avatar_cloning')}
                        checked={Boolean(profile.allowAvatarCopying)}
                        disabled={actionsDisabled}
                        onToggle={onToggleSelfAvatarCopying}
                    />
                    <HeaderPreferenceRow
                        label={t('dialog.user.info.booping')}
                        checked={profile.isBoopingEnabled !== false}
                        disabled={actionsDisabled}
                        onToggle={onToggleSelfBooping}
                    />
                    <HeaderPreferenceRow
                        label={t('dialog.user.info.show_mutual_friends')}
                        checked={!profile.hasSharedConnectionsOptOut}
                        disabled={actionsDisabled}
                        onToggle={onToggleSelfSharedConnections}
                    />
                    {profile.ageVerified === true ? (
                        <HeaderPreferenceRow
                            label={t('dialog.user.info.show_age_verification')}
                            checked={profile.ageVerificationStatus === '18+'}
                            disabled={actionsDisabled}
                            onToggle={onToggleSelfAgeVerification}
                        />
                    ) : null}
                    <HeaderPreferenceRow
                        label={t('dialog.user.info.show_discord_connections')}
                        checked={!profile.hasDiscordFriendsOptOut}
                        disabled={actionsDisabled}
                        onToggle={onToggleSelfDiscordConnections}
                    />
                </>
            ) : null}
            {username ? (
                <EntityFactRow label={t('dialog.user.info.username')}>
                    <EntityFactValue display={username} title={username}>
                        {onCopyUsername ? (
                            <EntityFactAction
                                label={t('common.actions.copy')}
                                icon={CopyIcon}
                                onClick={onCopyUsername}
                            />
                        ) : null}
                    </EntityFactValue>
                </EntityFactRow>
            ) : null}
            {profile.id ? (
                <EntityFactRow label={t('dialog.user.info.id')}>
                    <EntityFactValue
                        display={compactUserId(profile.id)}
                        title={profile.id}
                    >
                        <EntityFactAction
                            label={t('dialog.user.info.copy_id')}
                            icon={CopyIcon}
                            onClick={onCopyUserId}
                        />
                    </EntityFactValue>
                </EntityFactRow>
            ) : null}
            {userUrl ? (
                <EntityFactRow label={t('dialog.user.info.url')}>
                    <EntityFactValue
                        display={compactUrl(userUrl)}
                        title={userUrl}
                    >
                        <EntityFactAction
                            label={t('common.actions.open_link')}
                            icon={ExternalLinkIcon}
                            onClick={onOpenUserUrl}
                        />
                        <EntityFactAction
                            label={t('dialog.user.info.copy_url')}
                            icon={CopyIcon}
                            onClick={onCopyUserUrl}
                        />
                    </EntityFactValue>
                </EntityFactRow>
            ) : null}
            {dateJoined ? (
                <EntityFactRow
                    label={t('dialog.user.info.date_joined')}
                    value={dateJoined}
                />
            ) : null}
            {discordId ? (
                <EntityFactRow label="Discord">
                    <EntityFactValue
                        display={t('common.actions.open')}
                        mono={false}
                    >
                        <EntityFactAction
                            label={t('dialog.user.tags.open_in_discord')}
                            icon={ExternalLinkIcon}
                            onClick={() => onOpenDiscordProfile(discordId)}
                        />
                    </EntityFactValue>
                </EntityFactRow>
            ) : null}
            {bioLinks.map((link) => (
                <EntityLinkFactRow
                    key={link}
                    link={link}
                    onOpen={onOpenLink}
                    onCopy={onCopyLink}
                />
            ))}
        </EntityFactList>
    );
}

export function UserDialogHeaderSection({
    headerModel: model,
    headerCommands: commands
}: {
    headerModel: UserHeaderModel;
    headerCommands: UserHeaderCommands;
}) {
    const { t } = useTranslation();
    const { languageName, languageDetail } = useLanguageNames();
    const resolvedThemeMode = useResolvedThemeMode();
    const {
        actionStatus = 'idle',
        appearanceVisibility,
        avatarOverrideState,
        bioLinks,
        bannerColor,
        bannerFallbackUrl,
        canInviteFromCurrentLocation,
        currentAvatarTarget,
        currentUserAccountStanding,
        currentUserBoopingEnabled,
        detail,
        extendedModerationState,
        fallbackAvatarTarget,
        estimatedOnlineDurationMs,
        friendNumber,
        friendRequestState,
        imageUrl,
        isCurrentUser,
        isFriend,
        loadStatus,
        moderationState,
        platform,
        PlatformIcon,
        previousDisplayNames,
        profile,
        profileAppearance,
        profileIconUrl,
        profileLanguages,
        profileTitle,
        pronounsText,
        recentDialogShortcut,
        statusDotClassName,
        statusStateText,
        username,
        userUrl
    } = model;
    const {
        onAvatarOverride,
        onBoop,
        onCopyDisplayName,
        onCopyUserId,
        onCopyUsername,
        onCopyUserUrl,
        onCopyLink,
        onOpenLink,
        onEditMemo,
        onEditSelfProfile,
        onEditSelfStatus,
        onExtendedModeration,
        onFriendRequest,
        onGroupModeration,
        onImageClick,
        onInvite,
        onInviteMessage,
        onInviteRequest,
        onInviteRequestMessage,
        onInviteToGroup,
        onModeration,
        onOpenDiscordProfile,
        onOpenFallbackAvatar,
        onOpenImagePreview,
        onOpenUserIcon,
        onOpenUserUrl,
        onRefresh,
        onReportUser,
        onShowVrchatAccount,
        onShowAvatarAuthor,
        onShowInstanceHistory,
        onToggleBadgeShowcased,
        onToggleBadgeVisibility,
        onToggleSelfAgeVerification,
        onToggleSelfAvatarCopying,
        onToggleSelfBooping,
        onToggleSelfDiscordConnections,
        onToggleSelfSharedConnections,
        onUnfriend
    } = commands;
    const actionMenuModel = {
        actionStatus,
        avatarOverrideState,
        canInviteFromCurrentLocation,
        currentAvatarTarget,
        currentUserAccountStanding,
        currentUserBoopingEnabled,
        extendedModerationState,
        fallbackAvatarTarget,
        friendRequestState,
        isCurrentUser,
        isFriend,
        loadStatus,
        moderationState,
        profile,
        recentDialogShortcut
    };
    const actionMenuCommands = {
        onAvatarOverride,
        onBoop,
        onEditMemo,
        onEditSelfProfile,
        onEditSelfStatus,
        onExtendedModeration,
        onFriendRequest,
        onGroupModeration,
        onInvite,
        onInviteMessage,
        onInviteRequest,
        onInviteRequestMessage,
        onInviteToGroup,
        onModeration,
        onOpenFallbackAvatar,
        onRefresh,
        onReportUser,
        onShowVrchatAccount,
        onShowAvatarAuthor,
        onShowInstanceHistory,
        onUnfriend
    };
    const factsModel = {
        actionStatus,
        bioLinks,
        isCurrentUser,
        profile,
        username,
        userUrl
    };
    const factsCommands = {
        onCopyUserId,
        onCopyUsername,
        onCopyUserUrl,
        onCopyLink,
        onOpenLink,
        onOpenDiscordProfile,
        onOpenUserUrl,
        onToggleSelfAgeVerification,
        onToggleSelfAvatarCopying,
        onToggleSelfBooping,
        onToggleSelfDiscordConnections,
        onToggleSelfSharedConnections
    };
    const hasTitleMeta = Boolean(profileLanguages?.length);
    const hasIdentityMeta = Boolean(
        pronounsText || previousDisplayNames.length
    );
    const estimatedOnlineForText = estimatedOnlineDurationMs
        ? formatStatsDuration(estimatedOnlineDurationMs)
        : '';
    const hasProfileBadges = hasRenderableUserProfileBadges(profile);
    const isOwner = profile.id === OWNER_USER_ID;
    const profileBackgroundStyle = appearanceVisibility.profileBackground
        ? resolveProfileBackgroundStyle(profile, resolvedThemeMode === 'dark')
        : undefined;
    const nameplateEffect = appearanceVisibility.nameplateEffect
        ? profileAppearance.nameplateEffect
        : undefined;
    const nameplateGradientStart = normalizeProfileAppearanceColor(
        nameplateEffect?.metadata?.gradientStart
    );
    const nameplateGradientEnd = normalizeProfileAppearanceColor(
        nameplateEffect?.metadata?.gradientEnd
    );
    const nameplateStyle = linearGradientStyle(
        90,
        nameplateGradientStart,
        nameplateGradientEnd
    );
    const nameplateAssets = resolveProfileDecorationAssetUrls(nameplateEffect);
    const hasNameplateAppearance = Boolean(
        nameplateStyle ||
        nameplateAssets.animatedUrl ||
        nameplateAssets.staticUrl
    );
    const copyableDisplayName = String(
        profile.displayName || profile.username || ''
    ).trim();
    const showIncomingRequestBanner =
        !isCurrentUser && !isFriend && friendRequestState.incoming;
    const relationshipBadges = isCurrentUser
        ? []
        : deriveUserRelationshipBadges({
              isFriend,
              friendRequestState,
              moderationState,
              avatarOverrideState,
              extendedModerationState
          }).filter(
              (badge) =>
                  !showIncomingRequestBanner || badge !== 'request-received'
          );
    const hasHeaderMedia = Boolean(
        bannerColor || imageUrl || bannerFallbackUrl || profileIconUrl
    );
    const collapseHeaderMedia =
        !hasHeaderMedia && (loadStatus === 'ready' || loadStatus === 'error');
    const fallbackInitial = Array.from(copyableDisplayName)[0] ?? '';
    const decorationPlayback = useProfileDecorationPlayback(profile.id ?? '');
    return (
        <EntityOverviewCard
            {...decorationPlayback.hoverProps}
            style={profileBackgroundStyle}
            className={cn(
                'relative isolate overflow-hidden',
                profileBackgroundStyle && 'bg-transparent'
            )}
            media={
                <UserDialogHeaderMedia
                    key={profile.id}
                    bannerAlt={profile.displayName || profile.id || 'User'}
                    bannerColor={bannerColor}
                    bannerFallbackUrl={bannerFallbackUrl}
                    bannerUrl={imageUrl}
                    collapsed={collapseHeaderMedia}
                    fallbackInitial={fallbackInitial.toUpperCase()}
                    iconFrame={
                        appearanceVisibility.avatarFrame
                            ? profileAppearance.iconFrame
                            : undefined
                    }
                    iconFrameAnimated={decorationPlayback.active}
                    onBannerClick={onImageClick}
                    onOpenUserIcon={onOpenUserIcon}
                    userIconLabel={t('dialog.user.action.open_user_icon')}
                    userIconUrl={profileIconUrl}
                />
            }
        >
            <UserDialogProfileDecorationImage
                item={
                    appearanceVisibility.profileEffect
                        ? profileAppearance.profileEffect
                        : undefined
                }
                animated={decorationPlayback.active}
                className="absolute inset-x-0 top-0 z-20 aspect-[4/5] overflow-hidden rounded-t-lg"
                imageClassName="object-cover"
            />
            <div className="flex min-w-0 flex-col gap-2.5">
                <div className="flex min-w-0 items-center gap-2">
                    <div
                        style={nameplateStyle}
                        className="relative isolate -ml-1.5 min-h-9 min-w-0 flex-1 overflow-hidden rounded-md"
                    >
                        <UserDialogProfileDecorationImage
                            item={nameplateEffect}
                            animated={decorationPlayback.active}
                            className="absolute inset-0 z-0"
                            imageClassName="object-cover"
                            staticResolution={256}
                        />
                        <CardTitle
                            className={cn(
                                'relative z-10 flex min-h-9 min-w-0 items-center gap-x-2 px-1.5 py-1 text-lg leading-tight',
                                hasNameplateAppearance && 'text-white'
                            )}
                        >
                            {isFriend || isCurrentUser ? (
                                <span className="flex size-4 shrink-0 items-center justify-center">
                                    <UserStatusDot
                                        aria-label={
                                            statusStateText || undefined
                                        }
                                        role={
                                            statusStateText ? 'img' : undefined
                                        }
                                        title={statusStateText || undefined}
                                        statusDotClassName={statusDotClassName}
                                        className="inline-block size-2.5 shrink-0 align-middle"
                                        variant="inline"
                                    />
                                </span>
                            ) : null}
                            {copyableDisplayName ? (
                                <Tooltip>
                                    <TooltipTrigger
                                        render={
                                            <Button
                                                type="button"
                                                variant="ghost"
                                                className="h-auto min-w-0 flex-1 shrink justify-start overflow-hidden p-0 text-left text-lg leading-tight font-semibold shadow-none hover:bg-transparent hover:text-inherit hover:shadow-none dark:hover:bg-transparent"
                                                onClick={() =>
                                                    onCopyDisplayName(
                                                        copyableDisplayName
                                                    )
                                                }
                                            >
                                                <AutoFitDisplayName
                                                    text={profileTitle}
                                                />
                                            </Button>
                                        }
                                    />
                                    <TooltipContent>
                                        {t('common.actions.copy')}
                                    </TooltipContent>
                                </Tooltip>
                            ) : (
                                <span
                                    className="min-w-0 truncate"
                                    title={profileTitle}
                                >
                                    {profileTitle}
                                </span>
                            )}
                            {isOwner ? (
                                <Tooltip>
                                    <TooltipTrigger
                                        render={
                                            <span
                                                className="owner-badge"
                                                role="img"
                                                aria-label={t(
                                                    'dialog.user.badges.developer',
                                                    {
                                                        defaultValue:
                                                            'VRCX-0 Developer'
                                                    }
                                                )}
                                            >
                                                <GemIcon aria-hidden="true" />
                                            </span>
                                        }
                                    />
                                    <TooltipContent>
                                        {t('dialog.user.badges.developer', {
                                            defaultValue: 'VRCX-0 Developer'
                                        })}
                                    </TooltipContent>
                                </Tooltip>
                            ) : null}
                        </CardTitle>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                        <UserDialogHeaderActions
                            actionMenuModel={actionMenuModel}
                            actionMenuCommands={actionMenuCommands}
                        />
                    </div>
                </div>
                {showIncomingRequestBanner ? (
                    <div
                        role="group"
                        aria-label={t(
                            'dialog.user.friend_request.incoming_banner'
                        )}
                        className="border-stroke-subtle bg-muted/40 flex min-w-0 flex-col gap-2 rounded-md border p-2.5"
                    >
                        <div className="flex min-w-0 items-center gap-2 text-sm">
                            <HeaderRowIcon icon={<UserPlusIcon />} />
                            <span className="min-w-0">
                                {t(
                                    'dialog.user.friend_request.incoming_banner'
                                )}
                            </span>
                        </div>
                        <div className="flex min-w-0 gap-2">
                            <Button
                                type="button"
                                size="sm"
                                className="min-w-0 flex-1"
                                disabled={actionStatus !== 'idle'}
                                onClick={() => onFriendRequest('accept')}
                            >
                                {t('common.actions.accept')}
                            </Button>
                            <Button
                                type="button"
                                size="sm"
                                variant="outline"
                                className="min-w-0 flex-1"
                                disabled={actionStatus !== 'idle'}
                                onClick={() => onFriendRequest('decline')}
                            >
                                {t('common.actions.decline')}
                            </Button>
                        </div>
                    </div>
                ) : null}
                <UserDialogHeaderFlags
                    profile={profile}
                    relationshipBadges={relationshipBadges}
                />
                <div className="text-muted-foreground flex min-w-0 flex-col gap-1.5 text-xs">
                    {estimatedOnlineForText ? (
                        <HeaderMetaRow icon={<ClockIcon />}>
                            <span className="min-w-0 truncate">
                                {t('dialog.user.info.estimated_online_for', {
                                    duration: estimatedOnlineForText
                                })}
                            </span>
                        </HeaderMetaRow>
                    ) : null}
                    <HeaderMetaRow>
                        <UserDialogHeaderAttributes
                            profile={profile}
                            friendNumber={isFriend ? friendNumber : undefined}
                            platform={platform}
                            PlatformIcon={PlatformIcon}
                        />
                    </HeaderMetaRow>
                    {hasIdentityMeta ? (
                        <HeaderMetaRow
                            icon={pronounsText ? undefined : <UserRoundIcon />}
                        >
                            {pronounsText ? (
                                <Tooltip>
                                    <TooltipTrigger
                                        render={
                                            <span className="flex min-w-0 cursor-default items-center gap-2">
                                                <HeaderRowIcon
                                                    icon={<UserRoundIcon />}
                                                />
                                                <span className="min-w-0 truncate">
                                                    {pronounsText}
                                                </span>
                                            </span>
                                        }
                                    />
                                    <TooltipContent>
                                        {t('dialog.user.pronouns')}
                                    </TooltipContent>
                                </Tooltip>
                            ) : null}
                            <PreviousDisplayNamesBadge
                                names={previousDisplayNames}
                                onCopyName={onCopyDisplayName}
                            />
                        </HeaderMetaRow>
                    ) : null}
                    {hasTitleMeta ? (
                        <HeaderMetaRow icon={<GlobeIcon />}>
                            {profileLanguages.map((language, index) => {
                                return (
                                    <span
                                        key={language.key}
                                        className="inline-flex shrink-0 items-center"
                                    >
                                        <Tooltip>
                                            <TooltipTrigger
                                                render={
                                                    <span className="cursor-default">
                                                        {languageName(
                                                            language.key
                                                        )}
                                                    </span>
                                                }
                                            />
                                            <TooltipContent>
                                                {languageDetail(
                                                    language.key,
                                                    language.value
                                                )}
                                            </TooltipContent>
                                        </Tooltip>
                                        {index < profileLanguages.length - 1 ? (
                                            <span className="mx-1 opacity-50">
                                                ·
                                            </span>
                                        ) : null}
                                    </span>
                                );
                            })}
                        </HeaderMetaRow>
                    ) : null}
                </div>
            </div>

            {hasProfileBadges ? (
                <>
                    <Separator />
                    <div className="flex flex-wrap items-center gap-1.5">
                        <UserDialogHeaderMediaBadges
                            profile={profile}
                            profileTitle={profileTitle}
                            actionStatus={actionStatus}
                            isCurrentUser={isCurrentUser}
                            onOpenImagePreview={onOpenImagePreview}
                            onToggleBadgeVisibility={onToggleBadgeVisibility}
                            onToggleBadgeShowcased={onToggleBadgeShowcased}
                        />
                    </div>
                </>
            ) : null}

            {profile.statusDescription ? (
                <>
                    <Separator />
                    {isCurrentUser && onEditSelfStatus ? (
                        <Button
                            type="button"
                            variant="ghost"
                            className="text-muted-foreground hover:text-foreground h-auto max-h-24 w-full min-w-0 justify-start overflow-auto p-0 text-left text-sm whitespace-pre-wrap hover:bg-transparent"
                            title={t('dialog.user.actions.edit_status')}
                            onClick={onEditSelfStatus}
                        >
                            <span className="flex min-w-0 items-start gap-2">
                                <HeaderRowIcon
                                    icon={<PencilIcon />}
                                    className="mt-0.5"
                                />
                                <span className="min-w-0">
                                    {typeof profile.statusDescription ===
                                    'string'
                                        ? profile.statusDescription
                                        : ''}
                                </span>
                            </span>
                        </Button>
                    ) : (
                        <div className="text-muted-foreground flex max-h-24 min-w-0 items-start gap-2 overflow-auto text-sm whitespace-pre-wrap">
                            <HeaderRowIcon
                                icon={<PencilIcon />}
                                className="mt-0.5"
                            />
                            <span className="min-w-0">
                                {typeof profile.statusDescription === 'string'
                                    ? profile.statusDescription
                                    : ''}
                            </span>
                        </div>
                    )}
                </>
            ) : null}

            {detail ? (
                <div className="text-muted-foreground text-xs">
                    {isValidElement(detail)
                        ? detail
                        : userFacingErrorMessage(
                              detail,
                              t('common.error.failed_to_load_data')
                          )}
                </div>
            ) : null}

            <UserDialogHeaderFacts
                factsModel={factsModel}
                factsCommands={factsCommands}
            />
        </EntityOverviewCard>
    );
}
