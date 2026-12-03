import { UserRoundIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/lib/utils';

export function GroupMemberCount({
    count,
    className
}: {
    count: number;
    className?: string;
}) {
    const { t } = useTranslation();
    const label = t('host.tools_dialogs.group_moderation.member_count', {
        count
    });

    return (
        <span
            className={cn(
                'inline-flex max-w-full min-w-0 items-center gap-1 align-bottom',
                className
            )}
            title={label}
        >
            <UserRoundIcon aria-hidden="true" className="size-3 shrink-0" />
            <span aria-hidden="true" className="truncate tabular-nums">
                {count}
            </span>
            <span className="sr-only">{label}</span>
        </span>
    );
}
