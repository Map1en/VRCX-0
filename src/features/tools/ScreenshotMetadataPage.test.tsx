// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { MemoryRouter } from 'react-router';
import { afterEach, expect, it, vi } from 'vitest';

import {
    commands,
    type ScreenshotLibraryImage
} from '@/platform/tauri/bindings';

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
            appQueryScreenshots: vi.fn(),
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
        images
    }: {
        images: ScreenshotLibraryImage[];
    }) => (
        <output aria-label="Favorites">
            {images.map((image) => image.fileName).join(', ')}
        </output>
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

it('refreshes active search and favorites when an external folder is removed while idle', async () => {
    const folder = '/photos/archive';
    const photo: ScreenshotLibraryImage = {
        path: folder + '/photo.png',
        folderPath: folder,
        fileName: 'photo.png',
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
    };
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
