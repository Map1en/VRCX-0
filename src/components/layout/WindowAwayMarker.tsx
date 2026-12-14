import { useEffect } from 'react';

import { useWindowAway } from '@/lib/useWindowAway';

export function WindowAwayMarker() {
    const windowAway = useWindowAway();
    useEffect(() => {
        document.documentElement.toggleAttribute(
            'data-window-away',
            windowAway
        );
        return () => {
            document.documentElement.removeAttribute('data-window-away');
        };
    }, [windowAway]);
    return null;
}
