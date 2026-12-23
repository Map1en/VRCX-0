import {
    ChevronRightIcon,
    HourglassIcon,
    ShieldAlertIcon,
    ShieldCheckIcon
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { HighlightedCodeBlock } from '@/components/HighlightedCodeBlock';
import { formatDateFilter } from '@/lib/dateTime';
import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { cn } from '@/lib/utils';
import { commands, type ContentFilter } from '@/platform/tauri/bindings';
import { unwrapVrchatResponse } from '@/repositories/vrchatRequest';
import currentUserProfileService from '@/services/currentUserProfileService';
import { toast } from '@/services/toastService';
import { isRecord } from '@/shared/utils/record';
import { Button } from '@/ui/shadcn/button';
import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger
} from '@/ui/shadcn/collapsible';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';
import { Field, FieldLabel } from '@/ui/shadcn/field';
import { Spinner } from '@/ui/shadcn/spinner';
import { Switch } from '@/ui/shadcn/switch';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/ui/shadcn/tabs';

const CONTENT_FILTER_OPTIONS = [
    { value: 'content_gore', labelKey: 'gore' },
    { value: 'content_horror', labelKey: 'horror' },
    { value: 'content_violence', labelKey: 'violence' },
    { value: 'content_sex', labelKey: 'sex' },
    { value: 'content_adult', labelKey: 'adult' }
] as const satisfies readonly { value: ContentFilter; labelKey: string }[];

function isContentFilter(value: unknown): value is ContentFilter {
    return CONTENT_FILTER_OPTIONS.some((option) => option.value === value);
}

function knownContentFilters(value: unknown): ContentFilter[] {
    return Array.isArray(value) ? value.filter(isContentFilter) : [];
}

type AccountStandingState =
    | { status: 'loading' }
    | { status: 'error'; message: string }
    | { status: 'loaded'; json: Record<string, unknown>; loadedAt: number };

export function UserVrchatAccountDialog({
    open,
    onOpenChange,
    currentUserId,
    contentFilters,
    hideContentFilterSettings
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    currentUserId: string;
    contentFilters: unknown;
    hideContentFilterSettings: boolean;
}) {
    const { t } = useTranslation();

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="sm:max-w-lg">
                <DialogHeader>
                    <DialogTitle>
                        {t('dialog.user.vrchat_account.header')}
                    </DialogTitle>
                    <DialogDescription>
                        {t('dialog.user.vrchat_account.description')}
                    </DialogDescription>
                </DialogHeader>
                <Tabs defaultValue="accountStanding" className="min-w-0 gap-4">
                    <TabsList className="w-full">
                        <TabsTrigger value="accountStanding" className="flex-1">
                            {t(
                                'dialog.user.vrchat_account.tabs.account_standing'
                            )}
                        </TabsTrigger>
                        <TabsTrigger value="contentFilters" className="flex-1">
                            {t(
                                'dialog.user.vrchat_account.tabs.content_filters'
                            )}
                        </TabsTrigger>
                    </TabsList>
                    <TabsContent value="accountStanding">
                        <AccountStandingPanel />
                    </TabsContent>
                    <TabsContent value="contentFilters" keepMounted>
                        {hideContentFilterSettings ? (
                            <p className="text-muted-foreground text-sm">
                                {t(
                                    'dialog.user.vrchat_account.content_filters.unavailable'
                                )}
                            </p>
                        ) : (
                            <ContentFiltersPanel
                                currentUserId={currentUserId}
                                contentFilters={contentFilters}
                            />
                        )}
                    </TabsContent>
                </Tabs>
            </DialogContent>
        </Dialog>
    );
}

function ContentFiltersPanel({
    currentUserId,
    contentFilters
}: {
    currentUserId: string;
    contentFilters: unknown;
}) {
    const { t } = useTranslation();
    const [localFilters, setLocalFilters] = useState<ContentFilter[] | null>(
        null
    );
    const [pending, setPending] = useState(false);
    const filters = localFilters ?? knownContentFilters(contentFilters);

    async function toggleFilter(filter: ContentFilter, enabled: boolean) {
        if (pending) {
            return;
        }
        const previous = filters;
        const next = enabled
            ? [...previous.filter((value) => value !== filter), filter]
            : previous.filter((value) => value !== filter);
        setLocalFilters(next);
        setPending(true);
        try {
            const profile = await currentUserProfileService.updateCurrentUser({
                userId: currentUserId,
                params: { contentFilters: next }
            });
            setLocalFilters(
                Array.isArray(profile.contentFilters)
                    ? knownContentFilters(profile.contentFilters)
                    : next
            );
        } catch (error) {
            setLocalFilters(previous);
            toast.add({
                type: 'error',
                title: userFacingErrorMessage(
                    error,
                    t(
                        'dialog.user.vrchat_account.content_filters.update_failed'
                    )
                )
            });
        } finally {
            setPending(false);
        }
    }

    return (
        <div className="flex min-w-0 flex-col gap-3">
            <p className="text-muted-foreground text-sm">
                {t('dialog.user.vrchat_account.content_filters.description')}
            </p>
            <div className="rounded-lg border">
                {CONTENT_FILTER_OPTIONS.map((option) => {
                    const id = `vrchat-content-filter-${option.labelKey}`;
                    return (
                        <Field
                            key={option.value}
                            orientation="horizontal"
                            className="items-center justify-between gap-3 border-b px-3 py-2.5 last:border-b-0"
                        >
                            <FieldLabel htmlFor={id} className="min-w-0">
                                {t(
                                    `dialog.user.vrchat_account.content_filters.items.${option.labelKey}`
                                )}
                            </FieldLabel>
                            <Switch
                                id={id}
                                checked={filters.includes(option.value)}
                                disabled={pending}
                                onCheckedChange={(checked) => {
                                    void toggleFilter(option.value, checked);
                                }}
                            />
                        </Field>
                    );
                })}
            </div>
        </div>
    );
}

function AccountStandingPanel() {
    const { t } = useTranslation();
    const [state, setState] = useState<AccountStandingState>({
        status: 'loading'
    });

    useEffect(() => {
        let cancelled = false;
        commands
            .appVrchatCurrentUserAccountStandingGet()
            .then((response) => {
                const { json } = unwrapVrchatResponse(
                    response,
                    'auth/user/accountStanding'
                );
                if (!cancelled) {
                    setState({
                        status: 'loaded',
                        json: isRecord(json) ? json : {},
                        loadedAt: Date.now()
                    });
                }
            })
            .catch((error: unknown) => {
                if (!cancelled) {
                    setState({
                        status: 'error',
                        message: userFacingErrorMessage(
                            error,
                            t('dialog.user.account_standing.load_failed')
                        )
                    });
                }
            });
        return () => {
            cancelled = true;
        };
    }, [t]);

    if (state.status === 'loading') {
        return (
            <div className="flex justify-center py-6">
                <Spinner />
            </div>
        );
    }
    if (state.status === 'error') {
        return <p className="text-destructive text-sm">{state.message}</p>;
    }
    return <AccountStandingContent json={state.json} now={state.loadedAt} />;
}

const DAY_MS = 24 * 60 * 60 * 1000;

function SanctionCard({
    sanction,
    issueClearDays,
    now
}: {
    sanction: Record<string, unknown>;
    issueClearDays: unknown;
    now: number;
}) {
    const { t } = useTranslation();
    const created = Date.parse(String(sanction.created));
    const expires = Date.parse(String(sanction.expires));
    const isPermanent = sanction.isPermanent === true;
    const clearDays =
        isPermanent || typeof issueClearDays !== 'number'
            ? NaN
            : Math.floor((created - now) / DAY_MS + issueClearDays);
    const isExpired = expires <= now;
    const restrictionDays = Math.max(
        1,
        Math.floor((expires - created) / DAY_MS)
    );

    let title = typeof sanction.type === 'string' ? sanction.type : '';
    if (sanction.type === 'ban' && isPermanent) {
        title = t('dialog.user.account_standing.permanent_restriction');
    } else if (sanction.type === 'ban' && restrictionDays > 0) {
        title = t('dialog.user.account_standing.restriction', {
            count: restrictionDays
        });
    }

    return (
        <li className="bg-card/40 flex flex-col gap-2 rounded-lg border p-3 text-sm">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-0.5">
                <span className="font-medium">{title || '—'}</span>
                {!isPermanent && !Number.isNaN(expires) ? (
                    <span
                        className={cn(
                            'text-xs',
                            isExpired
                                ? 'text-content-tertiary'
                                : 'text-amber-500'
                        )}
                    >
                        {isExpired
                            ? t('dialog.user.account_standing.expired')
                            : t('dialog.user.account_standing.expires_at', {
                                  date: formatDateFilter(
                                      sanction.expires,
                                      'long'
                                  )
                              })}
                    </span>
                ) : null}
            </div>
            {typeof sanction.reason === 'string' && sanction.reason ? (
                <p className="text-content-secondary leading-relaxed wrap-break-word">
                    {sanction.reason}
                </p>
            ) : null}
            {clearDays >= 0 ? (
                <p className="text-content-secondary mt-1 flex items-center gap-1.5 border-t pt-2.5 tabular-nums">
                    <HourglassIcon className="text-content-tertiary size-3.5 shrink-0" />
                    {t('dialog.user.account_standing.removed_in_days', {
                        count: clearDays
                    })}
                </p>
            ) : null}
        </li>
    );
}

function AccountStandingContent({
    json,
    now
}: {
    json: Record<string, unknown>;
    now: number;
}) {
    const { t } = useTranslation();
    const standing = typeof json.standing === 'string' ? json.standing : '';
    const sanctions = Array.isArray(json.sanctions)
        ? json.sanctions.filter(isRecord)
        : [];
    const isGood = standing === 'good';
    const StandingIcon = isGood ? ShieldCheckIcon : ShieldAlertIcon;

    return (
        <div className="flex min-w-0 flex-col gap-5">
            <dl className="flex flex-col gap-1">
                <dt className="text-content-tertiary text-xs">
                    {t('dialog.user.account_standing.status')}
                </dt>
                <dd
                    className={cn(
                        'flex items-center gap-1.5 text-base font-medium capitalize',
                        isGood ? 'text-emerald-500' : 'text-amber-500'
                    )}
                >
                    <StandingIcon className="size-4" />
                    {standing || '—'}
                </dd>
            </dl>
            {sanctions.length > 0 ? (
                <section className="flex flex-col gap-2.5">
                    <div className="flex flex-col gap-0.5">
                        <h3 className="text-sm font-semibold">
                            {t('dialog.user.account_standing.active_issues', {
                                count: sanctions.length
                            })}
                        </h3>
                        <p className="text-content-tertiary text-xs">
                            {t(
                                'dialog.user.account_standing.active_issues_note'
                            )}
                        </p>
                    </div>
                    <ul className="flex flex-col gap-2">
                        {sanctions.map((sanction, index) => (
                            <SanctionCard
                                key={
                                    typeof sanction.id === 'string'
                                        ? sanction.id
                                        : index
                                }
                                sanction={sanction}
                                issueClearDays={json.issueClearDays}
                                now={now}
                            />
                        ))}
                    </ul>
                </section>
            ) : null}
            <Collapsible>
                <CollapsibleTrigger
                    render={
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            className="group text-muted-foreground -ml-2 aria-expanded:bg-transparent"
                        />
                    }
                >
                    <ChevronRightIcon
                        data-icon="inline-start"
                        className="transition-transform duration-150 ease-out group-data-[panel-open]:rotate-90"
                    />
                    {t('dialog.user.account_standing.raw_data')}
                </CollapsibleTrigger>
                <CollapsibleContent className="h-[var(--collapsible-panel-height)] overflow-hidden transition-[height] duration-150 ease-out data-[ending-style]:h-0 data-[starting-style]:h-0">
                    <div className="pt-2">
                        <HighlightedCodeBlock
                            code={JSON.stringify(json, null, 2)}
                            language="json"
                            size="sm"
                            contentClassName="max-h-[45vh]"
                        />
                    </div>
                </CollapsibleContent>
            </Collapsible>
        </div>
    );
}
