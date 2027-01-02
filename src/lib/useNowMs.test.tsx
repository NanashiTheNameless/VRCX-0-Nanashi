// @vitest-environment jsdom

import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useNowMs } from './useNowMs';

function setHidden(hidden: boolean) {
    Object.defineProperty(document, 'hidden', {
        configurable: true,
        get: () => hidden
    });
}

function changeVisibility(hidden: boolean) {
    setHidden(hidden);
    act(() => {
        document.dispatchEvent(new Event('visibilitychange'));
    });
}

describe('useNowMs', () => {
    beforeEach(() => {
        vi.useFakeTimers();
        vi.setSystemTime(new Date('2026-10-28T10:00:00Z'));
        setHidden(false);
    });

    afterEach(() => {
        cleanup();
        vi.useRealTimers();
        setHidden(false);
    });

    it('shares one timer between users of the same interval', () => {
        const first = renderHook(() => useNowMs());
        const second = renderHook(() => useNowMs());
        expect(vi.getTimerCount()).toBe(1);

        act(() => vi.advanceTimersByTime(1000));
        expect(first.result.current).toBe(Date.now());
        expect(second.result.current).toBe(Date.now());

        first.unmount();
        act(() => vi.advanceTimersByTime(1000));
        expect(second.result.current).toBe(Date.now());

        second.unmount();
        expect(vi.getTimerCount()).toBe(0);
    });

    it('stops while hidden and catches up when visible again', () => {
        const { result } = renderHook(() => useNowMs());
        changeVisibility(true);
        const hiddenAt = result.current;
        expect(vi.getTimerCount()).toBe(0);

        act(() => vi.advanceTimersByTime(5000));
        expect(result.current).toBe(hiddenAt);

        changeVisibility(false);
        expect(result.current).toBe(Date.now());
        expect(vi.getTimerCount()).toBe(1);
    });

    it('catches up when activated after a pause', () => {
        const { result, rerender } = renderHook(
            ({ active }) => useNowMs({ active }),
            { initialProps: { active: false } }
        );
        expect(vi.getTimerCount()).toBe(0);
        vi.setSystemTime(new Date('2026-10-28T10:01:00Z'));

        rerender({ active: true });
        expect(result.current).toBe(Date.now());
    });
});
