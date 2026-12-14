import { useSyncExternalStore } from 'react';

function subscribe(onChange: () => void): () => void {
    document.addEventListener('visibilitychange', onChange);
    window.addEventListener('focus', onChange);
    window.addEventListener('blur', onChange);
    return () => {
        document.removeEventListener('visibilitychange', onChange);
        window.removeEventListener('focus', onChange);
        window.removeEventListener('blur', onChange);
    };
}

function isWindowAway(): boolean {
    return document.hidden || !document.hasFocus();
}

export function useWindowAway(): boolean {
    return useSyncExternalStore(subscribe, isWindowAway);
}
