import { create } from 'zustand';

import { userFactKey, type UserFact } from '@/domain/users/userFacts';
import { epochSecondsFromValue } from '@/shared/utils/displayTimeZone';
import { structuralEqual } from '@/shared/utils/structuralEqual';
import { evictOverflow } from '@/state/storeEviction';

type UserFactInput = Omit<Partial<UserFact>, 'endpoint' | 'id' | 'updatedAt'> &
    Record<string, unknown> & {
        endpoint?: string;
        id?: string;
        updatedAt?: string | number;
        userId?: string;
    };

interface UserFactsStoreState {
    usersByKey: Record<string, UserFact>;
    userIdsByEndpoint: Record<string, Set<string>>;
    order: string[];
    replaceUserFacts: (users: UserFactInput[] | null | undefined) => void;
    resetUserFacts: () => void;
}

const USER_FACTS_NON_FRIEND_CAPACITY = 1000;

const initialState: Pick<
    UserFactsStoreState,
    'usersByKey' | 'userIdsByEndpoint' | 'order'
> = {
    usersByKey: {},
    userIdsByEndpoint: {},
    order: []
};

function text(value: string | undefined): string {
    return value?.trim() ?? '';
}

function endpointFromKey(key: string): string {
    return key.split('::')[0] || 'default';
}

function isUserFactInput(value: unknown): value is UserFactInput {
    return Boolean(
        value &&
        typeof value === 'object' &&
        !Array.isArray(value) &&
        (!('endpoint' in value) ||
            value.endpoint === undefined ||
            typeof value.endpoint === 'string') &&
        (!('id' in value) ||
            value.id === undefined ||
            typeof value.id === 'string') &&
        (!('updatedAt' in value) ||
            value.updatedAt === undefined ||
            typeof value.updatedAt === 'string' ||
            typeof value.updatedAt === 'number') &&
        (!('userId' in value) ||
            value.userId === undefined ||
            typeof value.userId === 'string')
    );
}

function isStoredUserFact(
    user: UserFactInput,
    key: string,
    userId: string
): user is UserFactInput & UserFact {
    return (
        typeof user.id === 'string' &&
        user.id.trim() === userId &&
        typeof user.endpoint === 'string' &&
        user.endpoint.trim() === endpointFromKey(key) &&
        typeof user.updatedAt === 'number'
    );
}

function toUserFact(user: UserFactInput, key: string): UserFact | null {
    const userId = text(user.id ?? user.userId);
    if (!userId) {
        return null;
    }
    if (isStoredUserFact(user, key, userId)) {
        return user;
    }
    const {
        endpoint: _endpoint,
        id: _id,
        updatedAt,
        userId: _userId,
        ...rest
    } = user;
    return {
        ...rest,
        id: userId,
        endpoint: endpointFromKey(key),
        updatedAt:
            epochSecondsFromValue(updatedAt) ?? Math.floor(Date.now() / 1000)
    };
}

// The backend only keeps facts for friends and the signed-in user, so every
// record about anyone else carries just the fields that one response had (a
// game log sighting has no age verification, bio or tags). Fill the gaps from
// what was known before, so details such as an 18+ badge do not vanish each
// time a partial record arrives. Fields the record does carry still win,
// including deliberate clears. Friendship flags always come from the record.
function mergeNonFriendFact(
    previous: UserFact | undefined,
    next: UserFact
): UserFact {
    if (!previous || next.isFriend || next.isCurrentUser) {
        return next;
    }
    const {
        isFriend: _isFriend,
        isCurrentUser: _isCurrentUser,
        ...kept
    } = previous;
    return { ...kept, ...next };
}

function sameUserFactContent(left: UserFact, right: UserFact): boolean {
    const { updatedAt: _leftUpdatedAt, ...leftContent } = left;
    const { updatedAt: _rightUpdatedAt, ...rightContent } = right;
    return structuralEqual(leftContent, rightContent);
}

export const useUserFactsStore = create<UserFactsStoreState>((set) => ({
    ...initialState,
    replaceUserFacts(users) {
        const list = Array.isArray(users) ? users.filter(isUserFactInput) : [];
        set((state) => {
            if (list.length === 0) {
                return state;
            }
            let usersByKey = state.usersByKey;
            let userIdsByEndpoint = state.userIdsByEndpoint;
            let order = state.order;
            let changed = false;
            for (const user of list) {
                const key = userFactKey(user.endpoint, user.id ?? user.userId);
                if (!key) {
                    continue;
                }
                const userFact = toUserFact(user, key);
                if (!userFact) {
                    continue;
                }
                const previous = usersByKey[key];
                const merged = mergeNonFriendFact(previous, userFact);
                const next =
                    previous && sameUserFactContent(previous, merged)
                        ? previous
                        : merged;
                if (
                    next === previous &&
                    (next.isFriend || order.at(-1) === key)
                ) {
                    continue;
                }
                if (!changed) {
                    usersByKey = { ...usersByKey };
                    userIdsByEndpoint = { ...userIdsByEndpoint };
                    order = [...order];
                    changed = true;
                }
                const isNew = !previous;
                usersByKey[key] = next;
                const endpoint = endpointFromKey(key);
                if (isNew) {
                    if (!userIdsByEndpoint[endpoint]) {
                        userIdsByEndpoint[endpoint] = new Set();
                    }
                    userIdsByEndpoint[endpoint].add(next.id);
                }
                if (!next.isFriend) {
                    // Recently seen users go to the back, so players still
                    // around are the last to be evicted.
                    const index = isNew ? -1 : order.indexOf(key);
                    if (index !== -1) {
                        order.splice(index, 1);
                    }
                    order.push(key);
                }
            }
            if (!changed) {
                return state;
            }
            for (const evictedKey of evictOverflow(
                order,
                USER_FACTS_NON_FRIEND_CAPACITY
            )) {
                const evicted = usersByKey[evictedKey];
                if (evicted?.isFriend) {
                    continue;
                }
                delete usersByKey[evictedKey];
                userIdsByEndpoint[endpointFromKey(evictedKey)]?.delete(
                    evicted?.id ?? ''
                );
            }
            const nextState = {
                usersByKey,
                userIdsByEndpoint,
                order
            };
            return nextState;
        });
    },
    resetUserFacts() {
        set(initialState);
    }
}));

export type { UserFactsStoreState };
