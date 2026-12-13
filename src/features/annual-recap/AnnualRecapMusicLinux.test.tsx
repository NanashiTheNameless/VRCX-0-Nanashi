// @vitest-environment jsdom

import { cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { commands } from '@/platform/tauri/bindings';

import { useRecapMusicTracks } from './AnnualRecapMusic';

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appAnnualRecapMusicPrepare: vi.fn(),
        appAnnualRecapMusicRelease: vi.fn(() => Promise.resolve())
    }
}));

vi.mock('@/state/runtimeStore', () => ({
    useRuntimeStore: {
        getState: () => ({ hostCapabilities: { platform: 'linux' } })
    }
}));

const prepare = vi.mocked(commands.appAnnualRecapMusicPrepare);

describe('annual recap music on Linux', () => {
    let audio: ReturnType<typeof vi.fn>;

    beforeEach(() => {
        prepare.mockReset();
        audio = vi.fn();
        vi.stubGlobal('Audio', audio);
    });

    afterEach(() => {
        cleanup();
        vi.unstubAllGlobals();
    });

    it('offers no music tracks to the overlay', async () => {
        const { result } = renderHook(() => useRecapMusicTracks());
        await Promise.resolve();
        expect(result.current).toBeNull();
        expect(prepare).not.toHaveBeenCalled();
        expect(audio).not.toHaveBeenCalled();
    });
});
