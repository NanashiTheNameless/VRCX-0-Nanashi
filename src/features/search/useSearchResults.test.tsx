// @vitest-environment jsdom

import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

import { resetSearchPageState } from './searchPageStore';
import { useSearchResults } from './useSearchResults';

const { getGroups, getUsers, getWorlds, searchAvatars, toastAdd } = vi.hoisted(
    () => ({
        getGroups: vi.fn(),
        getUsers: vi.fn(),
        getWorlds: vi.fn(),
        searchAvatars: vi.fn(),
        toastAdd: vi.fn()
    })
);
vi.mock('@/repositories/vrchatSearchRepository', () => ({
    default: { getGroups, getUsers, getWorlds }
}));
vi.mock('@/repositories/avatarSearchProviderRepository', () => ({
    default: { search: searchAvatars }
}));
vi.mock('@/repositories/userProfileRepository', () => ({
    default: { normalize: (user: unknown) => user }
}));
vi.mock('@/repositories/worldProfileRepository', () => ({
    default: { normalize: (world: unknown) => world }
}));
vi.mock('@/services/toastService', () => ({ toast: { add: toastAdd } }));

const options = {
    activeTab: 'group' as const,
    avatarProviderEnabled: false,
    includeCommunityLabs: false,
    pageSizes: { user: 10, world: 10, avatar: 10, group: 20 },
    searchText: 'ocean',
    searchUserSortByLastLoggedIn: false,
    activeAvatarProviders: [],
    selectedWorldCategory: '',
    setPageSize: vi.fn(),
    setSearchText: vi.fn(),
    setSelectedWorldCategory: vi.fn(),
    worldCategories: []
};

beforeEach(() => {
    resetSearchPageState();
    vi.clearAllMocks();
});

describe('search page session', () => {
    it('keeps results and pagination on remount without searching again', async () => {
        getGroups.mockResolvedValue({
            json: [{ id: 'grp_ocean', name: 'Ocean' }]
        });
        const first = renderHook(() => useSearchResults(options));
        await act(async () => first.result.current.handleSearch());
        await act(async () => first.result.current.pagination.onNext());
        first.unmount();
        const restored = renderHook(() => useSearchResults(options));
        expect(restored.result.current.groupResults).toEqual([
            { id: 'grp_ocean', name: 'Ocean' }
        ]);
        expect(restored.result.current.pagination.page).toBe(2);
        expect(restored.result.current.hasGroupSearched).toBe(true);
        expect(getGroups).toHaveBeenCalledTimes(2);
        restored.unmount();
    });

    it('searches with the tab page size and restarts from the first page when it changes', async () => {
        getGroups.mockResolvedValue({ json: [{ id: 'grp_ocean' }] });
        const { result, unmount } = renderHook(() => useSearchResults(options));
        await act(async () => result.current.handleSearch());
        await act(async () => result.current.pagination.onNext());
        expect(getGroups).toHaveBeenLastCalledWith({
            n: 20,
            offset: 20,
            query: 'ocean'
        });

        await act(async () => result.current.pagination.onPageSizeChange(50));

        expect(options.setPageSize).toHaveBeenCalledWith('group', 50);
        expect(getGroups).toHaveBeenLastCalledWith({
            n: 50,
            offset: 0,
            query: 'ocean'
        });
        unmount();
    });

    it.each(['user', 'world', 'group'] as const)(
        'stays on the shown page and retries the next one when a %s page fails',
        async (activeTab) => {
            const search = {
                user: getUsers,
                world: getWorlds,
                group: getGroups
            }[activeTab];
            search
                .mockResolvedValueOnce({ json: [{ id: 'first_page' }] })
                .mockRejectedValueOnce(new Error('rate limited'))
                .mockResolvedValueOnce({ json: [{ id: 'second_page' }] });
            const pageSize = options.pageSizes[activeTab];
            const { result, unmount } = renderHook(() =>
                useSearchResults({ ...options, activeTab })
            );
            await act(async () => result.current.handleSearch());

            await act(async () => result.current.pagination.onNext());
            expect(toastAdd).toHaveBeenCalledOnce();
            expect(result.current.pagination.page).toBe(1);

            await act(async () => result.current.pagination.onNext());
            expect(search.mock.lastCall?.[0]).toMatchObject({
                offset: pageSize
            });
            expect(result.current.pagination.page).toBe(2);
            unmount();
        }
    );

    it('finishes an in-flight search while the page is unmounted', async () => {
        const response = Promise.withResolvers<{ json: { id: string }[] }>();
        getGroups.mockReturnValue(response.promise);
        const first = renderHook(() => useSearchResults(options));
        act(() => first.result.current.handleSearch());
        first.unmount();
        await act(async () => response.resolve({ json: [{ id: 'grp_late' }] }));
        const restored = renderHook(() => useSearchResults(options));
        expect(restored.result.current.groupResults).toEqual([
            { id: 'grp_late' }
        ]);
        expect(restored.result.current.isGroupLoading).toBe(false);
        restored.unmount();
    });

    it.each(['logout', 'owner change'] as const)(
        'clears state and ignores late responses on %s',
        async (change) => {
            useSessionStore.getState().setLoggedIn(true);
            const response = Promise.withResolvers<{
                json: { id: string }[];
            }>();
            getGroups.mockReturnValue(response.promise);
            const first = renderHook(() => useSearchResults(options));
            act(() => first.result.current.handleSearch());
            first.unmount();
            if (change === 'logout') {
                useSessionStore.getState().setLoggedIn(false);
            } else {
                useRuntimeStore
                    .getState()
                    .setAuthBootstrap({ currentUserId: 'usr_next' });
            }
            await act(async () =>
                response.resolve({ json: [{ id: 'grp_old' }] })
            );
            const restored = renderHook(() => useSearchResults(options));
            expect(restored.result.current.groupResults).toEqual([]);
            expect(restored.result.current.hasGroupSearched).toBe(false);
            expect(restored.result.current.isGroupLoading).toBe(false);
            restored.unmount();
        }
    );
});

it('cancels superseded and cleared avatar searches without accepting stale results', async () => {
    const first = Promise.withResolvers<{ avatars: { id: string }[] }>();
    searchAvatars
        .mockReturnValueOnce(first.promise)
        .mockResolvedValueOnce({ avatars: [{ id: 'avtr_current' }] });
    const { result, unmount } = renderHook(() =>
        useSearchResults({
            ...options,
            activeTab: 'avatar',
            avatarProviderEnabled: true,
            activeAvatarProviders: ['https://vrcove.st/api/vrcx/avatars']
        })
    );
    act(() => result.current.handleSearch());
    const firstSignal = searchAvatars.mock.calls[0][0].signal as AbortSignal;
    await act(async () => result.current.handleSearch());
    expect(firstSignal.aborted).toBe(true);
    await act(async () => first.resolve({ avatars: [{ id: 'avtr_stale' }] }));
    expect(result.current.avatarPageResults).toEqual([{ id: 'avtr_current' }]);
    act(() => result.current.handleClearSearch());
    expect((searchAvatars.mock.calls[1][0].signal as AbortSignal).aborted).toBe(
        true
    );
    expect(result.current.avatarPageResults).toEqual([]);
    expect(toastAdd).not.toHaveBeenCalled();
    unmount();
});

it('shows progressive merged avatars and preserves the chosen page when the final provider finishes', async () => {
    const pending = Promise.withResolvers<{ avatars: { id: string }[] }>();
    searchAvatars.mockReturnValue(pending.promise);
    const { result, unmount } = renderHook(() =>
        useSearchResults({
            ...options,
            activeTab: 'avatar',
            avatarProviderEnabled: true,
            activeAvatarProviders: ['https://example.test/search']
        })
    );
    act(() => result.current.handleSearch());
    const publish = searchAvatars.mock.lastCall![0].onResults as (
        avatars: { id: string }[]
    ) => void;
    const initial = Array.from({ length: 25 }, (_, index) => ({
        id: `avtr_${index}`
    }));
    act(() => publish(initial));
    expect(result.current.isAvatarLoading).toBe(true);
    expect(result.current.avatarPageResults).toEqual(initial.slice(0, 10));
    expect(result.current.pagination.show).toBe(true);
    act(() => result.current.pagination.onNext());
    expect(result.current.avatarPageResults).toEqual(initial.slice(10, 20));
    const complete = [...initial, { id: 'avtr_late' }];
    act(() => publish(complete));
    await act(async () => pending.resolve({ avatars: complete }));
    expect(result.current.pagination.page).toBe(2);
    expect(result.current.avatarPageResults).toEqual(initial.slice(10, 20));
    expect(result.current.isAvatarLoading).toBe(false);
    act(() => result.current.handleClearSearch());
    act(() => publish(complete));
    expect(result.current.avatarPageResults).toEqual([]);
    unmount();
});
