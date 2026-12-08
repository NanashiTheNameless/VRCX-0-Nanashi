// Builds the published recap-music.json from data/recap-music/tracks.json,
// adding each file's size and SHA-256 so the app can check what it downloads.
// Usage: node scripts/recap-music-manifest.ts [dir] [--out file]
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

export const RECAP_MUSIC_SECTIONS = [
    'opening',
    'travel',
    'people',
    'photos'
] as const;
export const RECAP_MUSIC_MAX_BYTES = 16 * 1024 * 1024;
const FILE_PATTERN = /^recap-music-[a-z0-9-]+\.webm$/;
const TEXT_MAX = 120;

type SourceTrack = {
    section: string;
    file: string;
    title: string;
    artist: string;
    license: string;
    source: string;
    loop?: boolean;
};

export type PublishedTrack = SourceTrack & {
    loop: boolean;
    bytes: number;
    sha256: string;
};

export type PublishedManifest = {
    revision: number;
    tracks: PublishedTrack[];
};

function text(value: unknown, name: string, problems: string[]): string {
    if (typeof value !== 'string' || !value.trim()) {
        problems.push(`${name} is missing`);
        return '';
    }
    if (value.length > TEXT_MAX) {
        problems.push(`${name} is longer than ${TEXT_MAX} characters`);
    }
    return value;
}

export function buildRecapMusicManifest(dir: string): {
    manifest: PublishedManifest;
    problems: string[];
} {
    const problems: string[] = [];
    const source = JSON.parse(
        fs.readFileSync(path.join(dir, 'tracks.json'), 'utf8')
    ) as { revision?: unknown; tracks?: unknown };
    const revision = source.revision;
    if (!Number.isInteger(revision) || (revision as number) < 1) {
        problems.push('revision must be a positive integer');
    }
    const tracks: PublishedTrack[] = [];
    const seen = new Set<string>();
    for (const [index, raw] of (Array.isArray(source.tracks)
        ? source.tracks
        : []
    ).entries()) {
        const track = raw as Partial<SourceTrack>;
        const where = `tracks[${index}]`;
        const section = text(track.section, `${where}.section`, problems);
        if (
            section &&
            !(RECAP_MUSIC_SECTIONS as readonly string[]).includes(section)
        ) {
            problems.push(
                `${where}.section "${section}" is not a recap section`
            );
        }
        if (seen.has(section)) {
            problems.push(`${where}.section "${section}" is listed twice`);
        }
        seen.add(section);
        const file = text(track.file, `${where}.file`, problems);
        if (file && !FILE_PATTERN.test(file)) {
            problems.push(`${where}.file "${file}" must match ${FILE_PATTERN}`);
        }
        const license = text(track.license, `${where}.license`, problems);
        if (license && license !== 'CC0-1.0') {
            problems.push(`${where}.license must be CC0-1.0`);
        }
        const entry = {
            section,
            file,
            title: text(track.title, `${where}.title`, problems),
            artist: text(track.artist, `${where}.artist`, problems),
            license,
            source: text(track.source, `${where}.source`, problems),
            loop: track.loop === true
        };
        const filePath = path.join(dir, file);
        if (!file || !FILE_PATTERN.test(file) || !fs.existsSync(filePath)) {
            if (file && FILE_PATTERN.test(file)) {
                problems.push(`${where}.file "${file}" does not exist`);
            }
            continue;
        }
        const bytes = fs.readFileSync(filePath);
        if (bytes.length > RECAP_MUSIC_MAX_BYTES) {
            problems.push(`${where}.file is larger than 16 MiB`);
        }
        tracks.push({
            ...entry,
            bytes: bytes.length,
            sha256: crypto.createHash('sha256').update(bytes).digest('hex')
        });
    }
    return {
        manifest: { revision: revision as number, tracks },
        problems
    };
}

if (import.meta.url === `file://${process.argv[1]}`) {
    const args = process.argv.slice(2);
    const outIndex = args.indexOf('--out');
    const out = outIndex >= 0 ? args[outIndex + 1] : undefined;
    const positional = args.filter(
        (arg, index) =>
            !arg.startsWith('--') && (outIndex < 0 || index !== outIndex + 1)
    );
    const dir = positional[0] ?? 'data/recap-music';
    const { manifest, problems } = buildRecapMusicManifest(dir);
    if (problems.length) {
        for (const problem of problems) {
            console.error(`recap music: ${problem}`);
        }
        process.exit(1);
    }
    const json = `${JSON.stringify(manifest, null, 4)}\n`;
    if (out) {
        fs.writeFileSync(out, json);
    } else {
        process.stdout.write(json);
    }
}
