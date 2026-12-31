import { CameraIcon, ImageIcon, StarIcon } from 'lucide-react';
import { useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import {
    useLocationMetadataBatch,
    type LocationMetadataEntry
} from '@/components/location/useLocationMetadata';
import { FadeInImage } from '@/components/media/FadeInImage';
import { useScreenshotThumbnailUrl } from '@/components/media/useScreenshotThumbnailUrl';
import { TileShell } from '@/components/tile/TileShell';
import { formatScreenshotDateTime } from '@/lib/dateTime';
import { cn } from '@/lib/utils';
import type { ScreenshotLibraryImage } from '@/platform/tauri/bindings';
import { openWorldDialog } from '@/services/dialogService';
import {
    TILE_FAVORITE_TOGGLE,
    TILE_SELECT_BOX,
    TILE_SELECT_TOGGLE,
    TILE_SELECT_TOGGLE_VISIBLE
} from '@/shared/constants/selectableTile';
import { parseLocation } from '@/shared/utils/location';
import { resolveScreenshotCapturedTime } from '@/shared/utils/screenshot';
import { HintTooltip } from '@/ui/hint-tooltip';
import { Button } from '@/ui/shadcn/button';
import { Checkbox } from '@/ui/shadcn/checkbox';
import { Skeleton } from '@/ui/shadcn/skeleton';
import { Spinner } from '@/ui/shadcn/spinner';

function firstText(...values: Array<string | null | undefined>) {
    return values.map((value) => (value ?? '').trim()).find(Boolean);
}

type ScreenshotThumbnailItem = ScreenshotLibraryImage;

const WORLD_REFERENCE_PATTERN =
    /(?:^|\b)wrld_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}(?::|$|\s)/i;

function normalizeThumbnailWorldName(value: string | null | undefined) {
    const normalizedValue = (value ?? '').trim();
    if (!normalizedValue || WORLD_REFERENCE_PATTERN.test(normalizedValue)) {
        return '';
    }
    return normalizedValue;
}

function resolveThumbnailLocation(item: ScreenshotThumbnailItem) {
    const metadataWorld = item.metadata?.world || {};
    return (
        firstText(metadataWorld.instanceId, metadataWorld.id, item.worldId) ||
        ''
    );
}

function resolveDirectThumbnailTitle(
    item: ScreenshotThumbnailItem,
    worldNameHint = ''
) {
    const metadataWorld = item.metadata?.world || {};
    return firstText(
        normalizeThumbnailWorldName(worldNameHint),
        normalizeThumbnailWorldName(item.worldName),
        normalizeThumbnailWorldName(metadataWorld.name)
    );
}

function buildThumbnailLocationEntry(
    item: ScreenshotThumbnailItem
): LocationMetadataEntry | null {
    const directTitle = resolveDirectThumbnailTitle(item);
    if (directTitle) {
        return null;
    }

    const currentLocation = resolveThumbnailLocation(item);
    if (!currentLocation) {
        return null;
    }

    const metadataWorld = item.metadata?.world || {};
    const parsedLocation = parseLocation(currentLocation);
    if (!parsedLocation.worldId) {
        return null;
    }

    return {
        key: item.path,
        locationInfo: parsedLocation,
        currentLocation,
        hint: firstText(item.worldName, metadataWorld.name)
    };
}

export function useScreenshotThumbnailTitleMap(
    items: readonly ScreenshotThumbnailItem[],
    { worldNameHint = '' }: { worldNameHint?: string } = {}
) {
    const entries = useMemo(
        () =>
            items
                .map((item) =>
                    resolveDirectThumbnailTitle(item, worldNameHint)
                        ? null
                        : buildThumbnailLocationEntry(item)
                )
                .filter(Boolean),
        [items, worldNameHint]
    );
    const metadataByKey = useLocationMetadataBatch(entries);

    return useMemo(() => {
        const titleMap = new Map<string, string>();
        for (const item of items) {
            const metadata = metadataByKey.get(item.path);
            titleMap.set(
                item.path,
                firstText(
                    resolveDirectThumbnailTitle(item, worldNameHint),
                    normalizeThumbnailWorldName(metadata?.worldName),
                    normalizeThumbnailWorldName(metadata?.worldNameHint),
                    item.fileName
                ) || item.fileName
            );
        }
        return titleMap;
    }, [items, metadataByKey, worldNameHint]);
}

export function ScreenshotThumbnailCard({
    compact = false,
    fadeIn = true,
    external = false,
    item,
    onOpen,
    title = '',
    worldNameHint = '',
    hideWorldTitle = false,
    linkWorld = false,
    selectable = false,
    selected = false,
    selectionActive = false,
    selectLabel = '',
    onToggleSelect,
    favorite = false,
    favoriteLabel = '',
    onToggleFavorite
}: {
    compact?: boolean;
    fadeIn?: boolean;
    external?: boolean;
    item: ScreenshotThumbnailItem;
    onOpen: (path: string) => void;
    title?: string;
    worldNameHint?: string;
    hideWorldTitle?: boolean;
    linkWorld?: boolean;
    selectable?: boolean;
    selected?: boolean;
    selectionActive?: boolean;
    selectLabel?: string;
    onToggleSelect?: (checked: boolean, shift: boolean) => void;
    favorite?: boolean;
    favoriteLabel?: string;
    onToggleFavorite?: (favorite: boolean) => void;
}) {
    const { i18n, t } = useTranslation();
    const shiftPressedRef = useRef(false);
    const { thumbnailUrl, loadState } = useScreenshotThumbnailUrl(
        item.path,
        `${item.modifiedAt}:${item.sizeBytes}`
    );

    const dateLabel = formatScreenshotDateTime(
        resolveScreenshotCapturedTime(item),
        i18n.resolvedLanguage || i18n.language
    );
    const worldTitle =
        (title && title !== item.fileName ? title : '') ||
        resolveDirectThumbnailTitle(item, worldNameHint) ||
        '';
    const cardHeight = compact ? 'h-[156px]' : 'h-[178px]';
    const mediaHeight = compact ? 'h-[94px]' : 'h-[118px]';
    const isSelectionActive = selectable && selectionActive;
    const linkedWorldId =
        linkWorld && worldTitle && !isSelectionActive
            ? parseLocation(resolveThumbnailLocation(item)).worldId
            : '';

    return (
        <div className="group/tile relative min-w-0">
            <TileShell
                selected={selected}
                className={cn(
                    'w-full flex-col items-stretch justify-start p-0 text-left has-data-[icon=inline-start]:pl-0',
                    cardHeight
                )}
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        onClick={(event) => {
                            if (isSelectionActive) {
                                onToggleSelect?.(!selected, event.shiftKey);
                                return;
                            }
                            onOpen(item.path);
                        }}
                    />
                }
            >
                <div
                    className={cn(
                        'bg-muted relative flex items-center justify-center overflow-hidden',
                        hideWorldTitle ? 'min-h-0 flex-1' : mediaHeight
                    )}
                >
                    {thumbnailUrl ? (
                        <FadeInImage
                            src={thumbnailUrl}
                            fade={fadeIn}
                            alt={item.fileName}
                            className="size-full object-cover"
                            loading="lazy"
                            fallback={
                                <div className="text-muted-foreground flex flex-col items-center gap-1 text-xs">
                                    <ImageIcon />
                                    <span>
                                        {t(
                                            'dialog.screenshot_metadata.thumbnail_failed'
                                        )}
                                    </span>
                                </div>
                            }
                        />
                    ) : loadState === 'error' ? (
                        <div className="text-muted-foreground flex flex-col items-center gap-1 text-xs">
                            <ImageIcon />
                            <span>
                                {t(
                                    'dialog.screenshot_metadata.thumbnail_failed'
                                )}
                            </span>
                        </div>
                    ) : (
                        <>
                            <Skeleton className="size-full rounded-none" />
                            <div className="absolute inset-0 flex items-center justify-center">
                                <Spinner />
                            </div>
                        </>
                    )}
                    {external ? (
                        <span className="absolute right-2 bottom-2 rounded bg-black/70 px-1.5 py-0.5 text-xs text-white">
                            {t(
                                'dialog.screenshot_metadata.external_directories.badge'
                            )}
                        </span>
                    ) : null}
                    {hideWorldTitle ? (
                        <span
                            className="absolute inset-x-0 bottom-0 truncate bg-linear-to-t from-black/70 to-transparent px-2 pt-5 pb-1.5 text-xs font-medium text-white/90 tabular-nums"
                            title={item.fileName}
                        >
                            {dateLabel}
                        </span>
                    ) : null}
                </div>
                {hideWorldTitle ? null : (
                    <div className="flex min-h-0 flex-1 flex-col gap-1 p-2">
                        {worldTitle ? (
                            <div
                                className={cn(
                                    'truncate text-sm font-medium',
                                    linkedWorldId && 'invisible'
                                )}
                                title={item.fileName}
                            >
                                {worldTitle}
                            </div>
                        ) : null}
                        <div
                            className={cn(
                                'flex items-center gap-1',
                                worldTitle
                                    ? 'text-muted-foreground text-xs'
                                    : 'text-sm font-medium'
                            )}
                            title={item.fileName}
                        >
                            <CameraIcon data-icon="inline-start" />
                            <span className="truncate">{dateLabel}</span>
                        </div>
                    </div>
                )}
            </TileShell>
            {linkedWorldId ? (
                <Button
                    type="button"
                    variant="ghost"
                    className={cn(
                        'text-foreground/85 hover:text-foreground absolute left-[9px] h-5 max-w-[calc(100%-18px)] justify-start rounded-sm p-0 text-sm hover:bg-transparent',
                        compact ? 'top-[109px]' : 'top-[133px]'
                    )}
                    title={item.fileName}
                    onClick={() =>
                        openWorldDialog({
                            worldId: linkedWorldId,
                            title: worldTitle
                        })
                    }
                >
                    <span className="truncate">{worldTitle}</span>
                </Button>
            ) : null}
            {selectable ? (
                <span
                    role="presentation"
                    className={cn(
                        TILE_SELECT_TOGGLE,
                        (selected || isSelectionActive) &&
                            TILE_SELECT_TOGGLE_VISIBLE
                    )}
                    onClickCapture={(event) => {
                        shiftPressedRef.current = event.shiftKey;
                    }}
                >
                    <Checkbox
                        className={TILE_SELECT_BOX}
                        aria-label={selectLabel}
                        checked={selected}
                        onCheckedChange={(checked) =>
                            onToggleSelect?.(
                                Boolean(checked),
                                shiftPressedRef.current
                            )
                        }
                    />
                </span>
            ) : null}
            {onToggleFavorite && !isSelectionActive ? (
                <HintTooltip label={favoriteLabel}>
                    <Button
                        type="button"
                        variant="secondary"
                        size="icon-xs"
                        aria-pressed={favorite}
                        className={cn(
                            TILE_FAVORITE_TOGGLE,
                            'bg-background/85 shadow-sm',
                            favorite && TILE_SELECT_TOGGLE_VISIBLE
                        )}
                        onClick={() => onToggleFavorite(!favorite)}
                    >
                        <StarIcon
                            className={cn(
                                favorite && 'fill-current text-amber-400'
                            )}
                        />
                    </Button>
                </HintTooltip>
            ) : null}
        </div>
    );
}
