import { create } from 'zustand';

type UserNicknameState = {
    nicknameByUserId: Record<string, string>;
    replaceMemos(rows: readonly { userId: string; memo: string }[]): void;
    setMemo(userId: string, memo: string): void;
};

function nicknameFromMemo(memo: string) {
    return memo.split('\n', 1)[0].trim();
}

export const useUserNicknameStore = create<UserNicknameState>((set) => ({
    nicknameByUserId: {},
    replaceMemos(rows) {
        set({
            nicknameByUserId: Object.fromEntries(
                rows.map((row) => [row.userId, nicknameFromMemo(row.memo)])
            )
        });
    },
    setMemo(userId, memo) {
        set((state) => ({
            nicknameByUserId: {
                ...state.nicknameByUserId,
                [userId]: nicknameFromMemo(memo)
            }
        }));
    }
}));
