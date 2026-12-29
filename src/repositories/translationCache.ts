import type { TranslationDetailedResult } from '@/services/translationService';

const STORE = 'translations';
const encoder = new TextEncoder();
const STAMP_BYTES = 12;
const UTF16 = 1;
const DEFLATED = 2;

let database: Promise<IDBDatabase> | undefined;

function openCache() {
    if (!database) {
        database = new Promise<IDBDatabase>((resolve, reject) => {
            const request = indexedDB.open('vrcx-0-translations', 1);
            request.onupgradeneeded = () =>
                request.result.createObjectStore(STORE);
            request.onsuccess = () => {
                const db = request.result;
                db.onversionchange = () => {
                    db.close();
                    database = undefined;
                };
                db.onclose = () => {
                    database = undefined;
                };
                resolve(db);
            };
            request.onerror = () => reject(request.error);
        }).catch((error) => {
            database = undefined;
            throw error;
        });
    }
    return database;
}

export async function translationCacheKey(slot: string, content: string) {
    const [key, stamp] = await Promise.all(
        [slot, content].map((value) =>
            crypto.subtle.digest('SHA-256', encoder.encode(value))
        )
    );
    return {
        key: key.slice(0, 16),
        stamp: new Uint8Array(stamp, 0, STAMP_BYTES)
    };
}

export type TranslationCacheKey = Awaited<
    ReturnType<typeof translationCacheKey>
>;

// One record per account and entity. Only a fingerprint of the source and
// translation settings is stored before the flags byte and language\0text.
export async function encodeTranslation(
    stamp: Uint8Array,
    entry: TranslationDetailedResult
) {
    const content = (entry.detectedSourceLang ?? '') + '\0' + entry.text;
    let data = encoder.encode(content);
    let flags = 0;
    if (content.length * 2 < data.length) {
        const units = new Uint16Array(content.length);
        for (let i = 0; i < content.length; i++) {
            units[i] = content.charCodeAt(i);
        }
        data = new Uint8Array(units.buffer);
        flags = UTF16;
    }
    if (data.length >= 16 && typeof CompressionStream !== 'undefined') {
        const stream = new Blob([data])
            .stream()
            .pipeThrough(new CompressionStream('deflate-raw'));
        const compressed = await new Response(stream).arrayBuffer();
        if (compressed.byteLength < data.length) {
            data = new Uint8Array(compressed);
            flags |= DEFLATED;
        }
    }
    const record = new Uint8Array(STAMP_BYTES + 1 + data.length);
    record.set(stamp);
    record[STAMP_BYTES] = flags;
    record.set(data, STAMP_BYTES + 1);
    return record.buffer;
}

export async function decodeTranslation(
    stamp: Uint8Array,
    record: ArrayBuffer
) {
    const bytes = new Uint8Array(record);
    if (stamp.some((value, index) => bytes[index] !== value)) return null;
    const flags = bytes[STAMP_BYTES];
    if (flags > (UTF16 | DEFLATED)) return null;
    let data = record.slice(STAMP_BYTES + 1);
    if (flags & DEFLATED) {
        const stream = new Blob([data])
            .stream()
            .pipeThrough(new DecompressionStream('deflate-raw'));
        data = await new Response(stream).arrayBuffer();
    }
    const encoding = flags & UTF16 ? 'utf-16le' : 'utf-8';
    const content = new TextDecoder(encoding, { fatal: true }).decode(data);
    const separator = content.indexOf('\0');
    if (separator < 0 || separator === content.length - 1) return null;
    return {
        detectedSourceLang: content.slice(0, separator) || null,
        text: content.slice(separator + 1)
    };
}

export async function readTranslation({ key, stamp }: TranslationCacheKey) {
    const db = await openCache();
    const record = await new Promise<ArrayBuffer | undefined>(
        (resolve, reject) => {
            const request = db.transaction(STORE).objectStore(STORE).get(key);
            request.onsuccess = () => resolve(request.result);
            request.onerror = () => reject(request.error);
        }
    );
    return record && decodeTranslation(stamp, record);
}

export async function writeTranslation(
    { key, stamp }: TranslationCacheKey,
    entry: TranslationDetailedResult
) {
    const [db, record] = await Promise.all([
        openCache(),
        encodeTranslation(stamp, entry)
    ]);
    return new Promise<void>((resolve, reject) => {
        const transaction = db.transaction(STORE, 'readwrite');
        transaction.oncomplete = () => resolve();
        transaction.onabort = () => reject(transaction.error);
        transaction.objectStore(STORE).put(record, key);
    });
}
