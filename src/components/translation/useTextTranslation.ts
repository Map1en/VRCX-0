import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';

import {
    readTranslation,
    setTranslationShowOriginal,
    type TranslationCacheKey,
    translationCacheKey,
    writeTranslation
} from '@/repositories/translationCache';
import {
    getDefaultTranslationModel,
    getTranslationConfig,
    translateTextDetailed
} from '@/services/translationService';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import type { TranslationErrorKind, TranslationViewMode } from './types';
import type { TranslationStatus } from './types';

export interface TranslatedEntry {
    text: string;
    detectedSourceLang: string | null;
}

const persistenceKeys = {
    friend: 'translationPersistFriends',
    nonFriend: 'translationPersistNonFriends',
    world: 'translationPersistWorlds'
} as const;

export type TranslationScope = keyof typeof persistenceKeys;

interface UseTextTranslationArgs {
    source: string;
    entityId: string;
    scope?: TranslationScope;
    cache?: Map<string, TranslatedEntry>;
}

export interface UseTextTranslationResult {
    status: TranslationStatus;
    mode: TranslationViewMode;
    visibleText: string;
    isTranslated: boolean;
    detectedLang: string | null;
    targetLang: string;
    canTranslate: boolean;
    isStale: boolean;
    errorKind: TranslationErrorKind | null;
    translate: () => Promise<void>;
    showOriginal: () => void;
    showTranslation: () => void;
    retranslate: () => Promise<void>;
}

const MIN_TRANSLATABLE_LENGTH = 2;
const NON_SYMBOL_PATTERN = /[\p{L}\p{N}]/u;

function computeCanTranslate(source: string): boolean {
    const trimmed = source.trim();
    if (trimmed.length < MIN_TRANSLATABLE_LENGTH) {
        return false;
    }
    return NON_SYMBOL_PATTERN.test(trimmed);
}

function classifyError(error: unknown): TranslationErrorKind {
    const message =
        error instanceof Error ? error.message : String(error ?? '');
    const lower = message.toLowerCase();
    if (
        lower.includes('disabled') ||
        lower.includes('unsupported') ||
        lower.includes('missing') ||
        lower.includes('key configured')
    ) {
        return 'unsupported';
    }
    if (
        lower.includes('network') ||
        lower.includes('fetch') ||
        lower.includes('failed to fetch')
    ) {
        return 'network';
    }
    return 'generic';
}

export function useTextTranslation({
    source,
    entityId,
    scope,
    cache: sharedCache
}: UseTextTranslationArgs): UseTextTranslationResult {
    const settings = usePreferencesStore(
        useShallow((state) => {
            if (!scope) return null;
            const llm = state.translationAPIType === 'openai';
            return {
                enabled: state.translationAPI,
                persist:
                    state.translationPersistence &&
                    state[persistenceKeys[scope]],
                language: state.bioLanguage,
                provider: state.translationAPIType,
                endpoint: llm ? state.translationEndpointId : '',
                model: llm ? state.translationAPIModel : '',
                prompt: llm ? state.translationAPIPrompt : '',
                reasoning: llm ? state.translationAPIReasoningEffort : ''
            };
        })
    );
    const owner = useRuntimeStore((state) => scope && state.auth.currentUserId);
    const endpoint = useRuntimeStore(
        (state) => scope && state.auth.currentUserEndpoint
    );
    const [ownCache] = useState(() => new Map<string, TranslatedEntry>());
    const cache = sharedCache ?? ownCache;
    const cacheKey = JSON.stringify([
        endpoint,
        owner,
        entityId,
        source,
        settings
    ]);
    const restore = useRef<Promise<TranslationCacheKey | null> | null>(null);
    const generation = useRef(0);
    const [mode, setMode] = useState<TranslationViewMode>('original');
    const [status, setStatus] = useState<TranslationStatus>('idle');
    const [errorKind, setErrorKind] = useState<TranslationErrorKind | null>(
        null
    );
    const [fallbackLang, setTargetLang] = useState('');
    const targetLang = settings?.language ?? fallbackLang;
    const canTranslate = useMemo(
        () => settings?.enabled !== false && computeCanTranslate(source),
        [source, settings]
    );

    useEffect(() => {
        if (!sharedCache) ownCache.clear();
        setMode('original');
        setStatus('idle');
        setErrorKind(null);
        const current = generation.current;
        if (
            settings?.enabled &&
            settings?.persist &&
            owner &&
            entityId &&
            owner !== entityId
        ) {
            const load = async () => {
                const model =
                    settings.provider === 'openai' &&
                    (!settings.model || !settings.endpoint)
                        ? await getDefaultTranslationModel()
                        : null;
                const key = await translationCacheKey(
                    [endpoint ?? '', owner, entityId],
                    JSON.stringify([source, settings, model])
                );
                if (current !== generation.current) return null;
                const saved = await readTranslation(key).catch((error) => {
                    console.warn('Failed to read a cached translation:', error);
                    return null;
                });
                if (canTranslate && saved && current === generation.current) {
                    cache.set(cacheKey, saved);
                    setMode(saved.showOriginal ? 'original' : 'translation');
                    setStatus('translated');
                }
                return key;
            };
            restore.current = load().catch((error) => {
                console.warn('Translation cache unavailable:', error);
                return null;
            });
        }
        return () => {
            generation.current = current + 1;
            restore.current = null;
        };
    }, [
        cacheKey,
        cache,
        ownCache,
        sharedCache,
        settings,
        canTranslate,
        owner,
        endpoint,
        entityId,
        source
    ]);

    useEffect(() => {
        if (scope) return;
        let cancelled = false;
        getTranslationConfig()
            .then((config) => {
                if (!cancelled) {
                    setTargetLang(config.bioLanguage);
                }
            })
            .catch(() => {
                // Target language stays unresolved; the translate call re-reads config anyway.
            });
        return () => {
            cancelled = true;
        };
    }, [entityId, scope]);

    const cachedEntry = cache.get(cacheKey);
    const isTranslated = mode === 'translation' && Boolean(cachedEntry);
    const visibleText = isTranslated ? cachedEntry!.text : source;
    const detectedLang = isTranslated ? cachedEntry!.detectedSourceLang : null;
    const isStale = !cachedEntry && cache.size > 0;

    const selectMode = useCallback((next: TranslationViewMode) => {
        setMode(next);
        // Preserve click order even when the initial cache write is still pending.
        if (restore.current) {
            restore.current = restore.current.then(async (key) => {
                if (key) {
                    await setTranslationShowOriginal(
                        key,
                        next === 'original'
                    ).catch((error) => {
                        console.warn('Failed to save translation view:', error);
                    });
                }
                return key;
            });
        }
    }, []);

    const runTranslation = useCallback(
        async (force = false) => {
            if (!canTranslate) {
                return;
            }
            const current = generation.current;
            setStatus('loading');
            setErrorKind(null);
            try {
                const key = restore.current && (await restore.current);
                if (current !== generation.current) return;
                if (!force && cache.has(cacheKey)) {
                    selectMode('translation');
                    setStatus('translated');
                    return;
                }
                const language =
                    settings?.language ??
                    (await getTranslationConfig()).bioLanguage;
                if (current !== generation.current) return;
                setTargetLang(language);
                const result = await translateTextDetailed(source, language);
                if (current !== generation.current) return;
                if (!result.text) {
                    throw new Error('No translation returned.');
                }
                cache.set(cacheKey, result);
                setMode('translation');
                setStatus('translated');
                if (key) {
                    restore.current = writeTranslation(key, result)
                        .then(() => key)
                        .catch((error) => {
                            console.warn(
                                'Failed to cache a translation:',
                                error
                            );
                            return null;
                        });
                    await restore.current;
                }
            } catch (error) {
                if (current !== generation.current) return;
                setErrorKind(classifyError(error));
                setStatus('error');
            }
        },
        [cache, cacheKey, canTranslate, settings, source, selectMode]
    );

    const translate = useCallback(async () => {
        if (!canTranslate || status === 'loading') {
            return;
        }
        if (cache.has(cacheKey)) {
            selectMode('translation');
            setStatus('translated');
            setErrorKind(null);
            return;
        }
        await runTranslation();
    }, [cache, cacheKey, canTranslate, runTranslation, selectMode, status]);

    const retranslate = useCallback(async () => {
        if (!canTranslate || status === 'loading') {
            return;
        }
        cache.delete(cacheKey);
        await runTranslation(true);
    }, [cache, cacheKey, canTranslate, runTranslation, status]);

    const showOriginal = useCallback(() => {
        selectMode('original');
    }, [selectMode]);

    const showTranslation = useCallback(() => {
        void translate();
    }, [translate]);

    return {
        status,
        mode,
        visibleText,
        isTranslated,
        detectedLang,
        targetLang,
        canTranslate,
        isStale,
        errorKind,
        translate,
        showOriginal,
        showTranslation,
        retranslate
    };
}
