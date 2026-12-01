import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

const directories: string[] = [];
const names = [
    'AppRun-x86_64',
    'linuxdeploy-07333c6-x86_64.AppImage',
    'linuxdeploy-plugin-appimage.AppImage'
];
const executable = '\x7fELFexecutable fixture';

afterEach(() => {
    for (const directory of directories.splice(0)) {
        fs.rmSync(directory, { recursive: true, force: true });
    }
});

function setup(mode: 'retry' | 'xml' | 'http-error' = 'retry') {
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'appimage tools '));
    directories.push(directory);
    const bin = path.join(directory, 'bin');
    const cacheHome = path.join(directory, 'cache');
    const cache = path.join(cacheHome, 'tauri');
    fs.mkdirSync(bin);
    fs.mkdirSync(cache, { recursive: true });
    fs.writeFileSync(path.join(directory, 'executable'), executable);
    fs.writeFileSync(
        path.join(bin, 'curl'),
        `#!/usr/bin/env bash
set -eu
output=''
while (($#)); do
    case "$1" in
        --output) output="$2"; shift ;;
    esac
    shift
done
count=0
if [[ -f "$FIXTURE_ROOT/count" ]]; then
    read -r count < "$FIXTURE_ROOT/count"
fi
count=$((count + 1))
echo "$count" > "$FIXTURE_ROOT/count"
if [[ "$FIXTURE_MODE" == http-error ]]; then
    cp "$FIXTURE_ROOT/executable" "$output"
    exit 22
fi
if [[ "$FIXTURE_MODE" == xml || "$count" == 1 ]]; then
    printf '<?xml version="1.0"?><Error>Download failed</Error>\n' > "$output"
else
    cp "$FIXTURE_ROOT/executable" "$output"
fi
`,
        { mode: 0o755 }
    );
    fs.writeFileSync(path.join(bin, 'sleep'), '#!/usr/bin/env bash\nexit 0\n', {
        mode: 0o755
    });
    const run = () =>
        spawnSync(
            'bash',
            [path.join(import.meta.dirname, 'prepare-appimage-tools.sh')],
            {
                encoding: 'utf8',
                env: {
                    ...process.env,
                    PATH: `${bin}${path.delimiter}${process.env.PATH}`,
                    XDG_CACHE_HOME: cacheHome,
                    FIXTURE_ROOT: directory,
                    FIXTURE_MODE: mode
                }
            }
        );
    const count = () =>
        Number(fs.readFileSync(path.join(directory, 'count'), 'utf8'));
    return { cache, run, count };
}

describe('AppImage tool downloads', () => {
    it('replaces a cached XML launcher and retries XML responses before bundling', () => {
        const { cache, run, count } = setup();
        fs.writeFileSync(path.join(cache, names[0]), '<?xml version="1.0"?>');
        const result = run();
        expect(result.status, result.stderr).toBe(0);
        expect(count()).toBe(4);
        expect(fs.readdirSync(cache).sort()).toEqual([...names].sort());
        for (const name of names) {
            const file = path.join(cache, name);
            expect(fs.readFileSync(file, 'utf8')).toBe(executable);
            expect(fs.statSync(file).mode & 0o111).toBe(0o111);
        }
        expect(run().status).toBe(0);
        expect(count()).toBe(4);
    });

    it.each(['xml', 'http-error'] as const)(
        'fails before bundling and leaves no partial downloads after repeated %s responses',
        (mode) => {
            const { cache, run, count } = setup(mode);
            const result = run();
            expect(result.status).not.toBe(0);
            expect(result.stderr).toContain(
                'Could not download a valid ELF executable: AppRun-x86_64'
            );
            expect(count()).toBe(5);
            expect(fs.readdirSync(cache)).toEqual([]);
        }
    );
});
