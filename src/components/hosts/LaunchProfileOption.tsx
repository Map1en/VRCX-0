import { Autocomplete } from '@base-ui/react/autocomplete';
import { ChevronRightIcon, InfoIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/ui/shadcn/button';
import {
    Collapsible,
    CollapsibleContent,
    CollapsibleTrigger
} from '@/ui/shadcn/collapsible';
import { ComboboxContent, ComboboxList } from '@/ui/shadcn/combobox';
import { Input } from '@/ui/shadcn/input';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

const LAUNCH_PROFILE_HISTORY_LIMIT = 5;

export function parseLaunchProfile(value: string): number | null {
    const trimmed = value.trim();
    return /^\d+$/.test(trimmed) ? Number(trimmed) : null;
}

export interface LaunchProfileSettings {
    open: boolean;
    history: string[];
}

export type LaunchProfileSettingsByAccount = Record<
    string,
    LaunchProfileSettings
>;

function isRecord(value: unknown): value is Record<string, unknown> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function parseLaunchProfileSettings(
    value: unknown
): LaunchProfileSettingsByAccount {
    if (!isRecord(value)) {
        return {};
    }
    const settings: LaunchProfileSettingsByAccount = {};
    for (const [userId, entry] of Object.entries(value)) {
        if (!isRecord(entry)) {
            continue;
        }
        settings[userId] = {
            open: entry.open === true,
            history: Array.isArray(entry.history)
                ? entry.history.filter(
                      (item): item is string =>
                          typeof item === 'string' &&
                          parseLaunchProfile(item) !== null
                  )
                : []
        };
    }
    return settings;
}

export function rememberLaunchProfile(
    history: readonly string[],
    profile: number
): string[] {
    const value = String(profile);
    return [value, ...history.filter((entry) => entry !== value)].slice(
        0,
        LAUNCH_PROFILE_HISTORY_LIMIT
    );
}

export function LaunchProfileOption({
    open,
    value,
    history,
    disabled,
    onOpenChange,
    onValueChange
}: {
    open: boolean;
    value: string;
    history: readonly string[];
    disabled: boolean;
    onOpenChange(open: boolean): void;
    onValueChange(value: string): void;
}) {
    const { t } = useTranslation();
    const invalid = open && parseLaunchProfile(value) === null;

    return (
        <Collapsible open={open} onOpenChange={onOpenChange} className="-mt-2">
            <CollapsibleTrigger
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="group text-muted-foreground aria-expanded:bg-transparent"
                    />
                }
            >
                <ChevronRightIcon
                    data-icon="inline-start"
                    className="-translate-y-px transition-transform duration-150 ease-out group-data-[panel-open]:rotate-90"
                />
                {t('dialog.launch.profile.toggle')}
            </CollapsibleTrigger>
            <CollapsibleContent className="-mx-1 -mb-1 h-[var(--collapsible-panel-height)] overflow-hidden transition-[height] duration-150 ease-out data-[ending-style]:h-0 data-[starting-style]:h-0">
                <div className="flex items-center gap-2 p-1">
                    <div className="min-w-0 flex-1">
                        <Autocomplete.Root
                            items={history}
                            filter={null}
                            openOnInputClick
                            value={value}
                            disabled={disabled}
                            onValueChange={onValueChange}
                        >
                            <Autocomplete.Input
                                render={
                                    <Input
                                        inputMode="numeric"
                                        aria-invalid={invalid || undefined}
                                        aria-label={t(
                                            'dialog.launch.profile.input'
                                        )}
                                        className="h-8"
                                    />
                                }
                            />
                            <ComboboxContent className="bg-popover!">
                                <ComboboxList>
                                    {(entry: string) => (
                                        <Autocomplete.Item
                                            key={entry}
                                            value={entry}
                                            className="data-highlighted:bg-accent data-highlighted:text-accent-foreground flex w-full cursor-default items-center rounded-md px-1.5 py-1 text-sm outline-hidden select-none"
                                        >
                                            {entry}
                                        </Autocomplete.Item>
                                    )}
                                </ComboboxList>
                            </ComboboxContent>
                        </Autocomplete.Root>
                    </div>
                    <Tooltip>
                        <TooltipTrigger
                            render={
                                <span
                                    data-testid="launch-profile-hint"
                                    className="text-muted-foreground hover:text-foreground flex shrink-0 cursor-help items-center transition-colors"
                                />
                            }
                        >
                            <InfoIcon className="size-3.5" aria-hidden="true" />
                        </TooltipTrigger>
                        <TooltipContent className="max-w-64">
                            {t('dialog.launch.profile.hint')}
                        </TooltipContent>
                    </Tooltip>
                </div>
            </CollapsibleContent>
        </Collapsible>
    );
}
