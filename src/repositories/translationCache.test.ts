import { describe, expect, it } from 'vitest';

import {
    decodeTranslation,
    encodeTranslation,
    translationCacheKey
} from './translationCache';

describe('translation cache records', () => {
    it.each([
        { detectedSourceLang: null, text: 'Hi!' },
        { detectedSourceLang: 'en', text: '你好世界，欢迎来到这个世界🌸' },
        { detectedSourceLang: 'ja', text: 'Hello, world!\n'.repeat(80) },
        { detectedSourceLang: 'ko', text: '风吹过海面。\n'.repeat(60) }
    ])('round-trips text from $detectedSourceLang', async (entry) => {
        const { stamp } = await translationCacheKey('account/user', 'variant');
        const record = await encodeTranslation(stamp, entry);
        const content = (entry.detectedSourceLang ?? '') + '\0' + entry.text;
        const raw = Math.min(
            content.length * 2,
            new TextEncoder().encode(content).byteLength
        );
        expect(record.byteLength).toBeLessThanOrEqual(stamp.length + 1 + raw);
        if (raw > 500) expect(record.byteLength).toBeLessThan(raw / 2);
        await expect(decodeTranslation(stamp, record)).resolves.toEqual(entry);
    });

    it('replaces an entity in place and rejects outdated content', async () => {
        const original = await translationCacheKey('account/user', 'first');
        const changed = await translationCacheKey('account/user', 'second');
        const other = await translationCacheKey('another/user', 'first');
        expect(new Uint8Array(original.key)).toEqual(
            new Uint8Array(changed.key)
        );
        expect(new Uint8Array(original.key)).not.toEqual(
            new Uint8Array(other.key)
        );
        const record = await encodeTranslation(original.stamp, {
            text: 'hi',
            detectedSourceLang: null
        });
        await expect(
            decodeTranslation(changed.stamp, record)
        ).resolves.toBeNull();
    });
});
