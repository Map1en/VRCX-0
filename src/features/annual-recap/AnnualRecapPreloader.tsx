import { useEffect, useState } from 'react';

import type { AnnualRecapView } from '@/platform/tauri/bindings';

import { useImagesSettled } from './annualRecapImages';
import { warmRecapMusic } from './AnnualRecapMusic';
import { useAnnualRecapStore } from './annualRecapStore';
import { useRecapAssets } from './useRecapAssets';

const SOURCE_WAIT_MAX_MS = 60_000;
const ASSET_WARM_MAX_MS = 3 * 60_000;
const USER_WAIT_MAX_MS = 5_000;
const MUSIC_WARM_MAX_MS = 60_000;

export function AnnualRecapPreloader({
    data,
    userWaiting
}: {
    data: AnnualRecapView;
    userWaiting: boolean;
}) {
    const assets = useRecapAssets(data);
    const [sourceWaitOver, setSourceWaitOver] = useState(false);
    const [userWaitOver, setUserWaitOver] = useState(false);
    const imagesReady = useImagesSettled(
        assets.imageUrls,
        sourceWaitOver || (assets.sourcesKnown && assets.photosKnown),
        { minMs: 0, maxMs: ASSET_WARM_MAX_MS }
    );
    const [musicSettled, setMusicSettled] = useState(false);
    const setAssetsReady = useAnnualRecapStore((state) => state.setAssetsReady);

    useEffect(() => {
        const timer = globalThis.setTimeout(() => {
            setSourceWaitOver(true);
        }, SOURCE_WAIT_MAX_MS);
        return () => {
            globalThis.clearTimeout(timer);
        };
    }, []);

    useEffect(() => {
        if (!userWaiting) {
            return undefined;
        }
        const timer = globalThis.setTimeout(() => {
            setUserWaitOver(true);
        }, USER_WAIT_MAX_MS);
        return () => {
            globalThis.clearTimeout(timer);
        };
    }, [userWaiting]);

    useEffect(() => {
        let active = true;
        const settle = () => {
            if (active) {
                setMusicSettled(true);
            }
        };
        const timer = globalThis.setTimeout(settle, MUSIC_WARM_MAX_MS);
        void warmRecapMusic(() => active, settle).then(settle);
        return () => {
            active = false;
            globalThis.clearTimeout(timer);
        };
    }, []);

    useEffect(() => {
        if (userWaitOver || (imagesReady && musicSettled)) {
            setAssetsReady(true);
        }
    }, [imagesReady, musicSettled, setAssetsReady, userWaitOver]);

    return null;
}
