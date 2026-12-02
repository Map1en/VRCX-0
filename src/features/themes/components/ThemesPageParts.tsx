import {
    ArrowUpIcon,
    BadgeCheckIcon,
    BrushIcon,
    DownloadIcon,
    EllipsisIcon,
    ExternalLinkIcon,
    Trash2Icon
} from 'lucide-react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import type { CommunityThemeManifest } from '@/domain/themes/types';
import { openExternalLink } from '@/services/entityMediaService';
import { Badge } from '@/ui/shadcn/badge';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogTitle
} from '@/ui/shadcn/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger
} from '@/ui/shadcn/dropdown-menu';

import { resolveThemeAuthorUrl, themeRepositoryPageUrl } from '../themeHelpers';

export type CommunityThemeListEntry = {
    id: string;
    name: string;
    version: string;
    latestVersion: string | null;
    downloads: number | null;
    manifest: CommunityThemeManifest | null;
    modeSwitch: boolean;
    installed: boolean;
    active: boolean;
};

function themeVersionText(entry: CommunityThemeListEntry) {
    return entry.latestVersion
        ? `v${entry.version} → ${entry.latestVersion}`
        : `v${entry.version}`;
}

function AuthorLink({ manifest }: { manifest: CommunityThemeManifest }) {
    const authorUrl = resolveThemeAuthorUrl(manifest);
    return (
        <Button
            type="button"
            variant="link"
            size="xs"
            className="text-content-secondary hover:text-foreground h-auto min-w-0 justify-start p-0 text-xs font-normal hover:no-underline"
            title={authorUrl}
            onClick={() => {
                void openExternalLink(authorUrl);
            }}
        >
            <span className="truncate">{manifest.author.name}</span>
        </Button>
    );
}

function ThemePreview({
    entry,
    className
}: {
    entry: CommunityThemeListEntry;
    className?: string;
}) {
    return (
        <div
            className={`bg-muted overflow-hidden rounded-md border ${className ?? ''}`}
        >
            {entry.manifest ? (
                <img
                    src={entry.manifest.previewUrl}
                    alt={entry.name}
                    className="aspect-video w-full object-cover"
                    loading="lazy"
                />
            ) : (
                <div className="aspect-video w-full" />
            )}
        </div>
    );
}

function ThemeStatusBadge({ entry }: { entry: CommunityThemeListEntry }) {
    const { t } = useTranslation();
    if (entry.latestVersion) {
        return (
            <Badge>
                <ArrowUpIcon data-icon="inline-start" />
                {t('view.community_themes.status.update_available')}
            </Badge>
        );
    }
    if (entry.active) {
        return (
            <Badge variant="secondary">
                <BadgeCheckIcon data-icon="inline-start" />
                {t('view.community_themes.status.active')}
            </Badge>
        );
    }
    if (entry.installed) {
        return (
            <Badge variant="secondary">
                {t('view.community_themes.status.installed')}
            </Badge>
        );
    }
    return null;
}

export function ThemeActionsMenu({
    entry,
    onDisable,
    onDelete
}: {
    entry: CommunityThemeListEntry;
    onDisable: () => void;
    onDelete: () => void;
}) {
    const { t } = useTranslation();
    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon-sm"
                        aria-label={t('accessibility.more')}
                    >
                        <EllipsisIcon data-icon="icon" />
                    </Button>
                }
            />
            <DropdownMenuContent align="end" className="w-44">
                {entry.active ? (
                    <DropdownMenuItem onClick={onDisable}>
                        <BrushIcon />
                        {t('view.community_themes.action.disable_theme')}
                    </DropdownMenuItem>
                ) : null}
                <DropdownMenuItem variant="destructive" onClick={onDelete}>
                    <Trash2Icon />
                    {t('view.community_themes.action.delete_theme')}
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

export function CurrentThemeBar({
    entry,
    loading,
    onUpdate,
    onOpen,
    modeControl,
    menu
}: {
    entry: CommunityThemeListEntry;
    loading: boolean;
    onUpdate: () => void;
    onOpen: () => void;
    modeControl: ReactNode;
    menu: ReactNode;
}) {
    const { t } = useTranslation();
    return (
        <div className="border-border/70 bg-card/40 flex min-w-0 flex-wrap items-center gap-3 rounded-lg border p-2.5">
            <button
                type="button"
                onClick={onOpen}
                aria-label={entry.name}
                className="focus-visible:ring-ring/50 w-28 shrink-0 cursor-pointer rounded-md outline-none focus-visible:ring-3"
            >
                <ThemePreview entry={entry} />
            </button>
            <div className="grid min-w-40 flex-1 gap-0.5">
                <span className="text-content-primary truncate text-sm font-medium">
                    {entry.name}
                </span>
                <div className="text-content-tertiary flex min-w-0 items-center gap-1 text-xs">
                    {entry.manifest ? (
                        <>
                            <AuthorLink manifest={entry.manifest} />
                            <span aria-hidden="true">·</span>
                        </>
                    ) : null}
                    <span className="shrink-0 tabular-nums">
                        {themeVersionText(entry)}
                    </span>
                </div>
                {entry.manifest?.testedWith ? (
                    <span className="text-content-tertiary text-xs">
                        {t('view.community_themes.status.tested_with', {
                            version: entry.manifest.testedWith
                        })}
                    </span>
                ) : null}
            </div>
            <div className="ml-auto flex shrink-0 items-center gap-1.5">
                {entry.latestVersion ? (
                    <Button
                        type="button"
                        size="sm"
                        disabled={loading}
                        onClick={onUpdate}
                    >
                        <DownloadIcon data-icon="inline-start" />
                        {t('view.community_themes.action.update')}
                    </Button>
                ) : null}
                {modeControl}
                {menu}
            </div>
        </div>
    );
}

export function ThemeCatalogCard({
    entry,
    onOpen
}: {
    entry: CommunityThemeListEntry;
    onOpen: () => void;
}) {
    return (
        <button
            type="button"
            onClick={onOpen}
            className="border-border/70 bg-card/40 hover:border-border focus-visible:ring-ring/50 flex min-w-0 cursor-pointer flex-col gap-2 rounded-lg border p-1.5 text-left outline-none focus-visible:ring-3"
        >
            <div className="relative w-full">
                <ThemePreview entry={entry} />
                <div className="absolute top-1.5 right-1.5">
                    <ThemeStatusBadge entry={entry} />
                </div>
            </div>
            <div className="grid w-full min-w-0 gap-0.5 px-1 pb-1">
                <span className="text-content-primary truncate text-sm font-medium">
                    {entry.name}
                </span>
                <div className="text-content-tertiary flex min-w-0 items-center gap-1 text-xs">
                    {entry.manifest ? (
                        <span className="truncate">
                            {entry.manifest.author.name}
                        </span>
                    ) : null}
                    {entry.manifest && entry.downloads !== null ? (
                        <span aria-hidden="true">·</span>
                    ) : null}
                    {entry.downloads === null ? null : (
                        <span className="inline-flex shrink-0 items-center gap-0.5 tabular-nums">
                            <DownloadIcon
                                aria-hidden="true"
                                className="size-3"
                            />
                            {entry.downloads.toLocaleString()}
                        </span>
                    )}
                </div>
            </div>
        </button>
    );
}

function DetailRow({ label, value }: { label: string; value: ReactNode }) {
    return (
        <div className="border-border/60 flex items-center justify-between gap-3 border-b py-1.5 text-xs last:border-b-0">
            <span className="text-content-tertiary">{label}</span>
            <span className="text-content-secondary min-w-0 truncate text-right tabular-nums">
                {value}
            </span>
        </div>
    );
}

export function ThemeDetailDialog({
    entry,
    loading,
    onOpenChange,
    onPrimaryAction,
    menu
}: {
    entry: CommunityThemeListEntry | null;
    loading: boolean;
    onOpenChange: (open: boolean) => void;
    onPrimaryAction: () => void;
    menu: ReactNode;
}) {
    const { t } = useTranslation();

    return (
        <Dialog open={entry !== null} onOpenChange={onOpenChange}>
            {entry ? (
                <DialogContent className="sm:max-w-4xl">
                    <div className="grid min-w-0 gap-4 md:grid-cols-[minmax(0,1.7fr)_minmax(0,1fr)]">
                        <div className="bg-muted overflow-hidden rounded-md border">
                            {entry.manifest ? (
                                <img
                                    src={entry.manifest.previewUrl}
                                    alt={entry.name}
                                    className="aspect-video w-full object-contain"
                                />
                            ) : (
                                <div className="aspect-video w-full" />
                            )}
                        </div>
                        <div className="flex min-w-0 flex-col gap-3">
                            <div className="grid gap-1 pr-8">
                                <DialogTitle className="text-content-primary">
                                    {entry.name}
                                </DialogTitle>
                                {entry.manifest ? (
                                    <AuthorLink manifest={entry.manifest} />
                                ) : null}
                            </div>
                            {entry.manifest?.description ? (
                                <DialogDescription className="text-content-secondary text-xs leading-5">
                                    {entry.manifest.description}
                                </DialogDescription>
                            ) : null}
                            <div>
                                <DetailRow
                                    label={t(
                                        'view.community_themes.field.version'
                                    )}
                                    value={themeVersionText(entry)}
                                />
                                {entry.manifest?.testedWith ? (
                                    <DetailRow
                                        label={t(
                                            'view.community_themes.field.tested_with'
                                        )}
                                        value={entry.manifest.testedWith}
                                    />
                                ) : null}
                                {entry.downloads === null ? null : (
                                    <DetailRow
                                        label={t(
                                            'view.community_themes.field.downloads'
                                        )}
                                        value={entry.downloads.toLocaleString()}
                                    />
                                )}
                                <DetailRow
                                    label={t(
                                        'view.community_themes.status.mode_switch'
                                    )}
                                    value={
                                        entry.modeSwitch
                                            ? t(
                                                  'view.community_themes.value.yes'
                                              )
                                            : t(
                                                  'view.community_themes.value.no'
                                              )
                                    }
                                />
                            </div>
                            <div className="mt-auto flex flex-wrap items-center gap-2">
                                {entry.active && !entry.latestVersion ? (
                                    <Badge variant="secondary">
                                        <BadgeCheckIcon data-icon="inline-start" />
                                        {t(
                                            'view.community_themes.status.active'
                                        )}
                                    </Badge>
                                ) : (
                                    <Button
                                        type="button"
                                        size="sm"
                                        disabled={loading}
                                        onClick={onPrimaryAction}
                                    >
                                        {entry.installed &&
                                        !entry.latestVersion ? (
                                            <BrushIcon data-icon="inline-start" />
                                        ) : (
                                            <DownloadIcon data-icon="inline-start" />
                                        )}
                                        {entry.latestVersion
                                            ? t(
                                                  'view.community_themes.action.update'
                                              )
                                            : entry.installed
                                              ? t(
                                                    'view.community_themes.action.enable_theme'
                                                )
                                              : t(
                                                    'view.community_themes.action.install'
                                                )}
                                    </Button>
                                )}
                                {entry.manifest ? (
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        onClick={() => {
                                            void openExternalLink(
                                                themeRepositoryPageUrl(entry.id)
                                            );
                                        }}
                                    >
                                        <ExternalLinkIcon data-icon="inline-start" />
                                        {t(
                                            'view.community_themes.action.view_on_github'
                                        )}
                                    </Button>
                                ) : null}
                                <span className="ml-auto">{menu}</span>
                            </div>
                        </div>
                    </div>
                </DialogContent>
            ) : null}
        </Dialog>
    );
}
