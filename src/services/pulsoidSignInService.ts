import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { commands } from '@/platform/tauri/bindings';
import { openExternalLink } from '@/services/entityMediaService';
import i18n from '@/services/i18nService';
import { toast } from '@/services/toastService';
import { useChatboxStore } from '@/state/chatboxStore';

function failSignIn(key: string) {
    toast.add({ type: 'error', title: i18n.t(key) });
}

export async function signInWithPulsoid(): Promise<void> {
    const store = useChatboxStore.getState();
    if (store.pulsoidSignIn) {
        return;
    }
    store.setPulsoidSignIn({ verificationUrl: null });
    try {
        const start = await commands.appHeartRatePulsoidSignInStart();
        if (start.status === 'cancelled') {
            return;
        }
        if (start.status === 'failed') {
            throw new Error(start.reason);
        }
        useChatboxStore
            .getState()
            .setPulsoidSignIn({ verificationUrl: start.verificationUrl });
        void openExternalLink(start.verificationUrl);
        const outcome = await commands.appHeartRatePulsoidSignInWait(
            start.attemptId
        );
        switch (outcome.status) {
            case 'authorized':
                useChatboxStore
                    .getState()
                    .setHeartRate(await commands.appHeartRateStatusGet());
                return;
            case 'cancelled':
                return;
            case 'denied':
                failSignIn(
                    'view.tools.chatbox.heart_rate.pulsoid_sign_in_denied'
                );
                return;
            case 'expired':
                failSignIn(
                    'view.tools.chatbox.heart_rate.pulsoid_sign_in_expired'
                );
                return;
            default:
                failSignIn(
                    'view.tools.chatbox.heart_rate.pulsoid_sign_in_failed'
                );
        }
    } catch (failure: unknown) {
        toast.add({
            type: 'error',
            title: userFacingErrorMessage(
                failure,
                i18n.t('view.tools.chatbox.heart_rate.pulsoid_sign_in_failed')
            )
        });
    } finally {
        useChatboxStore.getState().setPulsoidSignIn(null);
    }
}

export function cancelPulsoidSignIn(): void {
    void commands.appHeartRatePulsoidSignInCancel();
}

export async function signOutOfPulsoid(): Promise<void> {
    try {
        useChatboxStore
            .getState()
            .setHeartRate(await commands.appHeartRatePulsoidSignOut());
    } catch {
        failSignIn('view.tools.chatbox.heart_rate.save_failed');
    }
}
