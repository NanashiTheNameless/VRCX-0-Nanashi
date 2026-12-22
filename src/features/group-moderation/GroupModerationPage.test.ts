import { describe, expect, it } from 'vitest';

import type { UserGroupsOverviewGroup } from '@/platform/tauri/bindings';

import { filterModerationGroups } from './GroupModerationPage';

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
    it('filters the rail by group name, falling back to the group id', () => {
        const groups = [group('grp_1', 'Midnight Lounge'), group('grp_2', '')];

        expect(filterModerationGroups(groups, ' lounge ')).toEqual([groups[0]]);
        expect(filterModerationGroups(groups, 'grp_2')).toEqual([groups[1]]);
        expect(filterModerationGroups(groups, '')).toBe(groups);
    });
});
