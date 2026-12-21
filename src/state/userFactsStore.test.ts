import { beforeEach, describe, expect, it } from 'vitest';

import { useUserFactsStore } from './userFactsStore';

function rustUser(overrides: Record<string, unknown> = {}) {
    return {
        id: 'usr_test',
        endpoint: 'api',
        displayName: 'Mirror User',
        updatedAt: 1767225600,
        ...overrides
    };
}

function manyUsers(count: number) {
    return Array.from({ length: count }, (_, index) =>
        rustUser({ id: `usr_${index}`, endpoint: 'api' })
    );
}

describe('userFactsStore', () => {
    beforeEach(() => {
        useUserFactsStore.getState().resetUserFacts();
    });

    it('mirrors Rust user objects verbatim and tracks ids by endpoint', () => {
        const store = useUserFactsStore.getState();
        const user = rustUser();

        store.replaceUserFacts([user]);

        const state = useUserFactsStore.getState();
        expect(state.usersByKey['api::usr_test']).toBe(user);
        expect(state.userIdsByEndpoint.api).toEqual(new Set(['usr_test']));

        const replacement = rustUser({ displayName: 'Mirror User v2' });
        store.replaceUserFacts([replacement]);

        const nextState = useUserFactsStore.getState();
        expect(nextState.usersByKey['api::usr_test']).toEqual(replacement);
    });

    it('keeps what was known about a non-friend when a partial record arrives', () => {
        const store = useUserFactsStore.getState();
        store.replaceUserFacts([
            rustUser({
                ageVerified: true,
                ageVerificationStatus: '18+',
                bio: 'hello',
                tags: ['language_eng']
            })
        ]);
        // A game log sighting only knows the name.
        store.replaceUserFacts([rustUser({ displayName: 'Renamed' })]);

        expect(
            useUserFactsStore.getState().usersByKey['api::usr_test']
        ).toMatchObject({
            displayName: 'Renamed',
            ageVerified: true,
            ageVerificationStatus: '18+',
            bio: 'hello',
            tags: ['language_eng']
        });

        // A field the record does carry still wins, clears included.
        store.replaceUserFacts([rustUser({ bio: '' })]);
        expect(
            useUserFactsStore.getState().usersByKey['api::usr_test']
        ).toMatchObject({ bio: '', ageVerificationStatus: '18+' });
    });

    it('takes friend records whole and never keeps an old friend flag', () => {
        const store = useUserFactsStore.getState();
        store.replaceUserFacts([rustUser({ isFriend: true, bio: 'old' })]);
        const friend = rustUser({ isFriend: true });
        store.replaceUserFacts([friend]);
        expect(useUserFactsStore.getState().usersByKey['api::usr_test']).toBe(
            friend
        );

        store.replaceUserFacts([rustUser({ bio: 'unfriended' })]);
        const fact = useUserFactsStore.getState().usersByKey['api::usr_test'];
        expect(fact?.isFriend).toBeUndefined();
        expect(useUserFactsStore.getState().order).toContain('api::usr_test');
    });

    it('evicts the least recently seen non-friend first', () => {
        const store = useUserFactsStore.getState();
        store.replaceUserFacts(manyUsers(1000));
        // usr_0 is seen again, so usr_1 is now the oldest.
        store.replaceUserFacts([rustUser({ id: 'usr_0' })]);
        store.replaceUserFacts([rustUser({ id: 'usr_new' })]);

        const state = useUserFactsStore.getState();
        expect(state.usersByKey['api::usr_0']).toBeDefined();
        expect(state.usersByKey['api::usr_1']).toBeUndefined();
        expect(state.order.length).toBe(1000);
    });

    it('converts a legacy timestamp while preserving the user facts', () => {
        useUserFactsStore
            .getState()
            .replaceUserFacts([
                rustUser({ updatedAt: '2026-01-01T00:00:00.250Z', bio: 'kept' })
            ]);
        expect(
            useUserFactsStore.getState().usersByKey['api::usr_test']
        ).toMatchObject({ updatedAt: 1767225600, bio: 'kept' });
    });

    it('keeps the stored object and state when only updatedAt changes', () => {
        const store = useUserFactsStore.getState();
        const user = rustUser({ $trustLevel: 'Known User', tags: ['a'] });
        store.replaceUserFacts([user]);
        const before = useUserFactsStore.getState();

        store.replaceUserFacts([
            rustUser({
                $trustLevel: 'Known User',
                tags: ['a'],
                updatedAt: 1767312000
            })
        ]);

        expect(useUserFactsStore.getState()).toBe(before);
        expect(before.usersByKey['api::usr_test']).toBe(user);
    });

    it('replaces only the users whose content changed', () => {
        const store = useUserFactsStore.getState();
        const unchanged = rustUser({ id: 'usr_same' });
        store.replaceUserFacts([
            unchanged,
            rustUser({ isFriend: true, id: 'usr_changed' })
        ]);

        const changed = rustUser({
            isFriend: true,
            id: 'usr_changed',
            displayName: 'Renamed',
            updatedAt: 1767312000
        });
        store.replaceUserFacts([
            rustUser({
                id: 'usr_same',
                updatedAt: 1767312000
            }),
            changed
        ]);

        const state = useUserFactsStore.getState();
        expect(state.usersByKey['api::usr_same']).toBe(unchanged);
        expect(state.usersByKey['api::usr_changed']).toBe(changed);
    });

    it('ignores empty arrays and skips entries without an id', () => {
        const store = useUserFactsStore.getState();

        const before = useUserFactsStore.getState();
        store.replaceUserFacts([]);
        expect(useUserFactsStore.getState()).toBe(before);

        const facts: unknown[] = [
            rustUser(),
            { endpoint: 'api', displayName: 'No Id' }
        ];
        store.replaceUserFacts(
            facts as Parameters<typeof store.replaceUserFacts>[0]
        );

        const state = useUserFactsStore.getState();
        expect(Object.keys(state.usersByKey)).toEqual(['api::usr_test']);
        expect(state.userIdsByEndpoint.api).toEqual(new Set(['usr_test']));
    });

    it('resets user facts on auth boundary changes', () => {
        useUserFactsStore.getState().replaceUserFacts([rustUser()]);

        useUserFactsStore.getState().resetUserFacts();

        expect(useUserFactsStore.getState().usersByKey).toEqual({});
        expect(useUserFactsStore.getState().userIdsByEndpoint).toEqual({});
        expect(useUserFactsStore.getState().order).toEqual([]);
    });

    it('evicts the oldest non-friend user once the non-friend capacity is exceeded', () => {
        const store = useUserFactsStore.getState();

        store.replaceUserFacts(manyUsers(1001));

        const state = useUserFactsStore.getState();
        expect(state.order.length).toBe(1000);
        expect(Object.keys(state.usersByKey).length).toBe(1000);
        expect(state.usersByKey['api::usr_0']).toBeUndefined();
        expect(state.usersByKey['api::usr_1000']).toBeDefined();
    });

    it('pins friends so they are never evicted even past capacity', () => {
        const store = useUserFactsStore.getState();
        const friend = rustUser({ id: 'usr_friend', isFriend: true });
        store.replaceUserFacts([friend]);

        store.replaceUserFacts(manyUsers(1001));

        const state = useUserFactsStore.getState();
        expect(state.usersByKey['api::usr_friend']).toBeDefined();
        expect(state.order).not.toContain('api::usr_friend');
    });

    it('removes evicted user ids from userIdsByEndpoint', () => {
        const store = useUserFactsStore.getState();

        store.replaceUserFacts(manyUsers(1001));

        const state = useUserFactsStore.getState();
        expect(state.userIdsByEndpoint.api.has('usr_0')).toBe(false);
        expect(state.userIdsByEndpoint.api.has('usr_1000')).toBe(true);
        expect(state.userIdsByEndpoint.api.size).toBe(1000);
    });
});
