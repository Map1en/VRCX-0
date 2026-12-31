import { create } from 'zustand';

import { FEEDBACK_SUBMIT_COOLDOWN_MS } from '@/shared/constants/feedback';

type FeedbackDraftStore = {
    draft: string;
    contact: string;
    submitting: boolean;
    thanksVisible: boolean;
    submittedAt: number | null;
    setDraft(draft: string): void;
    setContact(contact: string): void;
    setSubmitting(submitting: boolean): void;
    markSubmitted(submittedAt: number): void;
};

export const useFeedbackDraftStore = create<FeedbackDraftStore>((set) => ({
    draft: '',
    contact: '',
    submitting: false,
    thanksVisible: false,
    submittedAt: null,
    setDraft(draft: string) {
        set({ draft, thanksVisible: false });
    },
    setContact(contact: string) {
        set({ contact, thanksVisible: false });
    },
    setSubmitting(submitting: boolean) {
        set({ submitting });
    },
    markSubmitted(submittedAt: number) {
        set({ draft: '', contact: '', thanksVisible: true, submittedAt });
    }
}));

export function composeFeedbackContent(draft: string, contact: string): string {
    const message = draft.trim();
    const trimmedContact = contact.trim();
    return trimmedContact
        ? `${message}\n\nContact: ${trimmedContact}`
        : message;
}

export function feedbackCooldownRemainingMs(
    submittedAt: number | null,
    now: number
): number {
    if (submittedAt === null) {
        return 0;
    }
    return Math.max(0, submittedAt + FEEDBACK_SUBMIT_COOLDOWN_MS - now);
}
