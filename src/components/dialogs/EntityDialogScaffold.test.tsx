// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    copyTextToClipboard: vi.fn().mockResolvedValue(true)
}));

vi.mock('@/services/clipboardService', () => ({
    copyTextToClipboard: mocks.copyTextToClipboard
}));

import {
    EntityDialogTabContent,
    EntityDialogTabs,
    EntityRawJson
} from './EntityDialogScaffold';

describe('EntityRawJson', () => {
    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
    });

    it('omits top-level app fields while preserving nested external JSON', async () => {
        render(
            <EntityRawJson
                value={{
                    id: 'usr_1',
                    $trustLevel: 'User',
                    metadata: {
                        $remoteField: 'preserved',
                        visible: true
                    }
                }}
            />
        );

        expect(screen.queryByText(/trustLevel/)).toBeNull();

        fireEvent.click(screen.getByText('"metadata":'));
        expect(screen.getByText('"$remoteField":')).toBeTruthy();

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.copy' })
        );

        await waitFor(() => {
            expect(mocks.copyTextToClipboard).toHaveBeenCalledWith(
                JSON.stringify(
                    {
                        id: 'usr_1',
                        metadata: {
                            $remoteField: 'preserved',
                            visible: true
                        }
                    },
                    null,
                    2
                )
            );
        });
    });
});

describe('EntityDialogTabContent', () => {
    afterEach(() => {
        cleanup();
    });

    function renderTabs(activeTab: string, keptTabs: ReadonlySet<string>) {
        return (
            <EntityDialogTabs
                value={activeTab}
                onValueChange={vi.fn()}
                tabs={[
                    { value: 'info', label: 'Info' },
                    { value: 'groups', label: 'Groups' }
                ]}
                keptTabs={keptTabs}
            >
                <EntityDialogTabContent value="info">
                    <span>info panel</span>
                </EntityDialogTabContent>
                <EntityDialogTabContent value="groups">
                    <span>groups panel</span>
                </EntityDialogTabContent>
            </EntityDialogTabs>
        );
    }

    it('keeps inactive panels mounted only when they are listed as kept', () => {
        const view = render(renderTabs('groups', new Set(['groups'])));
        expect(screen.queryByText('info panel')).toBeNull();

        view.rerender(renderTabs('groups', new Set(['info', 'groups'])));
        expect(screen.getByText('info panel')).not.toBeNull();
        expect(screen.getByText('groups panel')).not.toBeNull();
    });
});

describe('EntityDialogTabs scrolling', () => {
    afterEach(cleanup);
    const tabs = [
        { value: 'info', label: 'Info' },
        { value: 'profile-history', label: 'Profile History' },
        { value: 'mutual', label: 'Mutual Friends' },
        { value: 'groups', label: 'Groups' },
        { value: 'avatars', label: 'Avatars' },
        { value: 'json', label: 'JSON' }
    ];
    it('scrolls overflowing tabs with the wheel and arrow controls and stops at each boundary', () => {
        render(
            <EntityDialogTabs
                value="info"
                onValueChange={vi.fn()}
                tabs={tabs}
            />
        );
        const list = screen.getByRole('tablist');
        Object.defineProperties(list, {
            clientWidth: { value: 200, configurable: true },
            scrollWidth: { value: 900, configurable: true }
        });
        fireEvent.scroll(list);
        const left = screen.getByRole('button', {
            name: 'accessibility.scroll_tabs_left'
        }) as HTMLButtonElement;
        const right = screen.getByRole('button', {
            name: 'accessibility.scroll_tabs_right'
        }) as HTMLButtonElement;
        expect(left.disabled).toBe(true);
        expect(right.disabled).toBe(false);
        fireEvent.click(right);
        expect(list.scrollLeft).toBeGreaterThan(0);
        expect(left.disabled).toBe(false);
        expect(fireEvent.wheel(list, { deltaY: 1000, cancelable: true })).toBe(
            false
        );
        expect(list.scrollLeft).toBe(700);
        expect(right.disabled).toBe(true);
        expect(fireEvent.wheel(list, { deltaY: 10, cancelable: true })).toBe(
            true
        );
        fireEvent.wheel(list, { deltaY: -1000, cancelable: true });
        expect(list.scrollLeft).toBe(0);
        expect(left.disabled).toBe(true);
    });
    it('reveals the selected tab when its value changes', () => {
        const view = render(
            <EntityDialogTabs
                value="info"
                onValueChange={vi.fn()}
                tabs={tabs}
            />
        );
        const last = screen.getByRole('tab', { name: 'JSON' });
        const reveal = vi.fn();
        Object.defineProperty(last, 'scrollIntoView', { value: reveal });
        view.rerender(
            <EntityDialogTabs
                value="json"
                onValueChange={vi.fn()}
                tabs={tabs}
            />
        );
        expect(reveal).toHaveBeenCalledWith({
            block: 'nearest',
            inline: 'nearest'
        });
    });
});
