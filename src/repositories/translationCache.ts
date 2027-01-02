import type { TranslationDetailedResult } from '@/services/translationService';

const STORE = 'translations';
const encoder = new TextEncoder();
const STAMP_BYTES = 12;
const UTF16 = 1;
const DEFLATED = 2;
const SHOW_ORIGINAL = 4;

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

type Slot = [endpoint: string, owner: string, entityId: string];

async function slotKey(slot: Slot) {
    const hash = await crypto.subtle.digest(
        'SHA-256',
        encoder.encode(JSON.stringify(slot))
    );
    return hash.slice(0, 16);
}

export async function translationCacheKey(slot: Slot, content: string) {
    const [key, stamp] = await Promise.all([
        slotKey(slot),
        crypto.subtle.digest('SHA-256', encoder.encode(content))
    ]);
    return {
        key,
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
    if (flags > (UTF16 | DEFLATED | SHOW_ORIGINAL)) return null;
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
        showOriginal: Boolean(flags & SHOW_ORIGINAL),
        detectedSourceLang: content.slice(0, separator) || null,
        text: content.slice(separator + 1)
    };
}

async function updateCache(action: (store: IDBObjectStore) => void) {
    const db = await openCache();
    return new Promise<void>((resolve, reject) => {
        const transaction = db.transaction(STORE, 'readwrite');
        transaction.oncomplete = () => resolve();
        transaction.onabort = () => reject(transaction.error);
        action(transaction.objectStore(STORE));
    });
}

export async function readTranslation({ key, stamp }: TranslationCacheKey) {
    let record: ArrayBuffer | undefined;
    await updateCache((store) => {
        const request = store.get(key);
        request.onsuccess = () => {
            if (!request.result) return;
            const bytes = new Uint8Array(request.result);
            if (stamp.some((value, index) => bytes[index] !== value)) {
                store.delete(key);
            } else {
                record = request.result;
            }
        };
    });
    return record && decodeTranslation(stamp, record);
}

export async function deleteTranslations(
    endpoint: string,
    owner: string,
    ids: string[]
) {
    if (!owner || !ids.length || typeof indexedDB === 'undefined') return;
    const keys = await Promise.all(
        ids.map((id) => slotKey([endpoint, owner, id]))
    );
    await updateCache((store) => {
        for (const key of keys) store.delete(key);
    });
}

export async function writeTranslation(
    { key, stamp }: TranslationCacheKey,
    entry: TranslationDetailedResult
) {
    const record = await encodeTranslation(stamp, entry);
    return updateCache((store) => store.put(record, key));
}

export async function setTranslationShowOriginal(
    { key, stamp }: TranslationCacheKey,
    showOriginal: boolean
) {
    return updateCache((store) => {
        const request = store.get(key);
        request.onsuccess = () => {
            if (!request.result) return;
            const bytes = new Uint8Array(request.result);
            if (stamp.some((value, index) => bytes[index] !== value)) return;
            const flags = bytes[STAMP_BYTES];
            if (Boolean(flags & SHOW_ORIGINAL) === showOriginal) return;
            bytes[STAMP_BYTES] = flags ^ SHOW_ORIGINAL;
            store.put(bytes.buffer, key);
        };
    });
}
