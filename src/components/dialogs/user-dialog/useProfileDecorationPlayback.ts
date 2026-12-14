import { useEffect, useState } from 'react';

import { useDecorationHover } from '@/components/ProfileDecorations';

export const PROFILE_DECORATION_INTRO_MS = 8000;

export function useProfileDecorationPlayback(profileId: string) {
    const [introEndedFor, setIntroEndedFor] = useState<string | null>(null);
    const decorationHover = useDecorationHover();

    useEffect(() => {
        const timer = setTimeout(
            () => setIntroEndedFor(profileId),
            PROFILE_DECORATION_INTRO_MS
        );
        return () => clearTimeout(timer);
    }, [profileId]);

    return {
        active: introEndedFor !== profileId || decorationHover.active,
        hoverProps: decorationHover.hoverProps
    };
}
