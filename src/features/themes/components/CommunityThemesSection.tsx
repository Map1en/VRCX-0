import {
    BadgeCheckIcon,
    BrushIcon,
    CloudOffIcon,
    ExternalLinkIcon,
    DownloadIcon,
    PaletteIcon,
    Trash2Icon
} from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { EmptyState } from '@/components/layout/PageScaffold';
import type { CommunityThemeInstallMetadata } from '@/domain/themes/types';
import { openExternalLink } from '@/services/entityMediaService';
import { useResolvedThemeMode } from '@/services/themeService';
import { AnimatedThemeToggler } from '@/ui/shadcn/animated-theme-toggler';
import { Badge } from '@/ui/shadcn/badge';
import { Button, buttonVariants } from '@/ui/shadcn/button';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/ui/shadcn/tabs';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

import { COMMUNITY_THEMES_REPOSITORY_URL } from '../themeHelpers';
import type { useThemesController } from '../useThemesController';
import { ThemeCatalogCard } from './ThemesPageParts';

type CommunityThemesSectionProps = Pick<
    ReturnType<typeof useThemesController>,
    | 'error'
    | 'catalog'
    | 'installedThemeById'
    | 'enabled'
    | 'installedTheme'
    | 'themeStatsById'
    | 'loading'
    | 'enableTheme'
    | 'installTheme'
    | 'updateTheme'
    | 'updateByThemeId'
    | 'installedThemes'
    | 'disableTheme'
    | 'deleteTheme'
    | 'accentControlled'
    | 'themeModeSwitchable'
    | 'updateThemeMode'
>;

export function CommunityThemesSection({
    error,
    catalog,
    installedThemeById,
    enabled,
    installedTheme,
    themeStatsById,
    loading,
    enableTheme,
    installTheme,
    updateTheme,
    updateByThemeId,
    installedThemes,
    disableTheme,
    deleteTheme,
    accentControlled,
    themeModeSwitchable,
    updateThemeMode
}: CommunityThemesSectionProps) {
    const { t } = useTranslation();
    const resolvedThemeMode = useResolvedThemeMode();
    const [activeTab, setActiveTab] = useState<'browse' | 'installed'>(
        'browse'
    );

    return (
        <Tabs
            value={activeTab}
            onValueChange={(value) => {
                if (value === 'browse' || value === 'installed') {
                    setActiveTab(value);
                }
            }}
            className="flex min-h-0 flex-col gap-3"
        >
            <div className="flex min-w-0 flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                <div className="shrink-0 overflow-x-auto overflow-y-hidden">
                    <TabsList>
                        <TabsTrigger value="browse">
                            {t('view.community_themes.tabs.browse')}
                        </TabsTrigger>
                        <TabsTrigger value="installed">
                            {t('view.community_themes.tabs.installed')}
                            {updateByThemeId.size ? (
                                <span className="text-content-tertiary text-[11px] leading-none font-medium tabular-nums">
                                    {updateByThemeId.size}
                                </span>
                            ) : null}
                        </TabsTrigger>
                    </TabsList>
                </div>
                <Tooltip>
                    <TooltipTrigger
                        render={
                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                className="h-8 w-fit shrink-0"
                                onClick={() => {
                                    void openExternalLink(
                                        COMMUNITY_THEMES_REPOSITORY_URL
                                    );
                                }}
                            >
                                <ExternalLinkIcon data-icon="inline-start" />
                                {t('view.community_themes.action.contribute')}
                            </Button>
                        }
                    />
                    <TooltipContent>
                        {t('view.community_themes.action.contribute_tooltip')}
                    </TooltipContent>
                </Tooltip>
            </div>
            <TabsContent value="browse" className="m-0">
                {error ? (
                    <div className="text-destructive p-2 text-sm">{error}</div>
                ) : null}
                {catalog.length ? (
                    <div className="grid grid-cols-[repeat(auto-fill,minmax(14rem,16rem))] justify-start gap-2">
                        {catalog.map((theme) => {
                            const installedEntry = installedThemeById.get(
                                theme.id
                            );
                            const active =
                                enabled && installedTheme?.themeId === theme.id;
                            const updateAvailable = updateByThemeId.has(
                                theme.id
                            );
                            return (
                                <ThemeCatalogCard
                                    key={theme.id}
                                    theme={theme}
                                    active={active}
                                    installed={Boolean(installedEntry)}
                                    updateAvailable={updateAvailable}
                                    downloads={
                                        themeStatsById[theme.id]?.downloads ?? 0
                                    }
                                    loading={loading}
                                    onInstall={() => {
                                        if (updateAvailable) {
                                            updateTheme(theme.id);
                                            return;
                                        }
                                        if (installedEntry) {
                                            enableTheme(theme.id);
                                            return;
                                        }
                                        installTheme(theme);
                                    }}
                                />
                            );
                        })}
                    </div>
                ) : (
                    <EmptyState
                        variant="panel"
                        icon={CloudOffIcon}
                        title={t('empty_state.theme_catalog_title')}
                        description={t('empty_state.theme_catalog_description')}
                        className="min-h-64 rounded-lg"
                    />
                )}
            </TabsContent>
            <TabsContent value="installed" className="m-0">
                <div className="border-border/70 bg-card/70 rounded-lg border p-3">
                    <div className="mb-3 text-sm font-medium">
                        {t('view.community_themes.installed.header')}
                    </div>
                    {installedThemes.length ? (
                        <div className="grid gap-2">
                            {installedThemes.map(
                                (theme: CommunityThemeInstallMetadata) => {
                                    const active =
                                        enabled &&
                                        installedTheme?.themeId ===
                                            theme.themeId;
                                    const update = updateByThemeId.get(
                                        theme.themeId
                                    );
                                    return (
                                        <div
                                            key={theme.themeId}
                                            className="border-border/70 bg-muted/20 min-w-0 rounded-md border p-3"
                                        >
                                            <div className="flex flex-col gap-3 text-sm">
                                                <div className="flex min-w-0 items-start justify-between gap-3">
                                                    <div className="grid min-w-0 gap-1 text-xs">
                                                        <div className="font-medium">
                                                            {theme.themeName}
                                                        </div>
                                                        <div className="text-muted-foreground">
                                                            {t(
                                                                'view.community_themes.field.version'
                                                            )}
                                                            : {theme.version}
                                                            {update
                                                                ? ` → ${update.latestVersion}`
                                                                : null}
                                                        </div>
                                                        <div className="text-muted-foreground">
                                                            {t(
                                                                'view.community_themes.field.accent_mode'
                                                            )}
                                                            :{' '}
                                                            {theme.accentMode
                                                                ? t(
                                                                      'view.community_themes.value.yes'
                                                                  )
                                                                : t(
                                                                      'view.community_themes.value.no'
                                                                  )}
                                                        </div>
                                                    </div>
                                                    {active ? (
                                                        <Badge className="shrink-0">
                                                            <BadgeCheckIcon data-icon="inline-start" />
                                                            {t(
                                                                'view.community_themes.status.active'
                                                            )}
                                                        </Badge>
                                                    ) : null}
                                                </div>
                                                <div className="flex flex-wrap gap-2">
                                                    {update ? (
                                                        <Button
                                                            type="button"
                                                            size="sm"
                                                            disabled={loading}
                                                            onClick={() =>
                                                                updateTheme(
                                                                    theme.themeId
                                                                )
                                                            }
                                                        >
                                                            <DownloadIcon data-icon="inline-start" />
                                                            {t(
                                                                'view.community_themes.action.update'
                                                            )}
                                                        </Button>
                                                    ) : null}
                                                    {active ? (
                                                        <Button
                                                            type="button"
                                                            variant="outline"
                                                            size="sm"
                                                            onClick={
                                                                disableTheme
                                                            }
                                                        >
                                                            <BrushIcon data-icon="inline-start" />
                                                            {t(
                                                                'view.community_themes.action.disable_theme'
                                                            )}
                                                        </Button>
                                                    ) : (
                                                        <Button
                                                            type="button"
                                                            size="sm"
                                                            onClick={() =>
                                                                enableTheme(
                                                                    theme.themeId
                                                                )
                                                            }
                                                        >
                                                            <BrushIcon data-icon="inline-start" />
                                                            {t(
                                                                'view.community_themes.action.enable_theme'
                                                            )}
                                                        </Button>
                                                    )}
                                                    <Button
                                                        type="button"
                                                        variant="outline"
                                                        size="sm"
                                                        onClick={() =>
                                                            deleteTheme(
                                                                theme.themeId
                                                            )
                                                        }
                                                    >
                                                        <Trash2Icon data-icon="inline-start" />
                                                        {t(
                                                            'view.community_themes.action.delete_theme'
                                                        )}
                                                    </Button>
                                                    {active &&
                                                    theme.modeSwitch &&
                                                    themeModeSwitchable ? (
                                                        <AnimatedThemeToggler
                                                            type="button"
                                                            theme={
                                                                resolvedThemeMode
                                                            }
                                                            onThemeChange={(
                                                                nextThemeMode
                                                            ) => {
                                                                void updateThemeMode(
                                                                    nextThemeMode
                                                                );
                                                            }}
                                                            aria-label={t(
                                                                'nav_tooltip.toggle_theme'
                                                            )}
                                                            className={buttonVariants(
                                                                {
                                                                    variant:
                                                                        'outline',
                                                                    size: 'icon-sm'
                                                                }
                                                            )}
                                                        />
                                                    ) : null}
                                                </div>
                                                {active && accentControlled ? (
                                                    <p className="text-muted-foreground text-xs">
                                                        {t(
                                                            'view.community_themes.installed.accent_controlled'
                                                        )}
                                                    </p>
                                                ) : null}
                                            </div>
                                        </div>
                                    );
                                }
                            )}
                        </div>
                    ) : (
                        <EmptyState
                            variant="panel"
                            icon={PaletteIcon}
                            title={t('empty_state.installed_themes_title')}
                            description={t(
                                'empty_state.installed_themes_description'
                            )}
                            className="min-h-56 border-0"
                        >
                            <Button
                                type="button"
                                variant="link"
                                onClick={() => setActiveTab('browse')}
                            >
                                {t('empty_state.browse_themes')}
                            </Button>
                        </EmptyState>
                    )}
                </div>
            </TabsContent>
        </Tabs>
    );
}
