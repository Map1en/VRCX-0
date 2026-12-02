import { CloudOffIcon, ExternalLinkIcon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { EmptyState } from '@/components/layout/PageScaffold';
import {
    ToolbarRefreshButton,
    ToolbarSearch,
    ToolbarSegmented,
    ToolbarTabs
} from '@/components/layout/ToolbarControls';
import { openExternalLink } from '@/services/entityMediaService';
import { Button } from '@/ui/shadcn/button';
import { Tabs } from '@/ui/shadcn/tabs';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

import {
    COMMUNITY_THEMES_REPOSITORY_URL,
    THEME_MODE_OPTIONS,
    themeModeLabel
} from '../themeHelpers';
import type { useThemesController } from '../useThemesController';
import {
    type CommunityThemeListEntry,
    CurrentThemeBar,
    ThemeActionsMenu,
    ThemeCatalogCard,
    ThemeDetailDialog
} from './ThemesPageParts';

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
    | 'updateAllThemes'
    | 'refreshCatalog'
    | 'updateByThemeId'
    | 'installedThemes'
    | 'disableTheme'
    | 'deleteTheme'
    | 'themeModeSwitchable'
    | 'themeMode'
    | 'updateThemeMode'
>;

type ThemeFilter = 'all' | 'installed' | 'updates';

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
    updateAllThemes,
    refreshCatalog,
    updateByThemeId,
    installedThemes,
    disableTheme,
    deleteTheme,
    themeModeSwitchable,
    themeMode,
    updateThemeMode
}: CommunityThemesSectionProps) {
    const { t } = useTranslation();
    const [selectedFilter, setFilter] = useState<ThemeFilter>('all');
    const filter =
        selectedFilter === 'updates' && !updateByThemeId.size
            ? 'all'
            : selectedFilter;
    const [query, setQuery] = useState('');
    const [detailThemeId, setDetailThemeId] = useState<string | null>(null);

    const catalogIds = new Set(catalog.map((theme) => theme.id));
    const entries: CommunityThemeListEntry[] = [
        ...catalog.map((manifest) => {
            const installedEntry = installedThemeById.get(manifest.id);
            return {
                id: manifest.id,
                name: manifest.name,
                version: installedEntry?.version ?? manifest.version,
                latestVersion:
                    updateByThemeId.get(manifest.id)?.latestVersion ?? null,
                downloads: themeStatsById[manifest.id]?.downloads ?? 0,
                manifest,
                modeSwitch: manifest.modeSwitch,
                installed: Boolean(installedEntry),
                active: enabled && installedTheme?.themeId === manifest.id
            };
        }),
        ...installedThemes
            .filter((theme) => !catalogIds.has(theme.themeId))
            .map((theme) => ({
                id: theme.themeId,
                name: theme.themeName,
                version: theme.version,
                latestVersion: null,
                downloads: null,
                manifest: null,
                modeSwitch: theme.modeSwitch,
                installed: true,
                active: enabled && installedTheme?.themeId === theme.themeId
            }))
    ];
    const activeEntry = entries.find((entry) => entry.active) ?? null;
    const detailEntry =
        entries.find((entry) => entry.id === detailThemeId) ?? null;
    const installedCount = entries.filter((entry) => entry.installed).length;
    const normalizedQuery = query.trim().toLowerCase();
    const visibleEntries = entries.filter((entry) => {
        if (filter === 'installed' && !entry.installed) {
            return false;
        }
        if (filter === 'updates' && !entry.latestVersion) {
            return false;
        }
        if (!normalizedQuery) {
            return true;
        }
        return [
            entry.name,
            entry.manifest?.author.name ?? '',
            ...(entry.manifest?.tags ?? [])
        ].some((text) => text.toLowerCase().includes(normalizedQuery));
    });

    function runPrimaryAction(entry: CommunityThemeListEntry) {
        if (entry.latestVersion) {
            updateTheme(entry.id);
            return;
        }
        if (entry.installed) {
            void enableTheme(entry.id);
            return;
        }
        if (entry.manifest) {
            void installTheme(entry.manifest);
        }
    }

    function actionsMenu(entry: CommunityThemeListEntry) {
        return entry.installed ? (
            <ThemeActionsMenu
                entry={entry}
                onDisable={() => {
                    void disableTheme();
                }}
                onDelete={() => {
                    void deleteTheme(entry.id);
                }}
            />
        ) : null;
    }

    return (
        <div className="flex min-h-0 flex-col gap-3">
            {activeEntry ? (
                <CurrentThemeBar
                    entry={activeEntry}
                    loading={loading}
                    onUpdate={() => updateTheme(activeEntry.id)}
                    onOpen={() => setDetailThemeId(activeEntry.id)}
                    modeControl={
                        installedTheme?.modeSwitch && themeModeSwitchable ? (
                            <ToolbarSegmented
                                value={themeMode}
                                onValueChange={(nextThemeMode) => {
                                    void updateThemeMode(nextThemeMode);
                                }}
                                options={THEME_MODE_OPTIONS.map((mode) => ({
                                    value: mode,
                                    label: themeModeLabel(mode, t)
                                }))}
                            />
                        ) : null
                    }
                    menu={actionsMenu(activeEntry)}
                />
            ) : null}
            <Tabs
                value={filter}
                onValueChange={(value) => {
                    if (
                        value === 'all' ||
                        value === 'installed' ||
                        value === 'updates'
                    ) {
                        setFilter(value);
                    }
                }}
            >
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                    <ToolbarTabs<ThemeFilter>
                        options={[
                            {
                                value: 'all',
                                label: t('view.community_themes.tabs.all'),
                                count: entries.length
                            },
                            {
                                value: 'installed',
                                label: t(
                                    'view.community_themes.tabs.installed'
                                ),
                                count: installedCount
                            },
                            ...(updateByThemeId.size
                                ? [
                                      {
                                          value: 'updates' as const,
                                          label: t(
                                              'view.community_themes.tabs.updates'
                                          ),
                                          count: updateByThemeId.size
                                      }
                                  ]
                                : [])
                        ]}
                    />
                    <ToolbarSearch
                        value={query}
                        onValueChange={setQuery}
                        commitOnBlur={false}
                        placeholder={t(
                            'view.community_themes.search_placeholder'
                        )}
                        className="sm:w-56"
                    />
                    <div className="ml-auto flex shrink-0 items-center gap-2">
                        {updateByThemeId.size ? (
                            <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                disabled={loading}
                                onClick={() => {
                                    void updateAllThemes();
                                }}
                            >
                                {t('view.community_themes.action.update_all')}
                            </Button>
                        ) : null}
                        <ToolbarRefreshButton
                            onRefresh={refreshCatalog}
                            loading={loading}
                            label={t(
                                'view.community_themes.action.check_updates'
                            )}
                        />
                        <Tooltip>
                            <TooltipTrigger
                                render={
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        onClick={() => {
                                            void openExternalLink(
                                                COMMUNITY_THEMES_REPOSITORY_URL
                                            );
                                        }}
                                    >
                                        <ExternalLinkIcon data-icon="inline-start" />
                                        {t(
                                            'view.community_themes.action.contribute'
                                        )}
                                    </Button>
                                }
                            />
                            <TooltipContent>
                                {t(
                                    'view.community_themes.action.contribute_tooltip'
                                )}
                            </TooltipContent>
                        </Tooltip>
                    </div>
                </div>
            </Tabs>
            {error ? (
                <div className="text-destructive text-sm">{error}</div>
            ) : null}
            {!entries.length ? (
                <EmptyState
                    variant="panel"
                    icon={CloudOffIcon}
                    title={t('empty_state.theme_catalog_title')}
                    description={t('empty_state.theme_catalog_description')}
                    className="min-h-64 rounded-lg"
                />
            ) : visibleEntries.length ? (
                <div className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-3">
                    {visibleEntries.map((entry) => (
                        <ThemeCatalogCard
                            key={entry.id}
                            entry={entry}
                            onOpen={() => setDetailThemeId(entry.id)}
                        />
                    ))}
                </div>
            ) : (
                <p className="text-content-tertiary py-8 text-center text-sm">
                    {t('view.community_themes.browse.no_results')}
                </p>
            )}
            <ThemeDetailDialog
                entry={detailEntry}
                loading={loading}
                onOpenChange={(open) => {
                    if (!open) {
                        setDetailThemeId(null);
                    }
                }}
                onPrimaryAction={() => {
                    if (detailEntry) {
                        runPrimaryAction(detailEntry);
                    }
                }}
                menu={detailEntry ? actionsMenu(detailEntry) : null}
            />
        </div>
    );
}
