import { useState } from 'react';

import { FadeInImage } from '@/components/media/FadeInImage';
import { useWindowAway } from '@/lib/useWindowAway';
import { cn } from '@/lib/utils';
import type { InventoryItemRecord } from '@/repositories/vrchatMediaRepository';

import { resolveProfileDecorationAssetUrls } from '../userDialogProfileAppearance';

export function UserDialogProfileDecorationImage({
    item,
    className,
    imageClassName
}: {
    item: InventoryItemRecord | null | undefined;
    className?: string;
    imageClassName?: string;
}) {
    const { animatedUrl, staticUrl } = resolveProfileDecorationAssetUrls(item);
    const [failedAnimatedUrl, setFailedAnimatedUrl] = useState('');
    const [loadedAnimatedUrl, setLoadedAnimatedUrl] = useState('');
    const windowAway = useWindowAway();
    const showAnimation =
        Boolean(animatedUrl) &&
        failedAnimatedUrl !== animatedUrl &&
        !(windowAway && staticUrl);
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
                <FadeInImage
                    src={animatedUrl}
                    alt=""
                    data-profile-decoration-asset="animation"
                    loading="lazy"
                    decoding="async"
                    fallback={null}
                    className={cn('absolute inset-0 size-full', imageClassName)}
                    onLoad={() => {
                        setLoadedAnimatedUrl(animatedUrl);
                    }}
                    onError={() => {
                        setFailedAnimatedUrl(animatedUrl);
                    }}
                />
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
                        showAnimation &&
                            loadedAnimatedUrl === animatedUrl &&
                            'hidden',
                        imageClassName
                    )}
                />
            ) : null}
        </span>
    );
}
