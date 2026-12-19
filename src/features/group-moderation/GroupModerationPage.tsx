import { Loader2Icon, MessageSquareIcon, ShieldUserIcon } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate, useParams } from 'react-router';

import { hasGroupModerationPermission } from '@/components/dialogs/group-dialog/groupDialogUtils';
import { GroupModerationWorkspace } from '@/components/dialogs/group-dialog/GroupModerationWorkspace';
import { GroupMemberCount } from '@/components/groups/GroupMemberCount';
import { GroupModerationGroupIcon } from '@/components/hosts/tools-dialogs/group-moderation/GroupModerationGroupIcon';
import {
    formatGroupJoinRequestCount,
    useGroupJoinRequestCounts,
    type GroupJoinRequestCount
} from '@/components/hosts/tools-dialogs/group-moderation/useGroupJoinRequestCounts';
import { useModeratableGroups } from '@/components/hosts/tools-dialogs/group-moderation/useModeratableGroups';
import {
    EmptyState,
    LoadingState,
    PageBody,
    PageHeader,
    PageScaffold
} from '@/components/layout/PageScaffold';
import {
    ToolbarIconButton,
    ToolbarRefreshButton,
    ToolbarSearch
} from '@/components/layout/ToolbarControls';
import { ToolPageHeader } from '@/components/layout/ToolPageHeader';
import { FadeInImage } from '@/components/media/FadeInImage';
import type { GroupProfileRecord } from '@/domain/entities/group';
import type { LoadStatus } from '@/domain/shared/types';
import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { cn } from '@/lib/utils';
import type { UserGroupsOverviewGroup } from '@/platform/tauri/bindings';
import groupProfileRepository from '@/repositories/groupProfileRepository';
import { toSearchKey } from '@/services/confusables';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';
import { useFeedbackDraftStore } from '@/state/feedbackDraftStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Badge } from '@/ui/shadcn/badge';
import { Button } from '@/ui/shadcn/button';
import {
    ResizableHandle,
    ResizablePanel,
    ResizablePanelGroup
} from '@/ui/shadcn/resizable';
import { ScrollArea } from '@/ui/shadcn/scroll-area';

type ProfileStatus = LoadStatus;

const RAIL_DEFAULT_SIZE_PX = 240;
const RAIL_MIN_SIZE_PX = 200;
const RAIL_MAX_SIZE_PX = 420;
const MAIN_MIN_SIZE_PX = 320;
const FEEDBACK_DRAFT_PREFIX = 'Group moderation: ';

export function prefillGroupModerationFeedback() {
    const { draft, setDraft } = useFeedbackDraftStore.getState();
    if (!draft.trim()) {
        setDraft(FEEDBACK_DRAFT_PREFIX);
    }
}

export function filterModerationGroups(
    groups: readonly UserGroupsOverviewGroup[],
    search: string
) {
    const query = toSearchKey(search.trim());
    if (!query) {
        return groups;
    }
    return groups.filter((group) =>
        toSearchKey(group.name || group.groupId).includes(query)
    );
}

function GroupJoinRequestBadge({
    joinRequests
}: {
    joinRequests: GroupJoinRequestCount | undefined;
}) {
    const { t } = useTranslation();
    if (!joinRequests) {
        return null;
    }
    if (joinRequests.count === null) {
        return joinRequests.loading ? (
            <Loader2Icon className="text-muted-foreground size-3.5 shrink-0 animate-spin" />
        ) : null;
    }
    if (joinRequests.count <= 0) {
        return null;
    }
    const label = formatGroupJoinRequestCount(joinRequests.count);
    return (
        <Badge
            className="shrink-0 tabular-nums"
            aria-label={t(
                'host.tools_dialogs.group_moderation.join_request_count',
                { value: label }
            )}
        >
            {label}
        </Badge>
    );
}

function GroupModerationRail({
    activeGroupId,
    groups,
    joinRequestCounts,
    joinRequestsRefreshing,
    onRefreshJoinRequests,
    onSelectGroup,
    status,
    error,
    permissionsDegraded,
    onRetry
}: {
    activeGroupId: string;
    groups: UserGroupsOverviewGroup[];
    joinRequestCounts: ReadonlyMap<string, GroupJoinRequestCount>;
    joinRequestsRefreshing: boolean;
    onRefreshJoinRequests: () => void;
    onSelectGroup: (groupId: string) => void;
    status: ProfileStatus;
    error: string;
    permissionsDegraded: boolean;
    onRetry: () => void;
}) {
    const { t } = useTranslation();
    const [search, setSearch] = useState('');
    const visibleGroups = useMemo(
        () => filterModerationGroups(groups, search),
        [groups, search]
    );

    return (
        <div className="bg-muted/30 flex h-full min-w-0 flex-col">
            <div className="flex shrink-0 items-center justify-between gap-2 py-1.5 pr-1.5 pl-3">
                <span className="text-muted-foreground truncate text-xs font-semibold tracking-wide uppercase">
                    {t('host.tools_dialogs.group_moderation.rail_title')}
                </span>
                {joinRequestCounts.size ? (
                    <ToolbarRefreshButton
                        label={t(
                            'host.tools_dialogs.group_moderation.refresh_join_request_counts'
                        )}
                        loading={joinRequestsRefreshing}
                        onRefresh={onRefreshJoinRequests}
                    />
                ) : null}
            </div>
            {groups.length ? (
                <div className="shrink-0 px-1.5 pb-1.5">
                    <ToolbarSearch
                        className="w-full sm:w-full"
                        value={search}
                        onValueChange={setSearch}
                        placeholder={t('dialog.user.action.search_groups')}
                    />
                </div>
            ) : null}
            {permissionsDegraded ? (
                <p className="text-muted-foreground px-3 pb-2 text-xs">
                    {t(
                        'host.tools_dialogs.group_moderation.permissions_degraded'
                    )}
                </p>
            ) : null}
            {status === 'running' ? (
                <LoadingState
                    variant="panel"
                    className="flex-1"
                    label={t('host.tools_dialogs.group_moderation.loading')}
                />
            ) : status === 'error' ? (
                <EmptyState
                    variant="panel"
                    className="flex-1"
                    description={error}
                >
                    <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={onRetry}
                    >
                        {t('common.action.retry')}
                    </Button>
                </EmptyState>
            ) : groups.length ? (
                <ScrollArea className="min-h-0 flex-1">
                    <div className="flex flex-col gap-1 p-1.5">
                        {visibleGroups.length ? null : (
                            <p className="text-muted-foreground px-1.5 py-2 text-xs">
                                {t('view.my_groups.empty_search')}
                            </p>
                        )}
                        {visibleGroups.map((group) => (
                            <Button
                                key={group.groupId}
                                type="button"
                                variant="ghost"
                                className={cn(
                                    'h-auto justify-start gap-2.5 px-2.5 py-2',
                                    group.groupId === activeGroupId &&
                                        'bg-accent text-accent-foreground'
                                )}
                                onClick={() => onSelectGroup(group.groupId)}
                            >
                                <GroupModerationGroupIcon group={group} />
                                <span className="min-w-0 flex-1 text-left">
                                    <span className="block truncate text-sm font-semibold">
                                        {group.name || group.groupId}
                                    </span>
                                    {typeof group.memberCount === 'number' ? (
                                        <GroupMemberCount
                                            count={group.memberCount}
                                            className="text-muted-foreground flex text-xs"
                                        />
                                    ) : null}
                                </span>
                                <GroupJoinRequestBadge
                                    joinRequests={joinRequestCounts.get(
                                        group.groupId
                                    )}
                                />
                            </Button>
                        ))}
                    </div>
                </ScrollArea>
            ) : (
                <EmptyState
                    variant="panel"
                    className="flex-1"
                    title={t('host.tools_dialogs.group_moderation.empty_title')}
                    description={t(
                        'host.tools_dialogs.group_moderation.empty_description'
                    )}
                />
            )}
        </div>
    );
}

function GroupModerationMain({
    endpoint,
    groupId,
    profile,
    status,
    error,
    onRetry,
    onSendFeedback
}: {
    endpoint: string;
    groupId: string;
    profile: GroupProfileRecord | null;
    status: ProfileStatus;
    error: string;
    onRetry: () => void;
    onSendFeedback: () => void;
}) {
    const { t } = useTranslation();

    if (!groupId) {
        return (
            <EmptyState
                className="flex-1"
                title={t(
                    'host.tools_dialogs.group_moderation.select_a_group_title'
                )}
                description={t(
                    'host.tools_dialogs.group_moderation.select_a_group_description'
                )}
            >
                <p className="text-muted-foreground max-w-sm text-xs">
                    {t('host.tools_dialogs.group_moderation.feedback_hint')}{' '}
                    <Button
                        type="button"
                        variant="link"
                        className="h-auto p-0 text-xs"
                        onClick={onSendFeedback}
                    >
                        {t('app_menu.send_feedback')}
                    </Button>
                </p>
            </EmptyState>
        );
    }

    if (status === 'running') {
        return (
            <LoadingState
                className="flex-1"
                label={t('host.tools_dialogs.group_moderation.loading')}
            />
        );
    }

    if (status === 'error' || !profile) {
        return (
            <EmptyState
                className="flex-1"
                description={
                    error ||
                    t(
                        'host.tools_dialogs.toast.failed_to_open_group_moderation'
                    )
                }
            >
                <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={onRetry}
                >
                    {t('common.action.retry')}
                </Button>
            </EmptyState>
        );
    }

    const iconUrl = profile.iconUrl
        ? convertFileUrlToImageUrl(profile.iconUrl, 128)
        : '';
    const canModerate = hasGroupModerationPermission(profile);

    return (
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden p-4">
            <PageHeader className="mb-3 flex-row items-center gap-3 p-0">
                <span className="bg-muted flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-md border">
                    {iconUrl ? (
                        <FadeInImage
                            src={iconUrl}
                            alt=""
                            className="size-full object-cover"
                            fallback={
                                <ShieldUserIcon className="text-muted-foreground size-4" />
                            }
                        />
                    ) : (
                        <ShieldUserIcon className="text-muted-foreground size-4" />
                    )}
                </span>
                <div className="min-w-0">
                    <h2 className="font-heading text-foreground truncate text-base leading-5 font-medium">
                        {profile.name || profile.id}
                    </h2>
                    {canModerate ? (
                        <p className="text-muted-foreground truncate text-xs tabular-nums">
                            {t(
                                'host.tools_dialogs.group_moderation.member_online_count',
                                {
                                    members: profile.memberCount,
                                    online: profile.onlineMemberCount
                                }
                            )}
                        </p>
                    ) : null}
                </div>
            </PageHeader>
            <div className="-mx-1 flex min-h-0 flex-1 flex-col overflow-hidden px-1">
                <GroupModerationWorkspace group={profile} endpoint={endpoint} />
            </div>
        </div>
    );
}

export function GroupModerationPage() {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const { groupId = '' } = useParams();
    const currentUserId =
        useRuntimeStore((state) => state.auth.currentUserId) || '';
    const endpoint =
        useRuntimeStore((state) => state.auth.currentUserEndpoint) || '';

    const {
        status: listStatus,
        error: listError,
        groups,
        permissionsDegraded,
        reload: reloadList
    } = useModeratableGroups({ currentUserId, endpoint });
    const joinRequests = useGroupJoinRequestCounts({
        groups,
        currentUserId,
        endpoint
    });

    const [profileStatus, setProfileStatus] = useState<ProfileStatus>('idle');
    const [profileError, setProfileError] = useState('');
    const [profile, setProfile] = useState<GroupProfileRecord | null>(null);
    const [profileReloadToken, setProfileReloadToken] = useState(0);
    const sendFeedback = () => {
        prefillGroupModerationFeedback();
        navigate('/settings?tab=feedback');
    };

    useEffect(() => {
        if (!groupId) {
            setProfile(null);
            setProfileStatus('idle');
            setProfileError('');
            return;
        }

        let active = true;
        setProfileStatus('running');
        setProfileError('');
        groupProfileRepository
            .getGroupProfile({ groupId })
            .then((nextProfile) => {
                if (!active) {
                    return;
                }
                setProfile(nextProfile);
                setProfileStatus('ready');
            })
            .catch((requestError: unknown) => {
                if (!active) {
                    return;
                }
                setProfileStatus('error');
                setProfileError(
                    userFacingErrorMessage(
                        requestError,
                        t(
                            'host.tools_dialogs.toast.failed_to_open_group_moderation'
                        )
                    )
                );
            });

        return () => {
            active = false;
        };
    }, [groupId, endpoint, profileReloadToken, t]);

    return (
        <PageScaffold className="group-moderation" flushBottom>
            <ToolPageHeader
                toolKey="group-moderation"
                actions={
                    <ToolbarIconButton
                        icon={MessageSquareIcon}
                        label={t('app_menu.send_feedback')}
                        onClick={sendFeedback}
                    />
                }
            />
            <PageBody className="min-h-0 flex-1 flex-row gap-0 overflow-hidden">
                <ResizablePanelGroup
                    id="group-moderation-splitter"
                    orientation="horizontal"
                    className="h-full min-h-0 min-w-0 flex-1"
                >
                    <ResizablePanel
                        id="group-moderation-groups"
                        defaultSize={RAIL_DEFAULT_SIZE_PX}
                        minSize={RAIL_MIN_SIZE_PX}
                        maxSize={RAIL_MAX_SIZE_PX}
                        className="min-w-0"
                        groupResizeBehavior="preserve-pixel-size"
                    >
                        <GroupModerationRail
                            activeGroupId={groupId}
                            groups={groups}
                            joinRequestCounts={joinRequests.counts}
                            joinRequestsRefreshing={joinRequests.refreshing}
                            onRefreshJoinRequests={joinRequests.refresh}
                            status={listStatus}
                            error={listError}
                            permissionsDegraded={permissionsDegraded}
                            onRetry={reloadList}
                            onSelectGroup={(nextGroupId) =>
                                navigate(
                                    `/tools/group-moderation/${nextGroupId}`
                                )
                            }
                        />
                    </ResizablePanel>
                    <ResizableHandle withHandle />
                    <ResizablePanel
                        id="group-moderation-main"
                        minSize={MAIN_MIN_SIZE_PX}
                        className="flex min-w-0"
                    >
                        <GroupModerationMain
                            endpoint={endpoint}
                            groupId={groupId}
                            profile={profile}
                            status={profileStatus}
                            error={profileError}
                            onRetry={() =>
                                setProfileReloadToken((value) => value + 1)
                            }
                            onSendFeedback={sendFeedback}
                        />
                    </ResizablePanel>
                </ResizablePanelGroup>
            </PageBody>
        </PageScaffold>
    );
}
