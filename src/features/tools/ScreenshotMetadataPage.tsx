import { FolderPlusIcon, UsersRoundIcon } from 'lucide-react';
import {
    useCallback,
    useEffect,
    useEffectEvent,
    useMemo,
    useRef,
    useState
} from 'react';
import { useTranslation } from 'react-i18next';
import { useSearchParams } from 'react-router';

import { FileDropOverlay } from '@/components/file-drop/FileDropOverlay';
import { useFileDropTarget } from '@/components/file-drop/useFileDropTarget';
import {
    hasCommandModifier,
    hasOpenDialogOutside,
    isImeComposing,
    isKeyboardControlTarget
} from '@/components/keyboard/keyboardShortcutGuards';
import { PageScaffold } from '@/components/layout/PageScaffold';
import { ToolPageHeader } from '@/components/layout/ToolPageHeader';
import { FullscreenImageViewer } from '@/components/media/FullscreenImageViewer';
import { preloadImages } from '@/components/media/imageDecodeCache';
import { getRememberedScreenshotThumbnailUrl } from '@/components/media/screenshotThumbnailUrlCache';
import {
    STORAGE_KEYS,
    readStoredText,
    writeStoredText
} from '@/lib/browserStorage';
import { convertFileSrc } from '@/platform/tauri/assets';
import {
    commands,
    type ScreenshotExternalDirectory,
    type ScreenshotFacet,
    type ScreenshotImageExport,
    type ScreenshotLibraryImage
} from '@/platform/tauri/bindings';
import mediaFileRepository from '@/repositories/mediaFileRepository';
import vrchatMediaRepository from '@/repositories/vrchatMediaRepository';
import { copyTextToClipboard } from '@/services/clipboardService';
import { openFolderAndSelectItem } from '@/services/shellIntegrationService';
import { toast } from '@/services/toastService';
import { withUploadTimeout } from '@/shared/utils/imageUpload';
import { useAssistantChatStore } from '@/state/assistantChatStore';
import { useModalStore } from '@/state/modalStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Badge } from '@/ui/shadcn/badge';
import { Button } from '@/ui/shadcn/button';

import { ScreenshotBackfillDialog } from './components/ScreenshotBackfillDialog';
import { ScreenshotContextMenuContent } from './components/ScreenshotContextMenuContent';
import { ScreenshotDetailViewer } from './components/ScreenshotDetailViewer';
import { ScreenshotExternalDirectoriesDialog } from './components/ScreenshotExternalDirectoriesDialog';
import {
    ScreenshotGalleryView,
    type ScreenshotAlbumKind
} from './components/ScreenshotGalleryView';
import {
    ScreenshotSearchControls,
    ScreenshotSearchResultBar
} from './components/ScreenshotMetadataSections';
import { ScreenshotSearchResultsView } from './components/ScreenshotSearchResultsView';
import { ScreenshotPrintDialog } from './screenshot-share/ScreenshotPrintDialog';
import { copyScreenshotPrint } from './screenshot-share/screenshotPrintService';
import { ScreenshotShareDialog } from './screenshot-share/ScreenshotShareDialog';
import { ScreenshotShareTargetsDialog } from './screenshot-share/ScreenshotShareTargetsDialog';
import {
    activeScreenshotExternalDirectories,
    screenshotExternalDirectoryForPath
} from './screenshotExternalDirectories';
import {
    exportScreenshotImage,
    screenshotLongEdge
} from './screenshotImageExport';
import {
    EMPTY_SCREENSHOT_SEARCH,
    hasScreenshotSearch,
    isScreenshotVirtualFolder,
    libraryImageSearchRow,
    normalizeScreenshotMetadata,
    parseScreenshotFilterParam,
    resolvePathAfterScreenshotDelete,
    SCREENSHOT_FAVORITES_FOLDER,
    SCREENSHOT_PEOPLE_FOLDER,
    screenshotFilterFromScope,
    screenshotScopeFromFilter,
    type ScreenshotSearchScope
} from './screenshotMetadataValues';
import { useScreenshotBrowseImages } from './useScreenshotBrowseImages';
import { useScreenshotBrowseSelection } from './useScreenshotBrowseSelection';
import { useScreenshotBulkDelete } from './useScreenshotBulkDelete';
import { useScreenshotFavorites } from './useScreenshotFavorites';
import { useScreenshotGalleryController } from './useScreenshotGalleryController';
import { useScreenshotMetadataNavigation } from './useScreenshotMetadataNavigation';
import { useScreenshotMetadataSearch } from './useScreenshotMetadataSearch';
import { useScreenshotPeopleSections } from './useScreenshotPeopleSections';
import { useScreenshotSearchFacets } from './useScreenshotSearchFacets';
import { useScreenshotZipExport } from './useScreenshotZipExport';

const DETAILS_VISIBLE_STORAGE_KEY = STORAGE_KEYS.screenshotDetailsVisible;

function readDetailsVisible() {
    return readStoredText(DETAILS_VISIBLE_STORAGE_KEY) !== 'false';
}

function writeDetailsVisible(visible: boolean) {
    writeStoredText(DETAILS_VISIBLE_STORAGE_KEY, String(visible));
}

function hasTextSelection() {
    return Boolean(window.getSelection()?.toString());
}

function recordFromUnknown(value: unknown): Record<string, unknown> {
    return value && typeof value === 'object' && !Array.isArray(value)
        ? Object.fromEntries(Object.entries(value))
        : {};
}

export function ScreenshotMetadataPage() {
    const [searchParams, setSearchParams] = useSearchParams();
    const { i18n, t } = useTranslation();
    const confirm = useModalStore((state) => state.confirm);
    const screenshotCacheStatus = useRuntimeStore(
        (state) => state.hostCapabilities.screenshotCache
    );
    const screenshotCacheAvailable =
        screenshotCacheStatus?.state === 'available';
    const currentUserSnapshot = useRuntimeStore(
        (state) => state.auth.currentUserSnapshot
    );
    const isVrcPlusSupporter = Boolean(
        currentUserSnapshot?.$isVRCPlus ||
        currentUserSnapshot?.tags?.includes?.('system_supporter') ||
        globalThis.$debug?.debugVrcPlus
    );
    const imageVersionsRef = useRef(new Map<string, number>());
    const metadataRequestRef = useRef(0);
    const searchRequestRef = useRef(0);
    const routePath = searchParams.get('path') || '';
    const routeFolder = searchParams.get('folder') || '';
    const isGalleryMode = !routePath;
    const routeFilter = searchParams.get('filter') || '';
    const {
        removeSearchPaths,
        resetSearchResults,
        searchDraft,
        searchLayout,
        searchNavigationPaths,
        searchRows,
        searchScope,
        searchSort,
        searchViewMode,
        selectedPath,
        setSearchDraft,
        setSearchLayout,
        setSearchResults,
        setSearchScope,
        setSearchViewMode,
        setSelectedPath,
        sortedSearchImages,
        sortedSearchRows,
        toggleSearchSort,
        withoutPeopleCount
    } = useScreenshotMetadataSearch();
    const searchKey = JSON.stringify(searchScope);
    const showSearchResults = searchViewMode === 'results';
    const [metadata, setMetadata] = useState<ReturnType<
        typeof normalizeScreenshotMetadata
    > | null>(null);
    const [metadataError, setMetadataError] = useState('');
    const [imageUrl, setImageUrl] = useState('');
    const [printPaths, setPrintPaths] = useState<string[] | null>(null);
    const [openDialog, setOpenDialog] = useState<
        'backfill' | 'externalDirectories' | 'shareTargets' | null
    >(null);
    const [shareDialog, setShareDialog] = useState<{
        paths: string[];
        targetId: string;
    } | null>(null);
    const [isMetadataLoading, setIsMetadataLoading] = useState(false);
    const [isSearchLoading, setIsSearchLoading] = useState(false);
    const [isDeletingMetadata, setIsDeletingMetadata] = useState(false);
    const [isDeletingFile, setIsDeletingFile] = useState(false);
    const [isUploadingScreenshot, setIsUploadingScreenshot] = useState(false);
    const [isDetailsVisible, setIsDetailsVisible] =
        useState(readDetailsVisible);
    const [galleryRevealPath, setGalleryRevealPath] = useState('');
    const [isFullscreenOpen, setIsFullscreenOpen] = useState(false);
    const dateLocale = i18n.resolvedLanguage || i18n.language;
    const {
        folderTree,
        galleryImagesError,
        galleryScanError,
        galleryTreeError,
        isGalleryTreeLoading,
        openGalleryRoute,
        refreshGallery,
        refreshGalleryTree,
        removeGalleryImages,
        scanStatus,
        selectedGalleryFolder,
        selectedGalleryScrollTop,
        selectGalleryFolder,
        shouldShowGalleryImagesLoading,
        updateGalleryScrollPosition,
        visibleGalleryImages
    } = useScreenshotGalleryController({
        isGalleryMode,
        routeFolder,
        screenshotCacheStatus,
        setSearchParams
    });
    const {
        favoriteImages,
        favoritePaths,
        forgetFavoritePaths,
        forgetMissingFavorites,
        isLoading: isFavoritesLoading,
        missingCount: favoritesMissingCount,
        reloadFavorites,
        setFavorite
    } = useScreenshotFavorites(screenshotCacheAvailable);
    const lastScanAt = scanStatus?.lastScanAt;
    const [directoryRevision, setDirectoryRevision] = useState(0);
    const [externalDirectories, setExternalDirectories] = useState<
        ScreenshotExternalDirectory[]
    >([]);
    const directoryRequest = useRef(0);
    const reloadExternalDirectories = useCallback(async () => {
        const request = ++directoryRequest.current;
        const directories =
            await commands.appGetScreenshotExternalDirectories();
        if (request === directoryRequest.current) {
            setExternalDirectories(directories);
        }
    }, []);
    useEffect(() => {
        if (!screenshotCacheAvailable) return undefined;
        let active = true;
        let timer: number | undefined;

        async function pollDirectories() {
            if (!document.hidden) {
                await reloadExternalDirectories().catch(() => {});
            }
            if (active) {
                timer = window.setTimeout(pollDirectories, 15000);
            }
        }

        void pollDirectories();
        return () => {
            active = false;
            directoryRequest.current += 1;
            window.clearTimeout(timer);
        };
    }, [lastScanAt, reloadExternalDirectories, screenshotCacheAvailable]);
    const activeExternalDirectories = useMemo(
        () => activeScreenshotExternalDirectories(externalDirectories),
        [externalDirectories]
    );
    const detailDirectory = screenshotExternalDirectoryForPath(
        routePath,
        activeExternalDirectories
    );
    const { peopleFacets, worldFacets } = useScreenshotSearchFacets(
        screenshotCacheAvailable,
        `${lastScanAt ?? ''}:${directoryRevision}`
    );
    const peopleSections = useScreenshotPeopleSections(
        peopleFacets,
        selectedGalleryFolder === SCREENSHOT_PEOPLE_FOLDER
    );
    useEffect(() => {
        if (lastScanAt) {
            void reloadFavorites();
        }
    }, [lastScanAt, reloadFavorites]);
    const isFavoritesFolder =
        selectedGalleryFolder === SCREENSHOT_FAVORITES_FOLDER;
    const {
        images: browseImages,
        paths: visibleGalleryImagePaths,
        setSort: setGallerySort,
        sort: gallerySort
    } = useScreenshotBrowseImages(
        isFavoritesFolder ? favoriteImages : visibleGalleryImages
    );
    const browseSelection = useScreenshotBrowseSelection(
        visibleGalleryImagePaths
    );
    const { bulkDeleteRunning, deleteScreenshots } = useScreenshotBulkDelete({
        scopeKey: showSearchResults ? `search:${searchKey}` : 'browse',
        removeDeletedImages: (paths) => {
            removeGalleryImages(paths);
            removeSearchPaths(paths);
            forgetFavoritePaths(paths);
            browseSelection.removePaths(paths);
        },
        refreshGalleryTree
    });
    const { exportScreenshots } = useScreenshotZipExport();

    const clearGalleryRevealPath = useCallback(() => {
        setGalleryRevealPath('');
    }, []);

    const toggleDetailsVisible = useCallback(() => {
        const nextVisible = !isDetailsVisible;
        setIsDetailsVisible(nextVisible);
        writeDetailsVisible(nextVisible);
    }, [isDetailsVisible]);

    const screenshotImageUrl = useCallback(
        (path: string) =>
            path
                ? `${convertFileSrc(path, 'vrcx-0-img')}?v=${imageVersionsRef.current.get(path) ?? 0}`
                : '',
        []
    );

    const updateRoutePath = useCallback(
        (path: string, folderPath?: string) => {
            const nextParams = new URLSearchParams();
            nextParams.set('path', path);
            const folder = folderPath || selectedGalleryFolder || routeFolder;
            if (folder) {
                nextParams.set('folder', folder);
            }
            setSearchParams(nextParams);
        },
        [routeFolder, selectedGalleryFolder, setSearchParams]
    );

    const openDetailPath = useCallback(
        (
            path: string,
            { clearPreview = true }: { clearPreview?: boolean } = {}
        ) => {
            if (path) {
                if (clearPreview) {
                    metadataRequestRef.current += 1;
                    setMetadata(null);
                    setMetadataError('');
                    setImageUrl('');
                }
                updateRoutePath(path);
            }
        },
        [updateRoutePath]
    );

    function openSearchResultPath(path: string) {
        setSelectedPath(path);
        setSearchViewMode('detail');
        openDetailPath(path);
    }

    function resetSearchContext({
        clearQuery = false,
        clearPreview = false
    }: { clearQuery?: boolean; clearPreview?: boolean } = {}) {
        resetSearchResults({ clearQuery });

        if (clearPreview) {
            setMetadata(null);
            setMetadataError('');
            setImageUrl('');
        }
    }

    const loadScreenshot = useCallback(
        async (path: string, withCarousel = true) => {
            if (!path) {
                return;
            }

            const requestId = metadataRequestRef.current + 1;
            metadataRequestRef.current = requestId;
            setIsMetadataLoading(true);
            setMetadataError('');
            setImageUrl(screenshotImageUrl(path));

            try {
                const rawMetadata = recordFromUnknown(
                    await mediaFileRepository.getScreenshotMetadata(path)
                );

                if (metadataRequestRef.current !== requestId) {
                    return;
                }

                const sourceFile =
                    typeof rawMetadata.sourceFile === 'string'
                        ? rawMetadata.sourceFile
                        : '';
                if (!sourceFile) {
                    const message = t(
                        'dialog.screenshot_metadata.invalid_file'
                    );
                    setMetadata(null);
                    setImageUrl('');
                    setMetadataError(message);
                    toast.add({ type: 'error', title: message });
                    return;
                }

                const extra = await mediaFileRepository.getExtraScreenshotData(
                    sourceFile,
                    withCarousel
                );

                if (metadataRequestRef.current !== requestId) {
                    return;
                }

                const nextMetadata = normalizeScreenshotMetadata(
                    rawMetadata,
                    extra
                );
                const nextMetadataError = rawMetadata?.error
                    ? String(rawMetadata.error)
                    : '';
                setMetadata(nextMetadata);
                setMetadataError(nextMetadataError);
                setSelectedPath(nextMetadata.filePath);
                setGalleryRevealPath(nextMetadata.filePath);
                setImageUrl(screenshotImageUrl(nextMetadata.filePath));
            } catch (error) {
                if (metadataRequestRef.current !== requestId) {
                    return;
                }

                setMetadata(null);
                setImageUrl('');
                const message =
                    error instanceof Error
                        ? error.message
                        : 'Failed to load screenshot metadata.';
                setMetadataError(message);
                toast.add({ type: 'error', title: message });
            } finally {
                if (metadataRequestRef.current === requestId) {
                    setIsMetadataLoading(false);
                }
            }
        },
        [screenshotImageUrl, setSelectedPath, t]
    );

    useEffect(() => {
        if (!routePath) {
            return;
        }
        setSearchViewMode('detail');
        loadScreenshot(routePath, true);
    }, [loadScreenshot, routePath, setSearchViewMode]);

    const isDetailView = !isGalleryMode && searchViewMode === 'detail';
    const {
        canNavigateNext,
        canNavigatePrev,
        navigateNext,
        navigatePrev,
        nextFolderPath,
        nextPath,
        prevFolderPath,
        prevPath
    } = useScreenshotMetadataNavigation({
        browseNavigationPaths: visibleGalleryImagePaths,
        crossFolderAtEdges: !isScreenshotVirtualFolder(selectedGalleryFolder),
        enabled: isDetailView && !isFullscreenOpen,
        loadScreenshot,
        metadata,
        onPathChange: updateRoutePath,
        reverseMetadataOrder: gallerySort === 'captured-desc',
        searchNavigationPaths,
        selectedPath,
        setSelectedPath
    });

    const isSearchNavigation = searchNavigationPaths.includes(selectedPath);
    const filmstripImages = isSearchNavigation
        ? sortedSearchImages
        : browseImages;
    const navigationPaths = isSearchNavigation
        ? searchNavigationPaths
        : visibleGalleryImagePaths;
    const navigationIndex = navigationPaths.indexOf(selectedPath);

    useEffect(() => {
        if (isDetailView) {
            preloadImages(
                [
                    prevPath,
                    nextPath,
                    navigationPaths[navigationIndex + 2] ?? '',
                    navigationIndex >= 2
                        ? navigationPaths[navigationIndex - 2]
                        : ''
                ].map(screenshotImageUrl)
            );
        }
    }, [
        isDetailView,
        navigationIndex,
        navigationPaths,
        nextPath,
        prevPath,
        screenshotImageUrl
    ]);

    useEffect(() => {
        if (!isDetailView || !imageUrl) {
            setIsFullscreenOpen(false);
        }
    }, [imageUrl, isDetailView]);

    async function openFolder(path = metadata?.filePath) {
        if (!path) {
            return;
        }

        try {
            await openFolderAndSelectItem(path, false);
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('view.tools.toast.failed_to_open_folder')
            });
        }
    }

    async function copyImage(path = metadata?.filePath) {
        if (!path) {
            return;
        }

        try {
            await commands.appCopyImageToClipboard(path);
            toast.add({
                type: 'success',
                title: t('message.image.copied_to_clipboard')
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('view.tools.toast.failed_to_copy_image')
            });
        }
    }

    async function saveImage(path: string, fileName: string) {
        try {
            const savedPath = await commands.appSaveImageFile(
                fileName,
                await commands.appGetFileBase64(path)
            );
            if (savedPath) {
                toast.add({
                    type: 'success',
                    title: t('message.image.downloaded')
                });
            }
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('message.image.download_failed')
            });
        }
    }

    async function copyPrint() {
        if (metadata?.filePath) {
            await copyScreenshotPrint(metadata.filePath);
        }
    }

    async function deleteMetadata() {
        if (detailDirectory) return;
        const filePath = metadata?.filePath || '';
        if (!filePath) {
            return;
        }

        const result = await confirm({
            title: t('dialog.screenshot_metadata.delete_metadata'),
            description: metadata?.fileName || filePath,
            confirmText: t('dialog.screenshot_metadata.delete_metadata'),
            cancelText: t('common.actions.cancel'),
            destructive: true
        });
        if (!result.ok) {
            return;
        }

        setIsDeletingMetadata(true);

        try {
            const deleted =
                await commands.appDeleteScreenshotMetadata(filePath);
            if (!deleted) {
                toast.add({
                    type: 'error',
                    title: t('message.screenshot_metadata.delete_failed')
                });
                return;
            }

            toast.add({
                type: 'success',
                title: t('message.screenshot_metadata.deleted')
            });
            imageVersionsRef.current.set(
                filePath,
                (imageVersionsRef.current.get(filePath) ?? 0) + 1
            );
            await loadScreenshot(filePath, true);
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('message.screenshot_metadata.delete_failed')
            });
        } finally {
            setIsDeletingMetadata(false);
        }
    }

    async function deleteScreenshotFile() {
        if (detailDirectory) return;
        const filePath = metadata?.filePath || '';
        if (!filePath) {
            return;
        }

        const result = await confirm({
            title: t('dialog.screenshot_metadata.delete_file_confirm_title'),
            description: t(
                'dialog.screenshot_metadata.delete_file_confirm_description'
            ),
            confirmText: t('common.actions.delete'),
            cancelText: t('common.actions.cancel'),
            destructive: true
        });
        if (!result.ok) {
            return;
        }

        const neighborPath = nextPath || prevPath;
        const neighborFolderPath = nextPath ? nextFolderPath : prevFolderPath;
        const fallbackTarget = neighborPath
            ? null
            : resolvePathAfterScreenshotDelete(metadata);
        setIsDeletingFile(true);

        try {
            await commands.appDeleteScreenshotFile(filePath);
            forgetFavoritePaths([filePath]);
            removeGalleryImages([filePath]);
            removeSearchPaths([filePath]);
            toast.add({
                type: 'success',
                title: t('message.screenshot_metadata.file_deleted')
            });
            if (neighborPath) {
                if (neighborFolderPath) {
                    updateRoutePath(neighborPath, neighborFolderPath);
                } else {
                    updateRoutePath(neighborPath);
                }
                return;
            }
            if (fallbackTarget) {
                updateRoutePath(
                    fallbackTarget.filePath,
                    fallbackTarget.folderPath
                );
                return;
            }
            openGalleryRoute();
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('message.screenshot_metadata.file_delete_failed')
            });
        } finally {
            setIsDeletingFile(false);
        }
    }

    async function confirmForgetMissingFavorites() {
        const result = await confirm({
            title: t(
                'dialog.screenshot_metadata.forget_missing_favorites_confirm_title'
            ),
            description: t(
                'dialog.screenshot_metadata.forget_missing_favorites_confirm_description',
                { count: favoritesMissingCount }
            ),
            confirmText: t(
                'dialog.screenshot_metadata.forget_missing_favorites'
            ),
            cancelText: t('common.actions.cancel'),
            destructive: true
        });
        if (result.ok) {
            await forgetMissingFavorites();
        }
    }

    async function uploadScreenshotToGallery(
        path = metadata?.filePath,
        sizeBytes = metadata?.fileSizeBytes ?? 0
    ) {
        if (!path) {
            return;
        }
        if (!isVrcPlusSupporter) {
            toast.add({ type: 'error', title: t('message.vrcplus.required') });
            return;
        }
        if (sizeBytes > 10_000_000) {
            toast.add({ type: 'error', title: t('message.file.too_large') });
            return;
        }

        setIsUploadingScreenshot(true);
        try {
            const base64Body = await commands.appGetFileBase64(path);
            await withUploadTimeout(
                vrchatMediaRepository.uploadGalleryImage(base64Body)
            );
            toast.add({
                type: 'success',
                title: t('message.gallery.uploaded')
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t('message.gallery.failed')
            });
        } finally {
            setIsUploadingScreenshot(false);
        }
    }

    function toggleCurrentFavorite() {
        const filePath = metadata?.filePath;
        if (filePath) {
            void setFavorite(filePath, !favoritePaths.has(filePath));
        }
    }

    function selectDetailPath(path: string) {
        setSelectedPath(path);
        updateRoutePath(path);
    }

    function backFromDetail() {
        if (isSearchNavigation && searchRows.length) {
            setSearchViewMode('results');
            return;
        }
        openGalleryRoute();
    }

    const handleViewerShortcut = useEffectEvent((event: KeyboardEvent) => {
        if (
            event.repeat ||
            isImeComposing(event) ||
            isKeyboardControlTarget(event.target) ||
            hasOpenDialogOutside(
                document.querySelector('[data-fullscreen-image-viewer]')
            )
        ) {
            return;
        }
        const key = event.key.toLowerCase();
        if (hasCommandModifier(event)) {
            if (key === 'c' && !event.altKey && !hasTextSelection()) {
                event.preventDefault();
                if (event.shiftKey) {
                    void copyPrint();
                } else {
                    void copyImage();
                }
            }
            return;
        }
        if (event.shiftKey) {
            return;
        }
        if (key === 'i') {
            event.preventDefault();
            toggleDetailsVisible();
            return;
        }
        if (key === ' ') {
            event.preventDefault();
            if (imageUrl) {
                setIsFullscreenOpen((current) => !current);
            }
            return;
        }
        if (key === 'f') {
            event.preventDefault();
            toggleCurrentFavorite();
            return;
        }
        if (event.key === 'Delete' && !isDeletingFile && !detailDirectory) {
            event.preventDefault();
            void deleteScreenshotFile();
        }
    });

    useEffect(() => {
        if (!isDetailView) {
            return undefined;
        }
        window.addEventListener('keydown', handleViewerShortcut);
        return () => {
            window.removeEventListener('keydown', handleViewerShortcut);
        };
    }, [isDetailView]);

    async function runSearch(
        scope: ScreenshotSearchScope,
        { keepView = false } = {}
    ) {
        if (!hasScreenshotSearch(scope)) {
            if (keepView) return;
            searchRequestRef.current += 1;
            resetSearchContext();
            if (metadata?.filePath) {
                await loadScreenshot(metadata.filePath, true);
            }
            return;
        }

        const requestId = searchRequestRef.current + 1;
        searchRequestRef.current = requestId;
        setIsSearchLoading(true);
        if (!keepView) setSearchViewMode('results');

        try {
            const result = await commands.appQueryScreenshots(
                screenshotFilterFromScope(scope)
            );

            if (searchRequestRef.current !== requestId) {
                return;
            }

            setSearchResults({
                rows: result.images.map((image) =>
                    libraryImageSearchRow(image, scope, dateLocale)
                ),
                images: result.images,
                withoutPeople: result.withoutPeople
            });
            if (!keepView) {
                setMetadataError('');
                setSelectedPath('');
            }
        } catch (error) {
            if (searchRequestRef.current !== requestId) {
                return;
            }
            const message =
                error instanceof Error
                    ? error.message
                    : 'Failed to search screenshot metadata.';
            setSearchResults({ rows: [], images: [] });
            setMetadataError(message);
            toast.add({ type: 'error', title: message });
        } finally {
            if (searchRequestRef.current === requestId) {
                setIsSearchLoading(false);
            }
        }
    }

    const refreshSearchForDirectories = useEffectEvent(() => {
        void runSearch(searchScope, { keepView: true });
    });
    useEffect(() => {
        if (directoryRevision > 0) {
            refreshSearchForDirectories();
        }
    }, [directoryRevision]);

    async function refreshScreenshotDirectories() {
        setDirectoryRevision((revision) => revision + 1);
        refreshGalleryTree();
        await Promise.all([reloadExternalDirectories(), reloadFavorites()]);
    }

    function updateSearchScope(patch: Partial<ScreenshotSearchScope>) {
        const next = { ...searchScope, ...patch };
        setSearchScope(next);
        void runSearch(next);
    }

    function openScreenshotAlbum(
        kind: ScreenshotAlbumKind,
        facet: ScreenshotFacet
    ) {
        const scope: ScreenshotSearchScope = {
            ...EMPTY_SCREENSHOT_SEARCH,
            people: kind === 'person' ? [facet.id] : [],
            worlds: kind === 'world' ? [facet.id] : []
        };
        setSearchScope(scope);
        setSearchDraft('');
        void runSearch(scope);
    }

    function askAssistant() {
        const [personId] = searchScope.people;
        const [worldId] = searchScope.worlds;
        const onlyPerson =
            searchScope.people.length === 1 && !searchScope.worlds.length;
        const onlyWorld =
            searchScope.worlds.length === 1 && !searchScope.people.length;
        const facet = onlyPerson
            ? peopleFacets.find((item) => item.id === personId)
            : onlyWorld
              ? worldFacets.find((item) => item.id === worldId)
              : undefined;
        useAssistantChatStore.getState().startAssistantDraft({
            topic: 'screenshots',
            target: facet
                ? {
                      kind: onlyPerson ? 'user' : 'world',
                      id: facet.id,
                      name: facet.name || facet.id
                  }
                : null
        });
    }

    const applyRouteFilter = useEffectEvent((value: string) => {
        const filter = parseScreenshotFilterParam(value);
        setSearchParams((current) => {
            const next = new URLSearchParams(current);
            next.delete('filter');
            return next;
        });
        if (!filter) {
            return;
        }
        const scope = screenshotScopeFromFilter(filter);
        setSearchScope(scope);
        setSearchDraft(scope.text);
        void runSearch(scope);
    });

    useEffect(() => {
        if (routeFilter) {
            applyRouteFilter(routeFilter);
        }
    }, [routeFilter]);

    const fileDropActive = useFileDropTarget({
        enabled: screenshotCacheAvailable,
        onDrop: (paths) => {
            const [path] = paths;
            resetSearchContext({ clearQuery: true });
            if (path && isScreenshotVirtualFolder(selectedGalleryFolder)) {
                metadataRequestRef.current += 1;
                setMetadata(null);
                setMetadataError('');
                setImageUrl('');
                updateRoutePath(path, path.replace(/[\\/][^\\/]*$/, ''));
                return;
            }
            openDetailPath(path);
        }
    });

    function screenshotMenuProps(
        {
            path,
            fileName,
            sizeBytes
        }: Pick<ScreenshotLibraryImage, 'path' | 'fileName' | 'sizeBytes'>,
        longEdge: number
    ) {
        const isFavorite = favoritePaths.has(path);
        return {
            longEdge,
            readOnly: Boolean(
                screenshotExternalDirectoryForPath(
                    path,
                    activeExternalDirectories
                )
            ),
            isFavorite,
            canUpload: isVrcPlusSupporter && !isUploadingScreenshot,
            isDeleting:
                isDeletingFile || isDeletingMetadata || bulkDeleteRunning,
            onToggleFavorite: () => {
                void setFavorite(path, !isFavorite);
            },
            onCopyImage: () => {
                void copyImage(path);
            },
            onCopyPath: () => {
                void copyTextToClipboard(path, {
                    successMessage: t('common.actions.copied'),
                    errorMessage: t('common.error.action_failed')
                });
            },
            onSaveImage: () => {
                void saveImage(path, fileName);
            },
            onExportImage: (format: ScreenshotImageExport) => {
                void exportScreenshotImage(path, format, t);
            },
            onOpenPrint: () => setPrintPaths([path]),
            onOpenFolder: () => {
                void openFolder(path);
            },
            onUpload: () => {
                void uploadScreenshotToGallery(path, sizeBytes);
            },
            onShare: (targetId: string) =>
                setShareDialog({ paths: [path], targetId }),
            onManageShareTargets: () => setOpenDialog('shareTargets')
        };
    }

    function openGalleryImage(path: string) {
        resetSearchContext();
        openDetailPath(path);
    }

    if (!screenshotCacheAvailable) {
        return (
            <PageScaffold className="screenshot-metadata-page flex-1">
                <ToolPageHeader toolKey="screenshot-metadata" />
                <div className="text-muted-foreground mt-4 rounded-md border p-4 text-sm">
                    {screenshotCacheStatus?.reason ||
                        'Screenshot cache is unavailable on this platform.'}
                </div>
            </PageScaffold>
        );
    }

    return (
        <PageScaffold className="screenshot-metadata-page flex-1">
            <ToolPageHeader
                toolKey="screenshot-metadata"
                actions={
                    <>
                        <ScreenshotSearchControls
                            scope={searchScope}
                            draft={searchDraft}
                            peopleFacets={peopleFacets}
                            worldFacets={worldFacets}
                            isSearching={isSearchLoading}
                            onDraftChange={setSearchDraft}
                            onScopeChange={(people, worlds) =>
                                updateSearchScope({ people, worlds })
                            }
                            onCommitText={() =>
                                updateSearchScope({ text: searchDraft })
                            }
                            onDateRangeChange={(dateFrom, dateTo) =>
                                updateSearchScope({ dateFrom, dateTo })
                            }
                            onClearSearch={() => {
                                resetSearchContext({ clearQuery: true });
                            }}
                            onAskAssistant={askAssistant}
                        />
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setOpenDialog('backfill')}
                        >
                            <UsersRoundIcon data-icon="inline-start" />
                            {t('dialog.screenshot_metadata.backfill.title')}
                        </Button>
                        <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setOpenDialog('externalDirectories')}
                        >
                            <FolderPlusIcon data-icon="inline-start" />
                            {t(
                                'dialog.screenshot_metadata.external_directories.title'
                            )}
                        </Button>
                    </>
                }
                status={
                    <>
                        {isDeletingMetadata || isDeletingFile ? (
                            <Badge variant="outline">
                                {isDeletingFile
                                    ? t(
                                          'view.tools.loading.deleting_screenshot'
                                      )
                                    : t('view.tools.loading.deleting_metadata')}
                            </Badge>
                        ) : null}
                        {isUploadingScreenshot ? (
                            <Badge variant="outline">
                                {t('view.tools.loading.uploading_screenshot')}
                            </Badge>
                        ) : null}
                    </>
                }
            />
            <ScreenshotBackfillDialog
                open={openDialog === 'backfill'}
                onClose={() => setOpenDialog(null)}
                rootPath={folderTree?.rootPath}
                externalDirectories={activeExternalDirectories}
            />
            <ScreenshotExternalDirectoriesDialog
                open={openDialog === 'externalDirectories'}
                onClose={() => setOpenDialog(null)}
                directories={externalDirectories}
                scanRunning={Boolean(scanStatus?.running)}
                onChange={refreshScreenshotDirectories}
            />

            {showSearchResults ? (
                <>
                    <ScreenshotSearchResultBar
                        scope={searchScope}
                        searchLayout={searchLayout}
                        searchRowsCount={searchRows.length}
                        withoutPeopleCount={withoutPeopleCount}
                        onPeopleMatchChange={(peopleMatch) =>
                            updateSearchScope({ peopleMatch })
                        }
                        onSearchLayoutChange={setSearchLayout}
                    />
                    <ScreenshotSearchResultsView
                        externalDirectories={activeExternalDirectories}
                        isSearchLoading={isSearchLoading}
                        layout={searchLayout}
                        images={sortedSearchImages}
                        rows={sortedSearchRows}
                        showMatch={Boolean(
                            searchScope.people.length || searchScope.text.trim()
                        )}
                        searchSort={searchSort}
                        searchKey={searchKey}
                        selectedPath={selectedPath}
                        isDeleteRunning={bulkDeleteRunning}
                        onToggleSearchSort={toggleSearchSort}
                        onOpenResultPath={openSearchResultPath}
                        renderContextMenu={(image) => (
                            <ScreenshotContextMenuContent
                                {...screenshotMenuProps(
                                    image,
                                    Math.max(
                                        image.width ?? 0,
                                        image.height ?? 0
                                    )
                                )}
                                onOpenDetails={() =>
                                    openSearchResultPath(image.path)
                                }
                                onDeleteFile={() => {
                                    void deleteScreenshots([image.path]);
                                }}
                            />
                        )}
                        onDeleteSelection={(paths) => {
                            deleteScreenshots(paths);
                        }}
                        onExportSelection={(paths, groupByFolder) => {
                            exportScreenshots(paths, groupByFolder);
                        }}
                    />
                </>
            ) : isGalleryMode ? (
                <ScreenshotGalleryView
                    externalDirectories={activeExternalDirectories}
                    folderTree={folderTree}
                    images={browseImages}
                    sort={gallerySort}
                    onSortChange={setGallerySort}
                    isImagesLoading={
                        isFavoritesFolder
                            ? isFavoritesLoading && favoriteImages.length === 0
                            : shouldShowGalleryImagesLoading
                    }
                    isTreeLoading={isGalleryTreeLoading && !folderTree}
                    error={
                        galleryScanError ||
                        galleryTreeError ||
                        galleryImagesError
                    }
                    scanStatus={scanStatus}
                    selectedFolder={selectedGalleryFolder}
                    onOpenImage={openGalleryImage}
                    renderContextMenu={(image) => (
                        <ScreenshotContextMenuContent
                            {...screenshotMenuProps(
                                image,
                                Math.max(image.width ?? 0, image.height ?? 0)
                            )}
                            onOpenDetails={() => openGalleryImage(image.path)}
                            onDeleteFile={() => {
                                void deleteScreenshots([image.path]);
                            }}
                        />
                    )}
                    onRefresh={() => {
                        refreshGallery(true);
                    }}
                    onSelectFolder={selectGalleryFolder}
                    onDeleteSelection={(paths) => {
                        deleteScreenshots(paths);
                    }}
                    onExportSelection={(paths, groupByFolder) => {
                        exportScreenshots(paths, groupByFolder);
                    }}
                    onScrollPositionChange={updateGalleryScrollPosition}
                    isDeleteRunning={bulkDeleteRunning}
                    restoreScrollTop={selectedGalleryScrollTop}
                    revealPath={galleryRevealPath}
                    onRevealPathConsumed={clearGalleryRevealPath}
                    selection={browseSelection}
                    favorites={{
                        paths: favoritePaths,
                        count: favoriteImages.length,
                        missingCount: favoritesMissingCount,
                        onToggle: (path, favorite) => {
                            void setFavorite(path, favorite);
                        },
                        onForgetMissing: () => {
                            void confirmForgetMissingFavorites();
                        }
                    }}
                    albums={{
                        worlds: worldFacets,
                        people: peopleSections,
                        onOpen: openScreenshotAlbum
                    }}
                />
            ) : (
                <ScreenshotDetailViewer
                    contextMenu={
                        metadata?.filePath && !isMetadataLoading ? (
                            <ScreenshotContextMenuContent
                                {...screenshotMenuProps(
                                    {
                                        path: metadata.filePath,
                                        fileName: metadata.fileName,
                                        sizeBytes: metadata.fileSizeBytes
                                    },
                                    screenshotLongEdge(metadata.resolution)
                                )}
                                onOpenFullscreen={() =>
                                    setIsFullscreenOpen(true)
                                }
                                onDeleteMetadata={
                                    /\.png$/i.test(metadata.filePath)
                                        ? () => {
                                              void deleteMetadata();
                                          }
                                        : undefined
                                }
                                onDeleteFile={() => {
                                    void deleteScreenshotFile();
                                }}
                            />
                        ) : null
                    }
                    readOnly={Boolean(detailDirectory)}
                    offline={detailDirectory?.online === false}
                    metadata={metadata}
                    metadataError={metadataError}
                    imageUrl={imageUrl}
                    placeholderUrl={
                        imageUrl
                            ? getRememberedScreenshotThumbnailUrl(routePath)
                            : ''
                    }
                    isMetadataLoading={isMetadataLoading}
                    filmstripImages={filmstripImages}
                    positionLabel={
                        navigationIndex >= 0 && navigationPaths.length > 1
                            ? `${navigationIndex + 1}/${navigationPaths.length}`
                            : ''
                    }
                    canNavigatePrev={canNavigatePrev}
                    canNavigateNext={canNavigateNext}
                    isDetailsVisible={isDetailsVisible}
                    isFavorite={favoritePaths.has(metadata?.filePath || '')}
                    isVrcPlusSupporter={isVrcPlusSupporter}
                    isUploadingScreenshot={isUploadingScreenshot}
                    isDeletingMetadata={isDeletingMetadata}
                    isDeletingFile={isDeletingFile}
                    backLabel={
                        isSearchNavigation && searchRows.length
                            ? t('dialog.screenshot_metadata.back_to_results', {
                                  count: searchRows.length
                              })
                            : t('dialog.screenshot_metadata.gallery')
                    }
                    onBack={backFromDetail}
                    onNavigatePrev={() => {
                        void navigatePrev();
                    }}
                    onNavigateNext={() => {
                        void navigateNext();
                    }}
                    onSelectPath={selectDetailPath}
                    onToggleDetails={toggleDetailsVisible}
                    onToggleFavorite={toggleCurrentFavorite}
                    onCopyImage={() => {
                        void copyImage();
                    }}
                    onSaveImage={() => {
                        if (metadata?.filePath) {
                            void saveImage(
                                metadata.filePath,
                                metadata.fileName
                            );
                        }
                    }}
                    onExportImage={(format) => {
                        if (metadata?.filePath) {
                            void exportScreenshotImage(
                                metadata.filePath,
                                format,
                                t
                            );
                        }
                    }}
                    onOpenPrint={() => {
                        if (metadata?.filePath) {
                            setPrintPaths([metadata.filePath]);
                        }
                    }}
                    onOpenFolder={() => {
                        void openFolder();
                    }}
                    onOpenFullscreen={() => setIsFullscreenOpen(true)}
                    onUpload={() => {
                        void uploadScreenshotToGallery();
                    }}
                    onDeleteMetadata={() => {
                        void deleteMetadata();
                    }}
                    onDeleteFile={() => {
                        void deleteScreenshotFile();
                    }}
                />
            )}

            {printPaths ? (
                <ScreenshotPrintDialog
                    open
                    paths={printPaths}
                    onOpenChange={(open) => {
                        if (!open) {
                            setPrintPaths(null);
                        }
                    }}
                />
            ) : null}

            <ScreenshotShareTargetsDialog
                open={openDialog === 'shareTargets'}
                onOpenChange={(open) => {
                    if (!open) {
                        setOpenDialog(null);
                    }
                }}
            />
            {shareDialog ? (
                <ScreenshotShareDialog
                    open
                    paths={shareDialog.paths}
                    initialTargetId={shareDialog.targetId}
                    onOpenChange={(open) => {
                        if (!open) {
                            setShareDialog(null);
                        }
                    }}
                />
            ) : null}

            <FullscreenImageViewer
                open={isFullscreenOpen}
                url={imageUrl}
                placeholderUrl={
                    imageUrl
                        ? getRememberedScreenshotThumbnailUrl(routePath)
                        : ''
                }
                title={metadata?.fileName || 'Screenshot preview'}
                fileName={metadata?.fileName || ''}
                sourcePath={metadata?.filePath || ''}
                navigation={{
                    canNavigatePrev,
                    canNavigateNext,
                    onNavigatePrev: () => {
                        void navigatePrev();
                    },
                    onNavigateNext: () => {
                        void navigateNext();
                    }
                }}
                onClose={() => setIsFullscreenOpen(false)}
            />

            <FileDropOverlay
                active={fileDropActive}
                label={t('view.tools.file_drop.open_screenshot')}
            />
        </PageScaffold>
    );
}
