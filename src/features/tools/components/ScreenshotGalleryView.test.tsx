// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    scrollIntoView: vi.fn(),
    visibleRows: [] as Array<{
        key: string;
        top: number;
        items: Array<{ path: string; fileName: string }>;
        section?: { key: string; label: string; count: number };
    }>
}));

class ResizeObserverMock {
    observe() {}
    unobserve() {}
    disconnect() {}
}

vi.stubGlobal('ResizeObserver', ResizeObserverMock);

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({
        i18n: { language: 'en' },
        t: (key: string, values?: { count?: number }) =>
            values?.count === undefined ? key : `${key}:${values.count}`
    })
}));

vi.mock('@/components/media/useScreenshotGalleryGrid', () => ({
    GALLERY_GRID_SECTION_HEADER_HEIGHT: 40,
    useScreenshotGalleryGrid: () => ({
        gridColumnCount: 1,
        gridGap: 0,
        gridMinWidth: 0,
        rows: mocks.visibleRows,
        setScrollTop: () => undefined,
        totalHeight: 0,
        viewportMetrics: { scrollTop: 0, viewportHeight: 0, width: 0 },
        viewportRef: { current: null },
        visibleRows: mocks.visibleRows
    })
}));

vi.mock('@/components/media/useScreenshotThumbnailUrl', () => ({
    useScreenshotThumbnailUrl: () => ({ thumbnailUrl: '', loadState: 'idle' })
}));

vi.mock('@/components/media/ScreenshotThumbnailCard', () => ({
    ScreenshotThumbnailCard: ({
        item,
        external,
        selected,
        onToggleSelect,
        favorite,
        favoriteLabel,
        onToggleFavorite
    }: {
        item: { path: string };
        external?: boolean;
        selected?: boolean;
        onToggleSelect?: (checked: boolean, shift: boolean) => void;
        favorite?: boolean;
        favoriteLabel?: string;
        onToggleFavorite?: (favorite: boolean) => void;
    }) => (
        <>
            <button
                type="button"
                aria-pressed={Boolean(selected)}
                onClick={() => onToggleSelect?.(!selected, false)}
            >
                {item.path}
            </button>
            {external ? <span>External</span> : null}
            {onToggleFavorite ? (
                <button
                    type="button"
                    aria-label={`${favoriteLabel} ${item.path}`}
                    onClick={() => onToggleFavorite(!favorite)}
                />
            ) : null}
        </>
    ),
    useScreenshotThumbnailTitleMap: () => new Map()
}));

import type {
    ScreenshotExternalDirectory,
    ScreenshotFacet,
    ScreenshotLibraryImage
} from '@/platform/tauri/bindings';

import {
    SCREENSHOT_FAVORITES_FOLDER,
    SCREENSHOT_PEOPLE_FOLDER,
    SCREENSHOT_TIMELINE_FOLDER,
    SCREENSHOT_WORLDS_FOLDER
} from '../screenshotMetadataValues';
import { useScreenshotBrowseSelection } from '../useScreenshotBrowseSelection';
import {
    ScreenshotGalleryView,
    type ScreenshotGalleryAlbums,
    type ScreenshotGalleryFavorites
} from './ScreenshotGalleryView';

const noFavorites: ScreenshotGalleryFavorites = {
    paths: new Set(),
    count: 0,
    missingCount: 0,
    onToggle: () => undefined,
    onForgetMissing: () => undefined
};

const noAlbums: ScreenshotGalleryAlbums = {
    worlds: [],
    people: [],
    onOpen: () => undefined
};

const folderTree = {
    rootPath: 'C:\\VRChat',
    folders: [
        {
            path: 'C:\\VRChat',
            parentPath: null,
            name: 'VRChat',
            imageCount: 0,
            totalImageCount: 61,
            latestModifiedAt: 2
        },
        {
            path: 'C:\\VRChat\\2024-05',
            parentPath: 'C:\\VRChat',
            name: '2024-05',
            imageCount: 55,
            totalImageCount: 55,
            latestModifiedAt: 1
        },
        {
            path: 'C:\\VRChat\\2026-07',
            parentPath: 'C:\\VRChat',
            name: '2026-07',
            imageCount: 6,
            totalImageCount: 6,
            latestModifiedAt: 2
        }
    ]
};

describe('ScreenshotGalleryView folder tree', () => {
    beforeEach(() => {
        mocks.scrollIntoView.mockReset();
        HTMLElement.prototype.scrollIntoView = mocks.scrollIntoView;
    });

    afterEach(cleanup);

    it('uses one folder row per node and reveals the selected folder', async () => {
        const onSelectFolder = vi.fn();
        const { container } = render(
            <GalleryHarness
                images={[]}
                selectedFolder={folderTree.folders[2].path}
                onDeleteSelection={() => undefined}
                onSelectFolder={onSelectFolder}
            />
        );

        await waitFor(() => {
            expect(container.querySelectorAll('nav button')).toHaveLength(7);
        });
        const selectedFolder = screen.getByRole('button', {
            name: '2026-07'
        });
        expect(selectedFolder.getAttribute('aria-current')).toBe('location');
        expect(mocks.scrollIntoView).toHaveBeenCalledWith({
            block: 'nearest',
            inline: 'nearest'
        });

        fireEvent.click(screen.getByRole('button', { name: '2024-05' }));
        expect(onSelectFolder).toHaveBeenCalledWith(folderTree.folders[1].path);
    });

    it('groups months under a year only when that year has more than one', async () => {
        const groupedTree = {
            rootPath: 'C:\\VRChat',
            folders: [
                folderTree.folders[0],
                folderTree.folders[1],
                {
                    path: 'C:\\VRChat\\2024-06',
                    parentPath: 'C:\\VRChat',
                    name: '2024-06',
                    imageCount: 4,
                    totalImageCount: 4,
                    latestModifiedAt: 3
                },
                folderTree.folders[2],
                {
                    path: 'C:\\VRChat\\aryz',
                    parentPath: 'C:\\VRChat',
                    name: 'aryz',
                    imageCount: 2,
                    totalImageCount: 2,
                    latestModifiedAt: 4
                }
            ]
        };
        render(
            <GalleryHarness
                folderTree={groupedTree}
                images={[]}
                selectedFolder="C:\VRChat\2024-06"
                onDeleteSelection={() => undefined}
                onSelectFolder={() => undefined}
            />
        );

        await waitFor(() => {
            expect(
                screen.getByRole('button', {
                    name: 'dialog.screenshot_metadata.year_group'
                })
            ).toBeTruthy();
        });
        expect(screen.getByRole('button', { name: '2024-05' })).toBeTruthy();
        expect(screen.getByRole('button', { name: '2024-06' })).toBeTruthy();
        expect(screen.getByRole('button', { name: '2026-07' })).toBeTruthy();
        expect(screen.getByRole('button', { name: 'aryz' })).toBeTruthy();
        expect(
            screen.getAllByRole('button', {
                name: 'dialog.screenshot_metadata.year_group'
            })
        ).toHaveLength(1);
    });

    it('lists year groups and their months from oldest to newest', () => {
        const monthFolder = (name: string, imageCount: number) => ({
            path: `C:\\VRChat\\${name}`,
            parentPath: 'C:\\VRChat',
            name,
            imageCount,
            totalImageCount: imageCount,
            latestModifiedAt: 1
        });
        render(
            <GalleryHarness
                folderTree={{
                    rootPath: 'C:\\VRChat',
                    folders: [
                        folderTree.folders[0],
                        monthFolder('2026-01', 30),
                        monthFolder('2026-02', 3),
                        monthFolder('2024-01', 10),
                        monthFolder('2024-02', 1),
                        monthFolder('2025-01', 20),
                        monthFolder('2025-02', 2)
                    ]
                }}
                images={[]}
                selectedFolder="C:\VRChat\2024-01"
                onDeleteSelection={() => undefined}
            />
        );

        const yearKey = 'dialog.screenshot_metadata.year_group';
        expect(
            screen
                .getAllByRole('button', { name: yearKey })
                .map((button) => button.textContent)
        ).toEqual([`${yearKey}11`, `${yearKey}22`, `${yearKey}33`]);
        expect(
            screen
                .getAllByRole('button', { name: /^2024-/ })
                .map((button) => button.textContent)
        ).toEqual(['2024-0110', '2024-021']);
    });
});

function galleryImage(
    folder: string,
    fileName: string
): ScreenshotLibraryImage {
    return {
        path: `${folder}\\${fileName}`,
        folderPath: folder,
        fileName,
        sizeBytes: 1024,
        modifiedAt: 1,
        createdAt: null,
        width: 1920,
        height: 1080,
        worldId: null,
        worldName: null,
        capturedAt: null,
        capturedAtMs: 1,
        metadata: null,
        error: null
    };
}

const julyFolder = folderTree.folders[2].path;
const mayFolder = folderTree.folders[1].path;
const galleryImages = [
    galleryImage(julyFolder, 'a.png'),
    galleryImage(julyFolder, 'b.png'),
    galleryImage(julyFolder, 'c.png')
];
const mayImages = [
    galleryImage(mayFolder, 'x.png'),
    galleryImage(mayFolder, 'y.png')
];

function GalleryHarness({
    folderTree: tree = folderTree,
    externalDirectories,
    images,
    selectedFolder,
    onDeleteSelection,
    onSelectFolder = () => undefined,
    favorites = noFavorites,
    albums = noAlbums
}: {
    folderTree?: typeof folderTree;
    externalDirectories?: ScreenshotExternalDirectory[];
    images: ScreenshotLibraryImage[];
    selectedFolder: string;
    onDeleteSelection: (paths: string[]) => void;
    onSelectFolder?: (folder: string) => void;
    favorites?: ScreenshotGalleryFavorites;
    albums?: ScreenshotGalleryAlbums;
}) {
    const selection = useScreenshotBrowseSelection(
        images.map((image) => image.path)
    );
    return (
        <ScreenshotGalleryView
            externalDirectories={externalDirectories}
            folderTree={tree}
            images={images}
            isImagesLoading={false}
            isTreeLoading={false}
            error=""
            scanStatus={null}
            selectedFolder={selectedFolder}
            onOpenImage={() => undefined}
            renderContextMenu={() => null}
            onRefresh={() => undefined}
            onSelectFolder={onSelectFolder}
            onScrollPositionChange={() => undefined}
            onDeleteSelection={onDeleteSelection}
            onExportSelection={() => undefined}
            isDeleteRunning={false}
            restoreScrollTop={0}
            selection={selection}
            favorites={favorites}
            albums={albums}
            sort="captured-desc"
            onSortChange={() => undefined}
        />
    );
}

function renderGalleryWithImages(onDeleteSelection = vi.fn()) {
    mocks.visibleRows = [{ key: 'row-0', top: 0, items: galleryImages }];
    const view = render(
        <GalleryHarness
            images={galleryImages}
            selectedFolder={julyFolder}
            onDeleteSelection={onDeleteSelection}
        />
    );
    return {
        onDeleteSelection,
        openFolder(images: ScreenshotLibraryImage[], folder: string) {
            mocks.visibleRows = [{ key: 'row-0', top: 0, items: images }];
            view.rerender(
                <GalleryHarness
                    images={images}
                    selectedFolder={folder}
                    onDeleteSelection={onDeleteSelection}
                />
            );
        }
    };
}

describe('ScreenshotGalleryView selection', () => {
    beforeEach(() => {
        HTMLElement.prototype.scrollIntoView = mocks.scrollIntoView;
    });

    afterEach(() => {
        cleanup();
        mocks.visibleRows = [];
    });

    it('shows the selection bar once tiles are selected and hides it when cleared', () => {
        renderGalleryWithImages();

        expect(
            screen.queryByText('view.tools.gallery_selection.count:1')
        ).toBeNull();

        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[0].path })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:1')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[1].path })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:2')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.gallery_selection.select_all'
            })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:3')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.gallery_selection.deselect_all'
            })
        );
        expect(
            screen.queryByText('view.tools.gallery_selection.count:3')
        ).toBeNull();
    });

    it('keeps the selection across folders and deletes the combined set', () => {
        const harness = renderGalleryWithImages();

        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[0].path })
        );
        harness.openFolder(mayImages, mayFolder);

        expect(
            screen.getByText('view.tools.gallery_selection.count:1')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', { name: mayImages[0].path })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:2')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.delete' })
        );
        expect(harness.onDeleteSelection).toHaveBeenCalledWith([
            galleryImages[0].path,
            mayImages[0].path
        ]);
    });

    it('scopes select all to the open folder', () => {
        const harness = renderGalleryWithImages();

        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[0].path })
        );
        harness.openFolder(mayImages, mayFolder);

        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.gallery_selection.select_all'
            })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:3')
        ).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.gallery_selection.deselect_all'
            })
        );
        expect(
            screen.getByText('view.tools.gallery_selection.count:1')
        ).toBeTruthy();
    });

    it('shows offline external folders and excludes their photos from deletion', () => {
        const archive = 'D:\\Archive';
        const externalPhoto = galleryImage(archive, 'external.jpg');
        const photos = [externalPhoto, galleryImages[0]];
        const onDeleteSelection = vi.fn();
        const onSelectFolder = vi.fn();
        mocks.visibleRows = [{ key: 'row-0', top: 0, items: photos }];
        render(
            <GalleryHarness
                externalDirectories={[
                    { path: archive, online: false, overlapsPrimary: false }
                ]}
                folderTree={{
                    ...folderTree,
                    folders: [
                        ...folderTree.folders,
                        {
                            ...folderTree.folders[0],
                            path: archive,
                            name: 'Archive',
                            imageCount: 1,
                            totalImageCount: 1
                        }
                    ]
                }}
                images={photos}
                selectedFolder={SCREENSHOT_TIMELINE_FOLDER}
                onDeleteSelection={onDeleteSelection}
                onSelectFolder={onSelectFolder}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: /Archive.*offline/ })
        );
        expect(onSelectFolder).toHaveBeenCalledWith(archive);
        expect(screen.getByText('External')).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', { name: externalPhoto.path })
        );
        expect(
            screen.queryByRole('button', {
                name: /common.actions.delete|delete_unlocked/
            })
        ).toBeNull();
        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[0].path })
        );
        fireEvent.click(
            screen.getByRole('button', {
                name: 'view.tools.gallery_selection.delete_unlocked:1'
            })
        );
        expect(onDeleteSelection).toHaveBeenCalledWith([galleryImages[0].path]);
    });

    it('hands the selected paths to the delete callback and clears selection on Escape', () => {
        const { onDeleteSelection } = renderGalleryWithImages();

        fireEvent.click(
            screen.getByRole('button', { name: galleryImages[2].path })
        );
        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.delete' })
        );
        expect(onDeleteSelection).toHaveBeenCalledWith([galleryImages[2].path]);

        fireEvent.keyDown(window, { key: 'Escape' });
        expect(
            screen.queryByText('view.tools.gallery_selection.count:1')
        ).toBeNull();
    });
});

describe('ScreenshotGalleryView favorites', () => {
    beforeEach(() => {
        HTMLElement.prototype.scrollIntoView = mocks.scrollIntoView;
    });

    afterEach(() => {
        cleanup();
        mocks.visibleRows = [];
    });

    it('opens favorites from the top of the folder tree', () => {
        const onSelectFolder = vi.fn();
        render(
            <GalleryHarness
                images={[]}
                selectedFolder={julyFolder}
                onDeleteSelection={() => undefined}
                onSelectFolder={onSelectFolder}
            />
        );

        fireEvent.click(
            screen.getByRole('button', {
                name: 'dialog.screenshot_metadata.favorites'
            })
        );

        expect(onSelectFolder).toHaveBeenCalledWith(
            SCREENSHOT_FAVORITES_FOLDER
        );
    });

    it('stars and unstars tiles through the favorite toggle', () => {
        const onToggle = vi.fn();
        mocks.visibleRows = [{ key: 'row-0', top: 0, items: galleryImages }];
        render(
            <GalleryHarness
                images={galleryImages}
                selectedFolder={julyFolder}
                onDeleteSelection={() => undefined}
                favorites={{
                    ...noFavorites,
                    paths: new Set([galleryImages[1].path]),
                    count: 1,
                    onToggle
                }}
            />
        );

        fireEvent.click(
            screen.getByRole('button', {
                name: `dialog.screenshot_metadata.favorite ${galleryImages[0].path}`
            })
        );
        fireEvent.click(
            screen.getByRole('button', {
                name: `dialog.screenshot_metadata.unfavorite ${galleryImages[1].path}`
            })
        );

        expect(onToggle).toHaveBeenNthCalledWith(
            1,
            galleryImages[0].path,
            true
        );
        expect(onToggle).toHaveBeenNthCalledWith(
            2,
            galleryImages[1].path,
            false
        );
    });

    it('offers to remove missing favorites only in the favorites view', () => {
        const onForgetMissing = vi.fn();
        const favorites = { ...noFavorites, missingCount: 2, onForgetMissing };
        const view = render(
            <GalleryHarness
                images={[]}
                selectedFolder={julyFolder}
                onDeleteSelection={() => undefined}
                favorites={favorites}
            />
        );
        const forgetButtonName =
            'dialog.screenshot_metadata.forget_missing_favorites';
        expect(
            screen.queryByRole('button', { name: forgetButtonName })
        ).toBeNull();

        view.rerender(
            <GalleryHarness
                images={[]}
                selectedFolder={SCREENSHOT_FAVORITES_FOLDER}
                onDeleteSelection={() => undefined}
                favorites={favorites}
            />
        );
        fireEvent.click(screen.getByRole('button', { name: forgetButtonName }));

        expect(onForgetMissing).toHaveBeenCalledTimes(1);
    });

    it('explains an empty favorites view and how many favorites are missing', () => {
        render(
            <GalleryHarness
                images={[]}
                selectedFolder={SCREENSHOT_FAVORITES_FOLDER}
                onDeleteSelection={() => undefined}
                favorites={{ ...noFavorites, missingCount: 2 }}
            />
        );

        expect(
            screen.getByText('dialog.screenshot_metadata.empty_favorites')
        ).toBeTruthy();
        expect(
            screen.getByText('dialog.screenshot_metadata.favorites_missing:2')
        ).toBeTruthy();
    });
});

describe('ScreenshotGalleryView timeline and albums', () => {
    beforeEach(() => {
        HTMLElement.prototype.scrollIntoView = mocks.scrollIntoView;
    });

    afterEach(() => {
        cleanup();
        mocks.visibleRows = [];
    });

    it('lists timeline, worlds and people above the folder tree', () => {
        const onSelectFolder = vi.fn();
        render(
            <GalleryHarness
                images={[]}
                selectedFolder={julyFolder}
                onDeleteSelection={() => undefined}
                onSelectFolder={onSelectFolder}
            />
        );

        for (const name of ['timeline', 'worlds', 'people']) {
            fireEvent.click(
                screen.getByRole('button', {
                    name: new RegExp(`dialog\\.screenshot_metadata\\.${name}`)
                })
            );
        }

        expect(onSelectFolder.mock.calls).toEqual([
            [SCREENSHOT_TIMELINE_FOLDER],
            [SCREENSHOT_WORLDS_FOLDER],
            [SCREENSHOT_PEOPLE_FOLDER]
        ]);
    });

    it('labels each capture day in the timeline', () => {
        mocks.visibleRows = [
            {
                key: 'section-0',
                top: 0,
                items: [],
                section: { key: '2026-07-04', label: 'July 4, 2026', count: 3 }
            },
            { key: 'row-0', top: 40, items: galleryImages }
        ];
        render(
            <GalleryHarness
                images={galleryImages}
                selectedFolder={SCREENSHOT_TIMELINE_FOLDER}
                onDeleteSelection={() => undefined}
            />
        );

        expect(screen.getByText('July 4, 2026')).toBeTruthy();
        expect(screen.getByText(galleryImages[0].path)).toBeTruthy();
    });

    it('opens the screenshots of a world album', () => {
        const world: ScreenshotFacet = {
            id: 'wrld_pier',
            name: 'Night Pier',
            count: 4,
            lastCapturedAtMs: 1,
            coverPath: 'C:\\VRChat\\2026-07\\a.png'
        };
        const onOpen = vi.fn();
        render(
            <GalleryHarness
                images={[]}
                selectedFolder={SCREENSHOT_WORLDS_FOLDER}
                onDeleteSelection={() => undefined}
                albums={{ ...noAlbums, worlds: [world], onOpen }}
            />
        );

        expect(
            screen.getByText('dialog.screenshot_metadata.world_album_count:1')
        ).toBeTruthy();
        fireEvent.click(screen.getByRole('button', { name: /Night Pier/ }));

        expect(onOpen).toHaveBeenCalledWith('world', world);
    });

    it('explains an empty people view', () => {
        render(
            <GalleryHarness
                images={[]}
                selectedFolder={SCREENSHOT_PEOPLE_FOLDER}
                onDeleteSelection={() => undefined}
            />
        );

        expect(
            screen.getByText('dialog.screenshot_metadata.empty_albums')
        ).toBeTruthy();
    });
});
