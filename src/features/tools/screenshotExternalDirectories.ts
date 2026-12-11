import type { ScreenshotExternalDirectory } from '@/platform/tauri/bindings';

export function activeScreenshotExternalDirectories(
    directories: readonly ScreenshotExternalDirectory[]
) {
    return directories.filter((directory) => !directory.overlapsPrimary);
}

export function screenshotExternalDirectoryForPath(
    path: string,
    directories: readonly ScreenshotExternalDirectory[] = []
) {
    return directories.find((directory) => {
        const windows = /^(?:[a-z]:[\\/]|\\\\)/i.test(directory.path);
        const normalize = (value: string) =>
            windows ? value.replaceAll('\\', '/').toLowerCase() : value;
        const root = normalize(directory.path).replace(/\/+$/, '');
        const file = normalize(path);
        return file === root || file.startsWith(root + '/');
    });
}
