// @vitest-environment jsdom
import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({ get: vi.fn(), set: vi.fn() }));
vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appLiveSubtitlesGet: mocks.get, appLiveSubtitlesSet: mocks.set }
}));

import { useSubtitleRule } from './useSubtitleRule';

const P = 'view.settings.vr.subtitles.history';
const other = { kind: 'world', value: 'wrld_a', label: '', keepHours: 1 };

function RuleHarness() {
    const rule = useSubtitleRule({ kind: 'user', id: 'usr_a', label: 'Ann' });
    return (
        <>
            {rule.menuLabel ? (
                <button type="button" onClick={rule.openDialog}>
                    {rule.menuLabel}
                </button>
            ) : null}
            {rule.dialog}
        </>
    );
}

function view(enabled: boolean, rules: unknown[] = [other]) {
    return {
        supported: true,
        settings: { hudSeconds: 6, history: { enabled, keepHours: 5, rules } }
    };
}

beforeEach(() => {
    vi.resetAllMocks();
    mocks.set.mockResolvedValue({});
});
afterEach(cleanup);

it('stays hidden while subtitles are not saved', async () => {
    mocks.get.mockResolvedValue(view(false));
    render(<RuleHarness />);
    await waitFor(() => expect(mocks.get).toHaveBeenCalled());
    expect(screen.queryByRole('button')).toBeNull();
});

it('adds a rule and leaves every other setting as it was', async () => {
    mocks.get.mockResolvedValue(view(true));
    render(<RuleHarness />);
    fireEvent.click(await screen.findByText(`${P}.rule_add_here`));
    fireEvent.click(await screen.findByText('common.actions.save'));
    await waitFor(() => expect(mocks.set).toHaveBeenCalled());
    const [saved, key] = mocks.set.mock.calls[0];
    expect(key).toBeNull();
    expect(saved).toEqual({
        hudSeconds: 6,
        history: {
            enabled: true,
            keepHours: 5,
            rules: [
                other,
                { kind: 'user', value: 'usr_a', label: 'Ann', keepHours: 720 }
            ]
        }
    });
});

it('removes only the rule of this user', async () => {
    const mine = { kind: 'user', value: 'usr_a', label: 'Ann', keepHours: 0 };
    mocks.get.mockResolvedValue(view(true, [mine, other]));
    render(<RuleHarness />);
    fireEvent.click(await screen.findByText(`${P}.rule_edit_here`));
    fireEvent.click(await screen.findByText(`${P}.rule_remove`));
    await waitFor(() => expect(mocks.set).toHaveBeenCalled());
    expect(mocks.set.mock.calls[0][0].history.rules).toEqual([other]);
});
