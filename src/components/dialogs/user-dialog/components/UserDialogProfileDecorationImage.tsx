import { useEffect, useState } from 'react';

import { FadeInImage } from '@/components/media/FadeInImage';
import { DECORATION_FADE_OUT_MS } from '@/components/ProfileDecorations';
import { useWindowAway } from '@/lib/useWindowAway';
import { cn } from '@/lib/utils';
import type { InventoryItemRecord } from '@/repositories/vrchatMediaRepository';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';

import { resolveProfileDecorationAssetUrls } from '../userDialogProfileAppearance';

export function UserDialogProfileDecorationImage({
    item,
    animated,
    className,
    imageClassName,
    staticResolution
}: {
    item: InventoryItemRecord | null | undefined;
    animated: boolean;
    className?: string;
    imageClassName?: string;
    staticResolution?: number;
}) {
    const assetUrls = resolveProfileDecorationAssetUrls(item);
    const { animatedUrl } = assetUrls;
    const staticUrl = staticResolution
        ? convertFileUrlToImageUrl(assetUrls.staticUrl, staticResolution)
        : assetUrls.staticUrl;
    const [failedAnimatedUrl, setFailedAnimatedUrl] = useState('');
    const [loadedAnimatedUrl, setLoadedAnimatedUrl] = useState('');
    const windowAway = useWindowAway();
    const animationUsable =
        Boolean(animatedUrl) && failedAnimatedUrl !== animatedUrl;
    const playing =
        animationUsable && (!staticUrl || (animated && !windowAway));
    const [fadingOut, setFadingOut] = useState(false);
    const [wasPlaying, setWasPlaying] = useState(playing);
    let fadeActive = fadingOut;
    if (wasPlaying !== playing) {
        fadeActive = !playing && animationUsable;
        setWasPlaying(playing);
        setFadingOut(fadeActive);
    }
    useEffect(() => {
        if (!fadingOut) {
            return undefined;
        }
        const timer = setTimeout(
            () => setFadingOut(false),
            DECORATION_FADE_OUT_MS
        );
        return () => clearTimeout(timer);
    }, [fadingOut]);
    const showAnimation = playing || fadeActive;
    if (!showAnimation && loadedAnimatedUrl) {
        setLoadedAnimatedUrl('');
    }
    if (!animatedUrl && !staticUrl) {
        return null;
    }

    return (
        <span
            aria-hidden="true"
            className={cn('pointer-events-none block', className)}
        >
            {showAnimation ? (
                <span
                    data-decoration-animation={playing ? 'on' : 'fading'}
                    className={cn(
                        'absolute inset-0',
                        !playing &&
                            'opacity-0 transition-opacity duration-500 ease-out'
                    )}
                >
                    <FadeInImage
                        src={animatedUrl}
                        alt=""
                        data-profile-decoration-asset="animation"
                        loading="lazy"
                        decoding="async"
                        fallback={null}
                        className={cn('size-full', imageClassName)}
                        onLoad={() => {
                            setLoadedAnimatedUrl(animatedUrl);
                        }}
                        onError={() => {
                            setFailedAnimatedUrl(animatedUrl);
                        }}
                    />
                </span>
            ) : null}
            {staticUrl ? (
                <FadeInImage
                    src={staticUrl}
                    alt=""
                    data-profile-decoration-asset="fallback"
                    loading="lazy"
                    decoding="async"
                    className={cn(
                        'size-full',
                        playing &&
                            loadedAnimatedUrl === animatedUrl &&
                            'hidden',
                        imageClassName
                    )}
                />
            ) : null}
        </span>
    );
}
