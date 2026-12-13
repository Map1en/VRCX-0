import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { userFacingErrorMessage } from '@/lib/errorDisplay';
import currentUserProfileService from '@/services/currentUserProfileService';
import { toast } from '@/services/toastService';
import { mergeCurrentUserPresenceFields } from '@/shared/utils/currentUserPresence';
import { useRuntimeStore } from '@/state/runtimeStore';

export function useMutualFriendsSharing(currentUserId: string) {
    const { t } = useTranslation();
    const optedOut = useRuntimeStore(
        (state) =>
            state.auth.currentUserSnapshot?.hasSharedConnectionsOptOut === true
    );
    const enablingRef = useRef(false);
    const [isEnabling, setIsEnabling] = useState(false);

    async function enableSharing() {
        if (!currentUserId || enablingRef.current) {
            return;
        }
        const ownerUserId = currentUserId;
        enablingRef.current = true;
        setIsEnabling(true);
        try {
            const nextUser = await currentUserProfileService.updateCurrentUser({
                userId: ownerUserId,
                params: { hasSharedConnectionsOptOut: false }
            });
            const runtime = useRuntimeStore.getState();
            if (runtime.auth.currentUserId !== ownerUserId) {
                return;
            }
            runtime.setAuthBootstrap({
                currentUserId: nextUser.id,
                currentUserDisplayName:
                    nextUser.displayName || nextUser.username || nextUser.id,
                currentUserSnapshot: mergeCurrentUserPresenceFields(
                    nextUser,
                    runtime.auth.currentUserSnapshot
                )
            });
            toast.add({
                type: 'success',
                title: t(
                    'dialog.user.success.shared_connections_setting_updated'
                )
            });
        } catch (error) {
            if (useRuntimeStore.getState().auth.currentUserId !== ownerUserId) {
                return;
            }
            toast.add({
                type: 'error',
                title: userFacingErrorMessage(
                    error,
                    t(
                        'dialog.user.toast.failed_to_update_shared_connections_setting'
                    )
                )
            });
        } finally {
            enablingRef.current = false;
            setIsEnabling(false);
        }
    }

    return { enableSharing, isEnabling, optedOut };
}
