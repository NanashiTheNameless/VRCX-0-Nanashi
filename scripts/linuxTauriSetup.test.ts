import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

const directories: string[] = [];
const action = fs.readFileSync(
    path.join(
        import.meta.dirname,
        '../.github/actions/setup-linux-tauri/action.yml'
    ),
    'utf8'
);
const script = action
    .split('          run: |\n')[1]!
    .split('          shell: bash')[0]!
    .replace(/^ {14}/gm, '');

afterEach(() => {
    for (const directory of directories.splice(0)) {
        fs.rmSync(directory, { recursive: true, force: true });
    }
});

// Every pocket, security included, must come from the same mirror.
function mirrorOf(contents: string) {
    const mirrors = [...contents.matchAll(/^URIs: (.+)$/gm)].map(
        (match) => match[1]
    );
    expect(mirrors).toHaveLength(2);
    expect(new Set(mirrors).size).toBe(1);
    return mirrors[0];
}

function runSetup(failure: string, mode = 'ci') {
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'linux-tauri-'));
    directories.push(directory);
    const bin = path.join(directory, 'bin');
    fs.mkdirSync(bin);
    fs.writeFileSync(
        path.join(directory, 'ubuntu.sources'),
        'Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors.txt\nSuites: noble noble-updates noble-backports\nComponents: main universe\n\n' +
            'Types: deb\nURIs: mirror+file:/etc/apt/apt-mirrors-security.txt\nSuites: noble-security\nComponents: main universe\n'
    );
    const executables = {
        sudo: `#!/usr/bin/env node
const fs = require('node:fs');
const path = require('node:path');
const args = process.argv.slice(2);
if (args[0] !== 'timeout') process.exit(0);
const file = path.join(process.env.FIXTURE_ROOT, 'calls.json');
const calls = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : [];
const source = args.find(arg => arg.startsWith('Dir::Etc::sourcelist=')).split('=')[1];
calls.push({ args, source, contents: fs.readFileSync(source, 'utf8') });
fs.writeFileSync(file, JSON.stringify(calls));
const operation = args.includes('update') ? 'update' : 'install';
const fail = process.env.FIXTURE_FAILURE;
if (fail === operation || (fail === 'once' && calls.length === 1)) process.exit(124);
`,
        sed: `#!/usr/bin/env bash
exec /usr/bin/sed "\${@:1:$#-1}" "$FIXTURE_ROOT/ubuntu.sources"
`,
        sleep: '#!/usr/bin/env bash\nexit 0\n'
    };
    for (const [name, contents] of Object.entries(executables)) {
        fs.writeFileSync(path.join(bin, name), contents, { mode: 0o755 });
    }
    const result = spawnSync('bash', ['-c', script], {
        encoding: 'utf8',
        timeout: 10_000,
        env: {
            ...process.env,
            PATH: `${bin}${path.delimiter}${process.env.PATH}`,
            SETUP_MODE: mode,
            FIXTURE_ROOT: directory,
            FIXTURE_FAILURE: failure
        }
    });
    const calls = JSON.parse(
        fs.readFileSync(path.join(directory, 'calls.json'), 'utf8')
    ) as { args: string[]; source: string; contents: string }[];
    return { result, calls };
}

describe.runIf(process.platform === 'linux')(
    'Linux Tauri package setup',
    () => {
        it('retries a timed-out update on the next mirror and bounds each operation', () => {
            const { result, calls } = runSetup('once');
            expect(result.status, result.stderr).toBe(0);
            expect(calls.map(({ args }) => args.includes('update'))).toEqual([
                true,
                true,
                false
            ]);
            expect(calls.map(({ contents }) => mirrorOf(contents))).toEqual([
                'http://azure.archive.ubuntu.com/ubuntu/',
                'https://archive.ubuntu.com/ubuntu/',
                'https://archive.ubuntu.com/ubuntu/'
            ]);
            for (const { args, source, contents } of calls) {
                expect(args.slice(0, 5)).toEqual([
                    'timeout',
                    '--signal=TERM',
                    '--kill-after=15s',
                    args.includes('update') ? '180s' : '600s',
                    'apt-get'
                ]);
                expect(args).toContain('Dir::Etc::sourceparts=-');
                expect(contents).toContain(
                    'Suites: noble noble-updates noble-backports'
                );
                expect(contents).toContain('Suites: noble-security');
                expect(contents).not.toContain('mirror+file:');
                expect(fs.existsSync(source)).toBe(false);
            }
        });

        it('fails after three timed-out updates without attempting installation', () => {
            const { result, calls } = runSetup('update');
            expect(result.status).toBe(1);
            expect(calls).toHaveLength(3);
            expect(calls.every(({ args }) => args.includes('update'))).toBe(
                true
            );
            expect(calls.map(({ contents }) => mirrorOf(contents))).toEqual([
                'http://azure.archive.ubuntu.com/ubuntu/',
                'https://archive.ubuntu.com/ubuntu/',
                'https://mirrors.edge.kernel.org/ubuntu/'
            ]);
        });

        it.each(['ci', 'package'])(
            'fails after three timed-out installations in %s mode',
            (mode) => {
                const { result, calls } = runSetup('install', mode);
                expect(result.status).toBe(1);
                expect(
                    calls.filter(({ args }) => args.includes('install'))
                ).toHaveLength(3);
                expect(
                    calls.filter(({ args }) => args.includes('update'))
                ).toHaveLength(3);
            }
        );
    }
);
