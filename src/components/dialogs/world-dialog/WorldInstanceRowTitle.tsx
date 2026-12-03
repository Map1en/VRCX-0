import { Fragment, type ComponentProps } from 'react';
import { useTranslation } from 'react-i18next';

import {
    instanceLanguageBadges,
    instanceLanguageRows
} from '@/components/instances/instanceLanguages';
import { useLanguageNames } from '@/components/language/useLanguageNames';
import { RegionCodeBadge } from '@/components/location/RegionCodeBadge';
import { LocationWorld } from '@/components/LocationWorld';
import { parseLocation } from '@/shared/utils/location';
import { HintTooltip } from '@/ui/hint-tooltip';

export type WorldInstanceTag = { label: string; hint?: string };

export function WorldInstanceLanguage({
    languageSource
}: {
    languageSource: unknown;
}) {
    const { t } = useTranslation();
    const { languageName } = useLanguageNames();
    const languageBadges = instanceLanguageBadges(
        instanceLanguageRows(languageSource, languageName),
        {
            declared: (languages) =>
                t('dialog.world.instances.languages_declared', { languages }),
            current: (languages) =>
                t('dialog.world.instances.languages_current', { languages })
        }
    );
    const [firstBadge] = languageBadges;
    if (!firstBadge) {
        return null;
    }
    const moreCount = languageBadges.length - 1;
    const tooltip = languageBadges.map((badge) => badge.tooltip).join(' · ');

    return (
        <HintTooltip label={tooltip}>
            <span className="text-muted-foreground shrink-0 text-xs whitespace-nowrap">
                {languageName(firstBadge.code)}
                {moreCount > 0 ? ` +${moreCount}` : ''}
            </span>
        </HintTooltip>
    );
}

export function WorldInstanceRowTitle({
    location,
    displayName,
    description,
    tags,
    locationWorldProps
}: {
    location: string;
    displayName: string;
    description: string;
    tags: WorldInstanceTag[];
    locationWorldProps: ComponentProps<typeof LocationWorld>;
}) {
    const locationLabel = (className: string) => (
        <LocationWorld
            {...locationWorldProps}
            showRegion={false}
            className={className}
        />
    );

    return (
        <div className="flex min-w-0 flex-1 items-start">
            <span className="flex h-6 w-8 shrink-0 items-center">
                <RegionCodeBadge
                    region={parseLocation(location).region}
                    className="text-muted-foreground/80 border-transparent bg-transparent px-0 text-[11px]"
                />
            </span>
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
                <div className="flex min-h-6 min-w-0 items-center">
                    {displayName ? (
                        <span className="truncate text-sm font-medium">
                            {displayName}
                        </span>
                    ) : (
                        locationLabel('min-w-0 text-sm')
                    )}
                </div>
                {displayName || tags.length ? (
                    <div className="text-muted-foreground flex min-w-0 items-center gap-1.5 text-xs">
                        {displayName
                            ? locationLabel(
                                  'min-w-0 shrink text-xs [&_button]:text-xs'
                              )
                            : null}
                        {tags.length ? (
                            <>
                                {displayName ? (
                                    <span aria-hidden="true">·</span>
                                ) : null}
                                <span className="text-muted-foreground/70 min-w-0 truncate">
                                    {tags.map((tag, index) => (
                                        <Fragment key={`${tag.label}:${index}`}>
                                            {index ? ' · ' : null}
                                            {tag.hint ? (
                                                <HintTooltip label={tag.hint}>
                                                    <span>{tag.label}</span>
                                                </HintTooltip>
                                            ) : (
                                                tag.label
                                            )}
                                        </Fragment>
                                    ))}
                                </span>
                            </>
                        ) : null}
                    </div>
                ) : null}
                {description ? (
                    <HintTooltip label={description}>
                        <p className="text-muted-foreground truncate text-xs">
                            {description}
                        </p>
                    </HintTooltip>
                ) : null}
            </div>
        </div>
    );
}
