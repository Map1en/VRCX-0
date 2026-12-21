import { beforeEach, describe, expect, it } from 'vitest';

import type { UserGroupsOverviewGroup } from '@/platform/tauri/bindings';
import { useFeedbackDraftStore } from '@/state/feedbackDraftStore';

import {
    filterModerationGroups,
    prefillGroupModerationFeedback
} from './GroupModerationPage';

function group(groupId: string, name: string): UserGroupsOverviewGroup {
    return {
        groupId,
        name,
        shortCode: null,
        iconUrl: null,
        memberCount: null,
        privacy: null,
        permissions: []
    };
}

describe('GroupModerationPage', () => {
    beforeEach(() => {
        useFeedbackDraftStore.getState().setDraft('');
    });

    it('filters the rail by group name, falling back to the group id', () => {
        const groups = [group('grp_1', 'Midnight Lounge'), group('grp_2', '')];

        expect(filterModerationGroups(groups, ' lounge ')).toEqual([groups[0]]);
        expect(filterModerationGroups(groups, 'grp_2')).toEqual([groups[1]]);
        expect(filterModerationGroups(groups, '')).toBe(groups);
    });

    it('starts the feedback draft with the feature name without replacing a draft in progress', () => {
        prefillGroupModerationFeedback();
        expect(useFeedbackDraftStore.getState().draft).toBe(
            'Group moderation: '
        );

        useFeedbackDraftStore.getState().setDraft('Unrelated idea');
        prefillGroupModerationFeedback();
        expect(useFeedbackDraftStore.getState().draft).toBe('Unrelated idea');
    });
});
