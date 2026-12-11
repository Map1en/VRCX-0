import { expect, it } from 'vitest';

import {
    activeScreenshotExternalDirectories,
    screenshotExternalDirectoryForPath
} from './screenshotExternalDirectories';

it('leaves out external folders that overlap the VRChat photos folder', () => {
    const archive = {
        path: 'D:\\Archive',
        online: true,
        overlapsPrimary: false
    };
    const overlapping = {
        path: 'D:\\VRChat',
        online: true,
        overlapsPrimary: true
    };
    const active = activeScreenshotExternalDirectories([archive, overlapping]);

    expect(active).toEqual([archive]);
    expect(screenshotExternalDirectoryForPath('d:/archive/a.png', active)).toBe(
        archive
    );
    expect(
        screenshotExternalDirectoryForPath('D:\\VRChat\\a.png', active)
    ).toBeUndefined();
});
