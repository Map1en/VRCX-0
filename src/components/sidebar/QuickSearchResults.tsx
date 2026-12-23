import {
    GlobeIcon,
    PersonStandingIcon,
    UserIcon,
    UsersRoundIcon
} from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { FadeInImage } from '@/components/media/FadeInImage';
import { cn } from '@/lib/utils';
import { CommandGroup, CommandItem } from '@/ui/shadcn/command';

import type { QuickSearchEntityType, QuickSearchResult } from './quickSearch';

function entityTypeLabel(type: QuickSearchEntityType) {
    switch (type) {
        case 'friend':
            return 'User';
        case 'avatar':
            return 'Avatar';
        case 'world':
            return 'World';
        case 'group':
            return 'Group';
        default:
            return 'Result';
    }
}

function ResultRow({
    item,
    onSelect
}: {
    item: QuickSearchResult;
    onSelect: (item: QuickSearchResult) => void;
}) {
    const { t } = useTranslation();
    const Icon =
        item.type === 'friend'
            ? UserIcon
            : item.type === 'avatar'
              ? PersonStandingIcon
              : item.type === 'world'
                ? GlobeIcon
                : UsersRoundIcon;
    const isFriend = item.type === 'friend';
    const showNotes = item.source === 'notes' || item.matchedField !== 'name';
    const placeholder = (
        <span className="flex size-6 shrink-0 items-center justify-center">
            <Icon className="size-4" />
        </span>
    );

    return (
        <CommandItem
            value={[item.name, item.memo, item.note, item.id]
                .filter(Boolean)
                .join(' ')}
            className="gap-3"
            onSelect={() => onSelect(item)}
        >
            {item.imageUrl ? (
                <FadeInImage
                    src={item.imageUrl}
                    alt=""
                    className={cn(
                        'size-6 shrink-0 object-cover',
                        isFriend ? 'rounded-full' : 'rounded'
                    )}
                    loading="lazy"
                    fallback={placeholder}
                />
            ) : (
                placeholder
            )}
            {isFriend ? (
                <div className="flex min-w-0 flex-1 flex-col">
                    <span
                        className="truncate"
                        style={
                            item.userColour
                                ? { color: item.userColour }
                                : undefined
                        }
                    >
                        {item.name || entityTypeLabel(item.type)}
                    </span>
                    {showNotes && item.memo ? (
                        <span className="text-muted-foreground truncate text-xs">
                            {t('dialog.user.info.memo')}: {item.memo}
                        </span>
                    ) : null}
                    {showNotes && item.note ? (
                        <span className="text-muted-foreground truncate text-xs">
                            {t('dialog.user.info.note')}: {item.note}
                        </span>
                    ) : null}
                </div>
            ) : (
                <span className="min-w-0 flex-1 truncate">
                    {item.name || entityTypeLabel(item.type)}
                </span>
            )}
        </CommandItem>
    );
}

export function ResultGroup({
    title,
    items,
    onSelect
}: {
    title: string;
    items: readonly QuickSearchResult[];
    onSelect: (item: QuickSearchResult) => void;
}) {
    if (!items.length) {
        return null;
    }
    return (
        <CommandGroup heading={title}>
            {items.map((item) => (
                <ResultRow
                    key={`${item.type}:${item.source}:${item.id}`}
                    item={item}
                    onSelect={onSelect}
                />
            ))}
        </CommandGroup>
    );
}
