import { useEffect, useState } from 'react';

type UseNowMsOptions = {
    active?: boolean;
    intervalMs?: number;
};

type Ticker = {
    listeners: Set<(nowMs: number) => void>;
    timer: number | null;
};

// One timer per interval, so a list of ticking rows wakes the page and
// redraws once per tick instead of once per row.
const tickers = new Map<number, Ticker>();

function emit(ticker: Ticker) {
    const nowMs = Date.now();
    for (const listener of ticker.listeners) {
        listener(nowMs);
    }
}

function startTimer(ticker: Ticker, intervalMs: number) {
    if (ticker.timer === null && !document.hidden) {
        ticker.timer = window.setInterval(() => emit(ticker), intervalMs);
    }
}

function stopTimer(ticker: Ticker) {
    if (ticker.timer !== null) {
        window.clearInterval(ticker.timer);
        ticker.timer = null;
    }
}

function handleVisibilityChange() {
    for (const [intervalMs, ticker] of tickers) {
        if (document.hidden) {
            stopTimer(ticker);
        } else {
            emit(ticker);
            startTimer(ticker, intervalMs);
        }
    }
}

function subscribe(intervalMs: number, listener: (nowMs: number) => void) {
    if (tickers.size === 0) {
        document.addEventListener('visibilitychange', handleVisibilityChange);
    }
    const ticker = tickers.get(intervalMs) ?? {
        listeners: new Set(),
        timer: null
    };
    tickers.set(intervalMs, ticker);
    ticker.listeners.add(listener);
    startTimer(ticker, intervalMs);

    return () => {
        ticker.listeners.delete(listener);
        if (ticker.listeners.size > 0) {
            return;
        }
        stopTimer(ticker);
        tickers.delete(intervalMs);
        if (tickers.size === 0) {
            document.removeEventListener(
                'visibilitychange',
                handleVisibilityChange
            );
        }
    };
}

export function useNowMs({
    active = true,
    intervalMs = 1000
}: UseNowMsOptions = {}) {
    const [nowMs, setNowMs] = useState(Date.now);

    useEffect(() => {
        if (!active) {
            return undefined;
        }
        // Catch up after a pause without redrawing on an ordinary mount.
        setNowMs((previous) => {
            const current = Date.now();
            return Math.abs(current - previous) >= intervalMs
                ? current
                : previous;
        });
        return subscribe(intervalMs, setNowMs);
    }, [active, intervalMs]);

    return nowMs;
}
