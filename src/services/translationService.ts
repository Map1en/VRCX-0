import {
    commands,
    type TranslationOverrides,
    type TranslationResult
} from '@/platform/tauri/bindings';
import configRepository from '@/repositories/configRepository';
import { deleteTranslations } from '@/repositories/translationCache';
import {
    normalizeTranslationApiType,
    type TranslationApiType,
    usePreferencesStore
} from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';

type TranslationConfig = {
    enabled: boolean;
    bioLanguage: string;
    type: TranslationApiType;
};

export function discardDescriptionTranslations(ids: string[]) {
    const { currentUserEndpoint, currentUserId } =
        useRuntimeStore.getState().auth;
    if (!currentUserId) return;
    return deleteTranslations(currentUserEndpoint, currentUserId, ids).catch(
        (error) => {
            console.warn('Failed to remove cached translations:', error);
        }
    );
}

export function discardUnfriendedTranslations(ids: string[]) {
    const prefs = usePreferencesStore.getState();
    if (
        prefs.translationPersistFriends &&
        !prefs.translationPersistNonFriends
    ) {
        return discardDescriptionTranslations(ids);
    }
}

export async function getTranslationConfig(): Promise<TranslationConfig> {
    const [enabled, bioLanguage, type] = await Promise.all([
        configRepository.getBool('translationAPI', false),
        configRepository.getString('bioLanguage', 'en'),
        configRepository.getString('translationAPIType', 'google')
    ]);

    return {
        enabled: Boolean(enabled),
        bioLanguage: String(bioLanguage || 'en'),
        type: normalizeTranslationApiType(type)
    };
}

export type TranslationDetailedResult = {
    text: string;
    detectedSourceLang: string | null;
};

export async function getDefaultTranslationModel() {
    const { lastSelection } = await commands.appAssistantRuntimeStatus();
    return [lastSelection.endpointId, lastSelection.model];
}

export async function translateTextDetailed(
    text: string,
    targetLanguage: string = '',
    overrides: TranslationOverrides | null = null
): Promise<TranslationDetailedResult> {
    const result: TranslationResult = await commands.appTranslationTranslate({
        text,
        targetLanguage: targetLanguage || null,
        overrides
    });
    return {
        text: result.text,
        detectedSourceLang: result.detectedSourceLanguage
    };
}
