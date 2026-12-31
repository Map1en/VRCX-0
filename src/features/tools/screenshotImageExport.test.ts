import { expect, it } from 'vitest';

import {
    screenshotImageExports,
    screenshotLongEdge
} from './screenshotImageExport';

function available(resolution: string) {
    return screenshotImageExports(screenshotLongEdge(resolution))
        .filter((option) => !option.disabled)
        .map((option) => option.format);
}

it('offers only sizes smaller than the image, and all of them when its size is unknown', () => {
    expect(available('3840x2160')).toEqual([
        'png',
        'jpeg',
        'jpeg2560',
        'jpeg1920'
    ]);
    expect(available('1080x1920')).toEqual(['png', 'jpeg']);
    expect(available('')).toEqual([
        'png',
        'jpeg',
        'jpeg3840',
        'jpeg2560',
        'jpeg1920'
    ]);
});
