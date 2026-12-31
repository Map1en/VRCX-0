// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import type { ReactNode } from 'react';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';

import {
    commands,
    type ScreenshotLibraryImage
} from '@/platform/tauri/bindings';
import { ContextMenu, ContextMenuTrigger } from '@/ui/shadcn/context-menu';

import { ScreenshotMetadataPage } from './ScreenshotMetadataPage';
import { SCREENSHOT_FAVORITES_FOLDER } from './screenshotMetadataValues';

const { translate, refreshGalleryTree } = vi.hoisted(() => ({
    translate: (key: string) => key,
    refreshGalleryTree: vi.fn()
}));

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: translate, i18n: { language: 'en' } })
}));

vi.mock('@/state/runtimeStore', () => ({
    useRuntimeStore: (select: (state: unknown) => unknown) =>
        select({
            hostCapabilities: { screenshotCache: { state: 'available' } },
            auth: {}
        })
}));

vi.mock('@/components/file-drop/useFileDropTarget', () => ({
    useFileDropTarget: () => false
}));

vi.mock('@/repositories/configRepository', () => ({
    default: { getString: vi.fn().mockResolvedValue('grid') }
}));

vi.mock('@/platform/tauri/bindings', async (importOriginal) => {
    const bindings =
        await importOriginal<typeof import('@/platform/tauri/bindings')>();
    return {
        ...bindings,
        commands: {
            ...bindings.commands,
            appGetFavoriteScreenshots: vi.fn(),
            appGetScreenshotExternalDirectories: vi.fn(),
            appGetScreenshotPeople: vi.fn().mockResolvedValue([]),
            appGetScreenshotWorlds: vi.fn().mockResolvedValue([]),
            appExportScreenshotImage: vi.fn(),
            appGetFileBase64: vi.fn(),
            appQueryScreenshots: vi.fn(),
            appSaveImageFile: vi.fn(),
            appRemoveScreenshotExternalDirectory: vi.fn()
        }
    };
});

vi.mock('./useScreenshotGalleryController', () => ({
    useScreenshotGalleryController: () => ({
        refreshGalleryTree,
        selectedGalleryFolder: SCREENSHOT_FAVORITES_FOLDER,
        visibleGalleryImages: []
    })
}));

vi.mock('./components/ScreenshotGalleryView', () => ({
    ScreenshotGalleryView: ({
        images,
        renderContextMenu
    }: {
        images: ScreenshotLibraryImage[];
        renderContextMenu: (image: ScreenshotLibraryImage) => ReactNode;
    }) => (
        <>
            <output aria-label="Favorites">
                {images.map((image) => image.fileName).join(', ')}
            </output>
            {images.map((image) => (
                <ContextMenu key={image.path}>
                    <ContextMenuTrigger data-testid={image.path} />
                    {renderContextMenu(image)}
                </ContextMenu>
            ))}
        </>
    )
}));

vi.mock('./components/ScreenshotSearchResultsView', () => ({
    ScreenshotSearchResultsView: ({
        images
    }: {
        images: ScreenshotLibraryImage[];
    }) => (
        <output aria-label="Search results">
            {images.map((image) => image.fileName).join(', ')}
        </output>
    )
}));

vi.mock('./components/ScreenshotMetadataSections', () => ({
    ScreenshotSearchResultBar: () => null,
    ScreenshotSearchControls: ({
        onScopeChange,
        onClearSearch
    }: {
        onScopeChange: (people: string[], worlds: string[]) => void;
        onClearSearch: () => void;
    }) => (
        <>
            <button onClick={() => onScopeChange([], ['wrld_example'])}>
                Search
            </button>
            <button onClick={onClearSearch}>Clear search</button>
        </>
    )
}));

afterEach(cleanup);

function libraryImage(folderPath: string, fileName: string) {
    return {
        path: `${folderPath}/${fileName}`,
        folderPath,
        fileName,
        sizeBytes: 1,
        modifiedAt: 0,
        createdAt: null,
        width: null,
        height: null,
        worldId: 'wrld_example',
        worldName: null,
        capturedAt: null,
        capturedAtMs: 1,
        metadata: null,
        error: null
    } satisfies ScreenshotLibraryImage;
}

it('saves the right-clicked image and offers delete only outside external folders', async () => {
    const own = libraryImage('/photos/main', 'own.png');
    const archived = libraryImage('/photos/archive', 'archived.png');
    vi.mocked(commands.appGetScreenshotExternalDirectories).mockResolvedValue([
        { path: '/photos/archive', online: true, overlapsPrimary: false }
    ]);
    vi.mocked(commands.appGetFavoriteScreenshots).mockResolvedValue({
        images: [own, archived],
        paths: [own.path, archived.path],
        missingCount: 0
    });
    vi.mocked(commands.appGetFileBase64).mockResolvedValue('aW1hZ2U=');
    vi.mocked(commands.appSaveImageFile).mockResolvedValue('/saved/own.png');
    const copy = 'dialog.screenshot_metadata';

    render(
        <MemoryRouter>
            <ScreenshotMetadataPage />
        </MemoryRouter>
    );

    fireEvent.contextMenu(await screen.findByTestId(own.path));
    expect(
        await screen.findByRole('menuitem', { name: `${copy}.delete_file` })
    ).toBeTruthy();
    fireEvent.click(
        screen.getByRole('menuitem', { name: `${copy}.save_image_as` })
    );
    await waitFor(() =>
        expect(commands.appSaveImageFile).toHaveBeenCalledWith(
            'own.png',
            'aW1hZ2U='
        )
    );
    expect(commands.appGetFileBase64).toHaveBeenCalledWith(own.path);
    await waitFor(() => expect(screen.queryByRole('menu')).toBeNull());

    fireEvent.contextMenu(screen.getByTestId(archived.path));
    expect(
        await screen.findByRole('menuitem', { name: `${copy}.save_image_as` })
    ).toBeTruthy();
    expect(
        screen.queryByRole('menuitem', { name: `${copy}.delete_file` })
    ).toBeNull();
});

it('exports the right-clicked image in the chosen format', async () => {
    const own = libraryImage('/photos/main', 'own.png');
    vi.mocked(commands.appGetScreenshotExternalDirectories).mockResolvedValue(
        []
    );
    vi.mocked(commands.appGetFavoriteScreenshots).mockResolvedValue({
        images: [own],
        paths: [own.path],
        missingCount: 0
    });
    vi.mocked(commands.appExportScreenshotImage).mockResolvedValue(null);
    const copy = 'dialog.screenshot_metadata.export_image';

    render(
        <MemoryRouter>
            <ScreenshotMetadataPage />
        </MemoryRouter>
    );

    fireEvent.contextMenu(await screen.findByTestId(own.path));
    fireEvent.click(
        await screen.findByRole('menuitem', { name: `${copy}.title` })
    );
    fireEvent.click(
        await screen.findByRole('menuitem', { name: `${copy}.original_jpeg` })
    );

    await waitFor(() =>
        expect(commands.appExportScreenshotImage).toHaveBeenCalledWith(
            own.path,
            'jpeg'
        )
    );
});

it('refreshes active search and favorites when an external folder is removed while idle', async () => {
    const folder = '/photos/archive';
    const photo = libraryImage(folder, 'photo.png');
    let removed = false;
    vi.mocked(commands.appRemoveScreenshotExternalDirectory).mockImplementation(
        async () => {
            removed = true;
            return 'updated';
        }
    );
    vi.mocked(commands.appGetScreenshotExternalDirectories).mockImplementation(
        async () =>
            removed
                ? []
                : [{ path: folder, online: true, overlapsPrimary: false }]
    );
    vi.mocked(commands.appGetFavoriteScreenshots).mockImplementation(
        async () => ({
            images: removed ? [] : [photo],
            paths: [photo.path],
            missingCount: 0
        })
    );
    vi.mocked(commands.appQueryScreenshots).mockImplementation(async () => ({
        images: removed ? [] : [photo],
        total: removed ? 0 : 1,
        withoutPeople: 0
    }));

    render(
        <MemoryRouter>
            <ScreenshotMetadataPage />
        </MemoryRouter>
    );
    await waitFor(() =>
        expect(screen.getByLabelText('Favorites').textContent).toBe('photo.png')
    );

    fireEvent.click(screen.getByRole('button', { name: 'Search' }));
    await waitFor(() =>
        expect(commands.appQueryScreenshots).toHaveBeenCalledTimes(1)
    );
    await waitFor(() =>
        expect(screen.getByLabelText('Search results').textContent).toBe(
            'photo.png'
        )
    );

    const copy = 'dialog.screenshot_metadata.external_directories';
    fireEvent.click(screen.getByRole('button', { name: copy + '.title' }));
    fireEvent.click(
        await screen.findByRole('button', { name: copy + '.remove_directory' })
    );
    await waitFor(() =>
        expect(screen.getByLabelText('Search results').textContent).toBe('')
    );
    expect(commands.appQueryScreenshots).toHaveBeenCalledTimes(2);
    expect(commands.appGetFavoriteScreenshots).toHaveBeenCalledTimes(2);
    expect(refreshGalleryTree).toHaveBeenCalledOnce();

    fireEvent.click(
        screen.getByRole('button', { name: 'common.actions.close' })
    );
    fireEvent.click(screen.getByRole('button', { name: 'Clear search' }));
    expect(screen.getByLabelText('Favorites').textContent).toBe('');
});
