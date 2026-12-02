// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';

import { Tabs } from '@/ui/shadcn/tabs';

import type { SearchAvatarResult } from '../searchTypes';
import { SearchAvatarTabPanel } from './SearchTabPanels';
vi.mock('./SearchResultParts', () => ({
    AvatarCard: ({ avatar }: { avatar: { name: string } }) => (
        <div>{avatar.name}</div>
    ),
    SearchLoadingState: () => <div>Initial loading</div>,
    SearchEmptyState: () => <div>Empty</div>
}));
vi.mock('@/components/search/SearchPagination', () => ({
    SearchPagination: () => null
}));
afterEach(cleanup);
it('keeps received avatar cards visible while other providers are still searching', () => {
    render(
        <Tabs defaultValue="avatar">
            <SearchAvatarTabPanel
                isLoading
                results={[
                    {
                        id: 'avtr_fast',
                        name: 'Fast result'
                    } as SearchAvatarResult
                ]}
                pagination={{
                    show: true,
                    page: 1,
                    pageSize: 10,
                    prevDisabled: true,
                    nextDisabled: true,
                    onPrev: vi.fn(),
                    onNext: vi.fn(),
                    onPageSizeChange: vi.fn()
                }}
                searched
                avatarProviderConfigured
                onClear={vi.fn()}
                onConfigureAvatarProvider={vi.fn()}
            />
        </Tabs>
    );
    expect(screen.getByText('Fast result')).toBeTruthy();
    expect(screen.getByRole('status').textContent).toBe(
        'view.search.avatar.searching_providers'
    );
    expect(screen.queryByText('Initial loading')).toBeNull();
});
