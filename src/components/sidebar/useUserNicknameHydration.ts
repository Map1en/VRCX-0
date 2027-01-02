import { useEffect } from 'react';

import memoPersistenceRepository from '@/repositories/memoPersistenceRepository';
import { useUserNicknameStore } from '@/state/userNicknameStore';

export function useUserNicknameHydration() {
    useEffect(() => {
        memoPersistenceRepository
            .getAllUserMemos()
            .then(useUserNicknameStore.getState().replaceMemos)
            .catch((error: unknown) => {
                console.warn('[UserNickname] Failed to load', error);
            });
    }, []);
}
