import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
    RECAP_IMAGE_WARM_CONCURRENCY,
    releaseWarmedImages,
    warmImage
} from './annualRecapImages';

class FakeImage {
    static created: FakeImage[] = [];
    decoding = '';
    src = '';
    onload: (() => void) | null = null;
    onerror: (() => void) | null = null;

    constructor() {
        FakeImage.created.push(this);
    }

    decode(): Promise<void> {
        return Promise.resolve();
    }
}

async function flush(): Promise<void> {
    for (let index = 0; index < 10; index += 1) {
        await Promise.resolve();
    }
}

describe('warmImage', () => {
    beforeEach(() => {
        FakeImage.created = [];
        vi.stubGlobal('Image', FakeImage);
    });

    afterEach(() => {
        releaseWarmedImages();
        vi.unstubAllGlobals();
    });

    it('loads at most the concurrency limit of images at once', async () => {
        const total = RECAP_IMAGE_WARM_CONCURRENCY + 3;
        const done = Array.from({ length: total }, (_, index) =>
            warmImage(`https://example.test/${index}.png`)
        );
        await flush();
        expect(FakeImage.created).toHaveLength(RECAP_IMAGE_WARM_CONCURRENCY);

        FakeImage.created[0].onload?.();
        FakeImage.created[1].onerror?.();
        await flush();
        expect(FakeImage.created).toHaveLength(
            RECAP_IMAGE_WARM_CONCURRENCY + 2
        );

        for (let index = 2; index < total; index += 1) {
            await flush();
            FakeImage.created[index].onload?.();
        }
        await expect(Promise.all(done)).resolves.toBeDefined();
        expect(FakeImage.created).toHaveLength(total);
    });

    it('skips queued images after the warm cache is released', async () => {
        const total = RECAP_IMAGE_WARM_CONCURRENCY + 2;
        const done = Array.from({ length: total }, (_, index) =>
            warmImage(`https://example.test/${index}.png`)
        );
        await flush();
        releaseWarmedImages();
        for (const image of FakeImage.created) {
            image.onload?.();
        }
        await Promise.all(done);
        expect(FakeImage.created).toHaveLength(RECAP_IMAGE_WARM_CONCURRENCY);
    });
});
