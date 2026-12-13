import { useEffect, useRef, useState } from 'react';

import { convertFileSrc } from '@/platform/tauri/assets';
import { commands } from '@/platform/tauri/bindings';
import { useRuntimeStore } from '@/state/runtimeStore';

import type { RecapPageKey } from './annualRecapModel';

// Fork: the music comes from the data-assets release. It is downloaded when a
// recap opens, kept in memory by the backend and released when it closes.

const FADE_IN_MS = 900;
const FADE_OUT_MS = 900;
const START_FADE_OUT_MS = 500;
const CHAPTER_GAP_MS = 1000;
const SUMMARY_TAIL_MS = 2500;
const SUMMARY_FADE_OUT_MS = 4000;
const FADE_TICK_MS = 30;

type RecapMusicSection = 'opening' | 'travel' | 'people' | 'photos';
type RecapMusicCue = RecapMusicSection | 'silent' | 'tail';

export type RecapMusicTrackInfo = {
    loops: boolean;
    title: string;
    artist: string;
};
export type RecapMusicTracks = ReadonlyMap<string, RecapMusicTrackInfo>;

export const RECAP_MUSIC_RETRY_DELAYS_MS = [5_000, 30_000];

let releasing: Promise<unknown> = Promise.resolve();

async function requestRecapMusic(): Promise<{
    tracks: RecapMusicTracks;
    complete: boolean;
}> {
    await releasing;
    const { tracks, complete } = await commands.appAnnualRecapMusicPrepare();
    return {
        tracks: new Map(
            tracks.map((track) => [
                track.section,
                {
                    loops: track.loops,
                    title: track.title,
                    artist: track.artist
                }
            ])
        ),
        complete
    };
}

export function releaseRecapMusic(): void {
    releasing = commands
        .appAnnualRecapMusicRelease()
        .catch((error: unknown) => {
            console.warn('Failed to release annual recap music:', error);
        });
}

/**
 * Downloads the music while the recap is open, retrying a few times, and
 * releases it when the recap closes.
 */
export function useRecapMusicTracks(): RecapMusicTracks | null {
    const [tracks, setTracks] = useState<RecapMusicTracks | null>(null);
    useEffect(() => {
        if (useRuntimeStore.getState().hostCapabilities.platform === 'linux') {
            return;
        }
        let live = true;
        let timer: ReturnType<typeof setTimeout> | undefined;
        const attempt = (index: number) => {
            requestRecapMusic().then(
                (prepared) => {
                    if (!live) {
                        return;
                    }
                    if (prepared.tracks.size > 0) {
                        setTracks(prepared.tracks);
                    }
                    const delay = RECAP_MUSIC_RETRY_DELAYS_MS[index];
                    if (!prepared.complete && delay !== undefined) {
                        timer = globalThis.setTimeout(() => {
                            attempt(index + 1);
                        }, delay);
                    }
                },
                (error: unknown) => {
                    if (!live) {
                        return;
                    }
                    const delay = RECAP_MUSIC_RETRY_DELAYS_MS[index];
                    if (delay === undefined) {
                        console.warn(
                            'Failed to prepare annual recap music:',
                            error
                        );
                        return;
                    }
                    timer = globalThis.setTimeout(() => {
                        attempt(index + 1);
                    }, delay);
                }
            );
        };
        attempt(0);
        return () => {
            live = false;
            globalThis.clearTimeout(timer);
            releaseRecapMusic();
        };
    }, []);
    return tracks;
}

export function recapMusicCue(
    pages: RecapPageKey[],
    index: number,
    counting: boolean
): RecapMusicCue {
    const page = pages[index];
    if (page === 'intro') {
        return counting ? 'silent' : 'opening';
    }
    if (page === 'summary') {
        return 'tail';
    }
    const photos = pages.indexOf('bridgePhotos');
    if (photos >= 0 && index >= photos) {
        return 'photos';
    }
    const people = pages.indexOf('bridgePeople');
    if (people >= 0 && index >= people) {
        return 'people';
    }
    return 'travel';
}

function fadeTo(
    element: HTMLAudioElement,
    to: number,
    durationMs: number,
    timers: Set<ReturnType<typeof setTimeout>>,
    done?: () => void
) {
    const from = element.volume;
    const startAt = performance.now();
    const step = () => {
        const progress = Math.min(
            1,
            (performance.now() - startAt) / durationMs
        );
        element.volume = from + (to - from) * progress;
        if (progress < 1) {
            timers.add(globalThis.setTimeout(step, FADE_TICK_MS));
        } else {
            done?.();
        }
    };
    step();
}

export function RecapMusic({
    cue,
    tracks,
    playing,
    muted,
    onTrackChange
}: {
    cue: RecapMusicCue;
    tracks: RecapMusicTracks;
    playing: boolean;
    muted: boolean;
    onTrackChange: (section: string | null) => void;
}) {
    const elements = useRef(new Map<string, HTMLAudioElement>());
    const current = useRef<string | null>(null);
    const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
    const live = useRef(playing);
    const silenced = useRef(muted);
    const announce = useRef(onTrackChange);

    useEffect(() => {
        announce.current = onTrackChange;
    }, [onTrackChange]);

    useEffect(() => {
        const pending = timers.current;
        const audio = elements.current;
        const audioFor = (section: string) => {
            let element = audio.get(section);
            if (!element) {
                element = new Audio(
                    convertFileSrc(section, 'vrcx-0-recap-music')
                );
                element.loop = tracks.get(section)?.loops === true;
                element.muted = silenced.current;
                audio.set(section, element);
            }
            return element;
        };
        const setCurrent = (section: string | null) => {
            current.current = section;
            announce.current(section);
        };
        const start = (section: string) => {
            const element = audioFor(section);
            element.currentTime = 0;
            element.volume = 0;
            setCurrent(section);
            if (live.current) {
                void element.play().catch((error: unknown) => {
                    console.warn('Failed to play annual recap music:', error);
                });
            }
            fadeTo(element, 1, FADE_IN_MS, pending);
        };
        const stop = (section: string, durationMs: number) => {
            const element = audioFor(section);
            fadeTo(element, 0, durationMs, pending, () => {
                element.pause();
            });
        };
        const later = (ms: number, run: () => void) => {
            pending.add(globalThis.setTimeout(run, ms));
        };

        const playingSection = current.current;
        const next =
            cue === 'silent' || cue === 'tail' || tracks.has(cue)
                ? cue
                : 'silent';
        if (next === 'tail') {
            if (playingSection !== null) {
                later(SUMMARY_TAIL_MS, () => {
                    stop(playingSection, SUMMARY_FADE_OUT_MS);
                    setCurrent(null);
                });
            }
        } else if (next === 'silent') {
            if (playingSection !== null) {
                stop(playingSection, START_FADE_OUT_MS);
                setCurrent(null);
            }
        } else if (next === playingSection) {
            audioFor(next).volume = 1;
        } else if (playingSection === null) {
            start(next);
        } else {
            stop(playingSection, FADE_OUT_MS);
            setCurrent(null);
            later(FADE_OUT_MS + CHAPTER_GAP_MS, () => {
                start(next);
            });
        }
        return () => {
            for (const timer of pending) {
                globalThis.clearTimeout(timer);
            }
            pending.clear();
            for (const [section, element] of audio) {
                if (section !== current.current) {
                    element.pause();
                }
            }
        };
    }, [cue, tracks]);

    useEffect(() => {
        live.current = playing;
        const section = current.current;
        const element = section === null ? null : elements.current.get(section);
        if (!element) {
            return;
        }
        if (playing) {
            void element.play().catch(() => {});
        } else {
            element.pause();
        }
    }, [playing]);

    useEffect(() => {
        silenced.current = muted;
        for (const element of elements.current.values()) {
            element.muted = muted;
        }
    }, [muted]);

    useEffect(() => {
        const audio = elements.current;
        return () => {
            for (const element of audio.values()) {
                element.pause();
                element.removeAttribute('src');
                element.load();
            }
            audio.clear();
        };
    }, []);

    return null;
}
