import { EyeOffIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { EmptyState as AppEmptyState } from '@/components/layout/PageScaffold';
import { Button } from '@/ui/shadcn/button';

export function MutualFriendsSharingOffState({
    isEnabling,
    onEnableSharing
}: {
    isEnabling: boolean;
    onEnableSharing: () => void;
}) {
    const { t } = useTranslation();

    return (
        <AppEmptyState
            icon={EyeOffIcon}
            title={t('empty_state.mutual_friends_sharing_off_title')}
            description={t(
                'empty_state.mutual_friends_sharing_off_description'
            )}
            contentClassName="max-w-md"
        >
            <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={isEnabling}
                onClick={onEnableSharing}
            >
                {t('empty_state.turn_on_mutual_friends_sharing')}
            </Button>
        </AppEmptyState>
    );
}
