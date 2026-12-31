import { describe, expect, it } from 'vitest';

import {
    MAX_FEEDBACK_CONTACT_LENGTH,
    MAX_FEEDBACK_MESSAGE_LENGTH
} from '@/shared/constants/feedback';

import {
    composeFeedbackContent,
    useFeedbackDraftStore
} from './feedbackDraftStore';

const BACKEND_CONTENT_LIMIT = 2000;

describe('feedbackDraftStore', () => {
    it('appends the contact to the message', () => {
        expect(composeFeedbackContent(' Where is the feed? ', ' a@b.c ')).toBe(
            'Where is the feed?\n\nContact: a@b.c'
        );
    });

    it('sends only the message when the contact is blank', () => {
        expect(composeFeedbackContent('Where is the feed?', '  ')).toBe(
            'Where is the feed?'
        );
    });

    it('keeps the longest message and contact within the backend limit', () => {
        const content = composeFeedbackContent(
            'a'.repeat(MAX_FEEDBACK_MESSAGE_LENGTH),
            'b'.repeat(MAX_FEEDBACK_CONTACT_LENGTH)
        );
        expect(content.length).toBeLessThanOrEqual(BACKEND_CONTENT_LIMIT);
    });

    it('clears the message and contact after submitting', () => {
        const store = useFeedbackDraftStore.getState();
        store.setDraft('Where is the feed?');
        store.setContact('a@b.c');
        store.markSubmitted(1);
        expect(useFeedbackDraftStore.getState()).toMatchObject({
            draft: '',
            contact: '',
            thanksVisible: true
        });
    });
});
