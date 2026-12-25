import type { Dispatch, MutableRefObject, SetStateAction } from 'react';
import { useTranslation } from 'react-i18next';

import {
    readWorldCacheInfo,
    resolveWorldAssetBundleArgs
} from '@/lib/worldAssetBundle';
import { commands } from '@/platform/tauri/bindings';
import memoPersistenceRepository from '@/repositories/memoPersistenceRepository';
import worldProfileRepository from '@/repositories/worldProfileRepository';
import { copyTextToClipboard } from '@/services/clipboardService';
import currentUserProfileService from '@/services/currentUserProfileService';
import { tryOpenLaunchLocation } from '@/services/directAccessService';
import { persistFavoriteWorldDetails } from '@/services/favoriteWorldCacheService';
import { openFolderAndSelectItem } from '@/services/shellIntegrationService';
import { toast } from '@/services/toastService';
import { mergeCurrentUserPresenceFields } from '@/shared/utils/currentUserPresence';
import { normalizeString } from '@/shared/utils/string';
import { useRuntimeStore } from '@/state/runtimeStore';
import { useVrchatConfigStore } from '@/state/vrchatConfigStore';

import type { WorldWorldSideData } from './useWorldDialogData';
import type { useWorldDialogRuntimeState } from './useWorldDialogRuntimeState';
import type { WorldActionStatus } from './worldDialogTypes';

type WorldRecord = ReturnType<typeof worldProfileRepository.normalize>;
type RuntimeState = ReturnType<typeof useWorldDialogRuntimeState>;

interface UseWorldActionsInput {
    world: WorldRecord | null;
    setWorld: Dispatch<SetStateAction<WorldRecord | null>>;
    currentEndpoint: string;
    currentUserId: string | null;
    profileWorldId: string;
    normalizedWorldId: string;
    isInstanceLocation: boolean;
    worldDialogShortName: string;
    isHomeWorld: boolean;
    canUpdateHome: boolean;
    actionStatusRef: MutableRefObject<WorldActionStatus>;
    setActionStatus: Dispatch<SetStateAction<WorldActionStatus>>;
    activeWorldTargetRef: MutableRefObject<{
        worldId: string;
        endpoint: string;
    }>;
    memoRevisionRef: MutableRefObject<number>;
    memo: string;
    setMemo: Dispatch<SetStateAction<string>>;
    worldSideData: WorldWorldSideData;
    setWorldSideData: Dispatch<SetStateAction<WorldWorldSideData>>;
    isCurrentWorldTarget: (worldId: string, endpoint: string) => boolean;
    confirm: RuntimeState['confirm'];
    prompt: RuntimeState['prompt'];
    setAuthBootstrap: RuntimeState['setAuthBootstrap'];
}

export function useWorldActions({
    world,
    setWorld,
    currentEndpoint,
    currentUserId,
    profileWorldId,
    normalizedWorldId,
    isInstanceLocation,
    worldDialogShortName,
    isHomeWorld,
    canUpdateHome,
    actionStatusRef,
    setActionStatus,
    activeWorldTargetRef,
    memoRevisionRef,
    memo,
    setMemo,
    worldSideData,
    setWorldSideData,
    isCurrentWorldTarget,
    confirm,
    prompt,
    setAuthBootstrap
}: UseWorldActionsInput) {
    const { t } = useTranslation();
    const sdkUnityVersion = useVrchatConfigStore((state) =>
        String(state.snapshot?.sdkUnityVersion || '')
    );

    async function copyUnavailableWorldId() {
        if (!profileWorldId) {
            return;
        }
        await copyTextToClipboard(profileWorldId, {
            successMessage: t('message.world.id_copied')
        });
    }

    async function refreshWorldProfile() {
        if (!world || actionStatusRef.current !== 'idle') {
            return;
        }

        const targetWorldId = profileWorldId;
        const targetEndpoint = currentEndpoint;
        actionStatusRef.current = 'refresh';
        setActionStatus('refresh');
        try {
            const nextWorld = await worldProfileRepository.getWorldProfile({
                worldId: targetWorldId,
                force: true
            });
            if (!isCurrentWorldTarget(targetWorldId, targetEndpoint)) {
                return;
            }
            persistFavoriteWorldDetails(nextWorld);
            setWorld(nextWorld);
            toast.add({
                type: 'success',
                title: t('dialog.world.success.world_refreshed')
            });
        } catch (error) {
            if (!isCurrentWorldTarget(targetWorldId, targetEndpoint)) {
                return;
            }
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('dialog.world.toast.failed_to_refresh_world')
            });
        } finally {
            actionStatusRef.current = 'idle';
            setActionStatus('idle');
        }
    }

    async function launchInstance() {
        if (!isInstanceLocation || actionStatusRef.current !== 'idle') {
            return;
        }

        actionStatusRef.current = 'launching';
        setActionStatus('launching');
        try {
            const opened = await tryOpenLaunchLocation(
                normalizedWorldId,
                worldDialogShortName
            );
            if (opened) {
                toast.add({
                    type: 'success',
                    title: t('dialog.world.success.vrchat_launch_request_sent')
                });
                return;
            }
            toast.add({
                type: 'error',
                title: t(
                    'dialog.world.error.unable_to_open_this_instance_in_vrchat'
                )
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'dialog.world.toast.failed_to_launch_vrchat_instance'
                          )
            });
        } finally {
            actionStatusRef.current = 'idle';
            setActionStatus('idle');
        }
    }

    async function updateHomeLocation() {
        if (!world || !canUpdateHome || actionStatusRef.current !== 'idle') {
            return;
        }

        actionStatusRef.current = 'home';
        setActionStatus('home');
        const nextHomeLocation = isHomeWorld ? '' : world.id;
        const result = await confirm({
            title: isHomeWorld
                ? t('dialog.world.modal.reset_home_world')
                : t('dialog.world.modal.make_home_world'),
            description: isHomeWorld
                ? t('dialog.world.action.reset_your_vrchat_home_location')
                : t(
                      'dialog.world.dynamic.set_value_as_your_vrchat_home_world',
                      { value: world.name || world.id }
                  ),
            confirmText: isHomeWorld
                ? t('dialog.world.actions.reset_home')
                : t('dialog.world.actions.make_home'),
            cancelText: t('common.actions.cancel')
        });

        if (!result.ok) {
            actionStatusRef.current = 'idle';
            setActionStatus('idle');
            return;
        }

        try {
            const nextUser = await currentUserProfileService.updateCurrentUser({
                userId: currentUserId || '',
                params: {
                    homeLocation: nextHomeLocation
                }
            });
            if (nextUser?.id) {
                setAuthBootstrap({
                    currentUserId: nextUser.id,
                    currentUserDisplayName:
                        nextUser.displayName ||
                        nextUser.username ||
                        nextUser.id,
                    currentUserSnapshot: mergeCurrentUserPresenceFields(
                        nextUser,
                        useRuntimeStore.getState().auth.currentUserSnapshot
                    )
                });
            }
            toast.add({
                type: 'success',
                title: isHomeWorld
                    ? t('dialog.world.toast.home_world_reset')
                    : t('message.world.home_updated')
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('dialog.world.toast.failed_to_update_home_world')
            });
        } finally {
            actionStatusRef.current = 'idle';
            setActionStatus('idle');
        }
    }

    async function saveMemo(nextValue: string) {
        if (!world) {
            return;
        }
        const targetWorldId = normalizeString(world.id);
        const targetEndpoint = currentEndpoint;
        const revision = memoRevisionRef.current + 1;
        memoRevisionRef.current = revision;
        try {
            const nextEntry = await memoPersistenceRepository.saveWorldMemo({
                worldId: targetWorldId,
                memo: nextValue
            });
            if (
                activeWorldTargetRef.current.worldId !== targetWorldId ||
                activeWorldTargetRef.current.endpoint !== targetEndpoint ||
                memoRevisionRef.current !== revision
            ) {
                return;
            }
            const nextMemo = String(nextEntry.memo || '');
            setMemo(nextMemo);
            toast.add({
                type: 'success',
                title: nextMemo
                    ? t('dialog.world.toast.memo_saved')
                    : t('dialog.world.toast.memo_cleared')
            });
        } catch (error) {
            if (
                activeWorldTargetRef.current.worldId !== targetWorldId ||
                activeWorldTargetRef.current.endpoint !== targetEndpoint ||
                memoRevisionRef.current !== revision
            ) {
                return;
            }
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('dialog.world.toast.failed_to_save_memo')
            });
        }
    }

    async function openWorldCacheFolder() {
        const cachePath = worldSideData.cache.cachePath;
        if (!cachePath) {
            return;
        }
        try {
            await openFolderAndSelectItem(cachePath, true);
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'dialog.world.toast.failed_to_open_world_cache_folder'
                          )
            });
        }
    }

    async function deleteWorldCache() {
        if (!world || actionStatusRef.current !== 'idle') {
            return;
        }
        const targetWorld = world;
        const targetWorldId = targetWorld.id;
        const targetEndpoint = currentEndpoint;
        actionStatusRef.current = 'cache';
        setActionStatus('cache');
        try {
            const args = resolveWorldAssetBundleArgs(
                targetWorld,
                sdkUnityVersion
            );
            if (!args) {
                toast.add({
                    type: 'error',
                    title: t(
                        'dialog.world.error.world_cache_location_unavailable'
                    )
                });
                return;
            }
            await commands.assetBundleDeleteCache(
                args.fileId,
                args.fileVersion,
                args.variant,
                args.variantVersion
            );
            const cache = await readWorldCacheInfo(
                targetWorld,
                sdkUnityVersion
            );
            if (!isCurrentWorldTarget(targetWorldId, targetEndpoint)) {
                return;
            }
            setWorldSideData((current) => ({ ...current, cache }));
            toast.add({
                type: 'success',
                title: t('dialog.world.success.world_cache_deleted')
            });
        } catch (error) {
            if (!isCurrentWorldTarget(targetWorldId, targetEndpoint)) {
                return;
            }
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('dialog.world.toast.failed_to_delete_world_cache')
            });
        } finally {
            if (actionStatusRef.current === 'cache') {
                actionStatusRef.current = 'idle';
                setActionStatus('idle');
            }
        }
    }

    async function editMemo() {
        if (!world) {
            return;
        }
        const result = await prompt({
            title: t('dialog.world.modal.edit_local_memo'),
            description: world.name || world.id,
            inputValue: memo,
            multiline: true,
            confirmText: t('common.actions.save'),
            cancelText: t('common.actions.cancel')
        });

        if (!result.ok) {
            return;
        }

        await saveMemo(String(result.value ?? ''));
    }

    return {
        copyUnavailableWorldId,
        refreshWorldProfile,
        launchInstance,
        updateHomeLocation,
        saveMemo,
        editMemo,
        openWorldCacheFolder,
        deleteWorldCache
    };
}
