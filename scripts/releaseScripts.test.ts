import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { afterEach, describe, expect, it } from 'vitest';

import {
    readBaseManifest,
    releaseAssetUrl,
    validateTarget
} from './create-tauri-updater-manifest';
import {
    createLicenseManifest,
    createThirdPartyNoticeText,
    normalizeFrontendEntry,
    parseCargoMetadata,
    parseCargoTreePackages,
    readCrateLicenseTexts,
    sanitizeId
} from './generate-third-party-licenses';
import {
    computeFingerprint,
    externalDependencyLines,
    fingerprintFiles,
    loggerLocalCrates,
    planLoggerRelease
} from './logger-release';
import {
    buildReleaseMeta,
    syncVersionToManifests
} from './prepare-release-version';

const temporaryDirectories: string[] = [];

function createTemporaryDirectory(): string {
    const directory = fs.mkdtempSync(
        path.join(os.tmpdir(), 'vrcx-0-release-script-')
    );
    temporaryDirectories.push(directory);
    return directory;
}

function releaseScriptEnvironment(): NodeJS.ProcessEnv {
    const environment = { ...process.env };
    delete environment.GITHUB_OUTPUT;
    return environment;
}

afterEach(() => {
    for (const directory of temporaryDirectories.splice(0)) {
        fs.rmSync(directory, { recursive: true, force: true });
    }
});

describe('recorder third-party notices', () => {
    it('lists each crate the recorder builds once, whatever cargo tree marks it with', () => {
        const packages = parseCargoTreePackages(
            [
                'vrcx-0-logger v2.32.0 (D:\\Code\\VRCX-0\\crates\\logger)',
                'rustls v0.23.1',
                'ring v0.17.8',
                'rustls v0.23.1 (*)',
                'specta-macros v2.0.0-rc.18 (proc-macro)',
                ''
            ].join('\n')
        );

        expect([...packages].sort()).toEqual([
            'ring 0.17.8',
            'rustls 0.23.1',
            'specta-macros 2.0.0-rc.18',
            'vrcx-0-logger 2.32.0'
        ]);
    });

    it('reads every license and notice file shipped in a crate', () => {
        const crateDir = createTemporaryDirectory();
        fs.writeFileSync(path.join(crateDir, 'Cargo.toml'), '[package]\n');
        fs.writeFileSync(path.join(crateDir, 'LICENSE-MIT'), 'MIT text\r\n');
        fs.writeFileSync(path.join(crateDir, 'LICENSE-APACHE'), 'Apache text');
        fs.writeFileSync(path.join(crateDir, 'NOTICE'), 'Notice text');
        fs.writeFileSync(path.join(crateDir, 'README.md'), 'Readme');

        expect(
            readCrateLicenseTexts(path.join(crateDir, 'Cargo.toml'))
        ).toEqual(['Apache text', 'MIT text', 'Notice text']);
    });
});

describe('recorder release version', () => {
    function releaseCheckout() {
        const root = createTemporaryDirectory();
        const manifest = (name: string) =>
            `[package]\nname = "${name}"\nversion = "0.1.0"\n`;
        const lockEntry = (name: string) =>
            `[[package]]\nname = "${name}"\nversion = "0.1.0"\n`;
        const write = (content: string, ...segments: string[]) => {
            fs.mkdirSync(path.join(root, ...segments.slice(0, -1)), {
                recursive: true
            });
            fs.writeFileSync(path.join(root, ...segments), content);
        };
        write(
            JSON.stringify({ version: '2.31.0' }),
            'src-tauri',
            'tauri.conf.json'
        );
        write(manifest('vrcx-0'), 'src-tauri', 'Cargo.toml');
        write(manifest('vrcx-0-logger'), 'crates', 'logger', 'Cargo.toml');
        write(
            manifest('vrcx-0-logger-protocol'),
            'crates',
            'logger-protocol',
            'Cargo.toml'
        );
        write(
            ['vrcx-0-logger-protocol', 'vrcx-0-logger', 'vrcx-0']
                .map(lockEntry)
                .join('\n'),
            'Cargo.lock'
        );
        const read = (...segments: string[]) =>
            fs.readFileSync(path.join(root, ...segments), 'utf8');
        return { root, read, manifest, lockEntry };
    }

    it('moves the recorder to the same version as the desktop release', () => {
        const { root, read } = releaseCheckout();

        syncVersionToManifests('2.32.0-beta.1', root);

        expect(JSON.parse(read('src-tauri', 'tauri.conf.json')).version).toBe(
            '2.32.0-beta.1'
        );
        expect(read('src-tauri', 'Cargo.toml')).toContain(
            'version = "2.32.0-beta.1"'
        );
        expect(read('crates', 'logger', 'Cargo.toml')).toContain(
            'version = "2.32.0-beta.1"'
        );
        expect(read('Cargo.lock')).toContain(
            'name = "vrcx-0-logger"\nversion = "2.32.0-beta.1"'
        );
        expect(read('Cargo.lock')).toContain(
            'name = "vrcx-0"\nversion = "2.32.0-beta.1"'
        );
    });

    it('leaves similarly named crates such as the recorder protocol on their own version', () => {
        const { root, read, manifest, lockEntry } = releaseCheckout();

        syncVersionToManifests('2.32.0-beta.1', root);

        expect(read('crates', 'logger-protocol', 'Cargo.toml')).toBe(
            manifest('vrcx-0-logger-protocol')
        );
        expect(read('Cargo.lock')).toBe(
            [
                lockEntry('vrcx-0-logger-protocol'),
                lockEntry('vrcx-0-logger').replace('0.1.0', '2.32.0-beta.1'),
                lockEntry('vrcx-0').replace('0.1.0', '2.32.0-beta.1')
            ].join('\n')
        );
    });
});

describe('prepare-release-version', () => {
    it('builds stable and beta metadata without changing manifests', () => {
        expect(buildReleaseMeta('v2.31.4-beta.2')).toEqual({
            base_version: '2.31.4',
            build_version: '2.31.4-beta.2',
            channel: 'beta',
            prerelease: 'true',
            beta_number: '2',
            display_version: '2.31.4-beta.2',
            tag: 'v2.31.4-beta.2'
        });
        expect(buildReleaseMeta('2.31.4')).toMatchObject({
            channel: 'stable',
            prerelease: 'false',
            beta_number: ''
        });
        expect(() => buildReleaseMeta('2.31.4-preview.2')).toThrow(
            'Invalid release version: 2.31.4-preview.2'
        );
        expect(() => buildReleaseMeta('2.031.4')).toThrow(
            'Invalid release version: 2.031.4'
        );
    });

    it('preserves the command line dry-run output contract', () => {
        const result = spawnSync(
            process.execPath,
            [
                path.join(import.meta.dirname, 'prepare-release-version.ts'),
                '--version',
                'v2.31.4-beta.2',
                '--dry-run'
            ],
            { encoding: 'utf8', env: releaseScriptEnvironment() }
        );

        expect(result.status).toBe(0);
        expect(result.stderr).toBe('');
        expect(result.stdout.trim().split(/\r?\n/)).toEqual([
            'base_version=2.31.4',
            'build_version=2.31.4-beta.2',
            'channel=beta',
            'prerelease=true',
            'beta_number=2',
            'display_version=2.31.4-beta.2',
            'tag=v2.31.4-beta.2'
        ]);
    });
});

describe('create-tauri-updater-manifest', () => {
    it('validates supported targets and encodes release asset URLs', () => {
        expect(() => validateTarget('windows-x86_64-stable')).not.toThrow();
        expect(() => validateTarget('linux-x86_64-deb-stable')).not.toThrow();
        expect(() => validateTarget('macos-aarch64-stable')).not.toThrow();
        expect(() => validateTarget('windows-aarch64-stable')).toThrow(
            'Invalid updater target: windows-aarch64-stable'
        );
        expect(releaseAssetUrl('v2.31.4 preview', 'VRCX 0.exe')).toBe(
            'https://github.com/Map1en/VRCX-0/releases/download/v2.31.4%20preview/VRCX%200.exe'
        );
    });

    it('keeps existing platform entries when reading a base manifest', () => {
        const directory = createTemporaryDirectory();
        const basePath = path.join(directory, 'base.json');
        fs.writeFileSync(
            basePath,
            JSON.stringify({
                version: '2.31.4',
                notes: 'Existing notes',
                platforms: {
                    'windows-x86_64-stable': {
                        signature: 'windows-signature',
                        url: 'https://example.test/windows'
                    }
                }
            })
        );

        expect(readBaseManifest(basePath, '2.31.4')).toMatchObject({
            version: '2.31.4',
            notes: 'Existing notes',
            platforms: {
                'windows-x86_64-stable': {
                    signature: 'windows-signature',
                    url: 'https://example.test/windows'
                }
            }
        });
        expect(() => readBaseManifest(basePath, '2.31.5')).toThrow(
            'Base manifest version 2.31.4 does not match 2.31.5.'
        );
    });

    it('writes the updater manifest through the production CLI', () => {
        const directory = createTemporaryDirectory();
        const signaturePath = path.join(directory, 'signature.sig');
        const notesPath = path.join(directory, 'notes.md');
        const outputPath = path.join(directory, 'nested', 'latest.json');
        fs.writeFileSync(signaturePath, ' signed-value \n');
        fs.writeFileSync(notesPath, ' Release notes \n');

        const result = spawnSync(
            process.execPath,
            [
                path.join(
                    import.meta.dirname,
                    'create-tauri-updater-manifest.ts'
                ),
                '--version',
                '2.31.4',
                '--tag',
                'v2.31.4',
                '--target',
                'linux-x86_64-appimage-stable',
                '--asset-name',
                'VRCX-0.AppImage',
                '--signature-file',
                signaturePath,
                '--notes-file',
                notesPath,
                '--out',
                outputPath
            ],
            { encoding: 'utf8', env: releaseScriptEnvironment() }
        );

        expect(result.status).toBe(0);
        expect(result.stderr).toBe('');
        expect(result.stdout.trim()).toBe(outputPath);
        expect(JSON.parse(fs.readFileSync(outputPath, 'utf8'))).toMatchObject({
            version: '2.31.4',
            notes: 'Release notes',
            platforms: {
                'linux-x86_64-appimage-stable': {
                    signature: 'signed-value',
                    url: 'https://github.com/Map1en/VRCX-0/releases/download/v2.31.4/VRCX-0.AppImage'
                }
            }
        });
    });
});

describe('generate-third-party-licenses', () => {
    it('normalizes untrusted frontend license entries', () => {
        expect(
            normalizeFrontendEntry(
                {
                    name: ' Example Package ',
                    version: ' 1.2.3 ',
                    identifier: ' MIT ',
                    text: ' Copyright\r\nExample '
                },
                0
            )
        ).toEqual({
            id: 'frontend-example-package-1-2-3',
            name: 'Example Package',
            version: '1.2.3',
            license: 'MIT',
            sourceType: 'frontend',
            sourceLabel: 'Frontend bundle',
            noticeTexts: ['Copyright\nExample'],
            needsReview: false
        });
        expect(sanitizeId(' @Scope/Package 1.0 ')).toBe('scope-package-1-0');
    });

    it('writes a shared license text once and lists every package that uses it', () => {
        const notice = createThirdPartyNoticeText([
            normalizeFrontendEntry({ name: 'Alpha', version: '1.0.0' }, 0),
            normalizeFrontendEntry(
                {
                    name: 'Beta',
                    version: '2.0.0',
                    license: 'MIT',
                    noticeText: 'Shared notice'
                },
                1
            ),
            normalizeFrontendEntry(
                {
                    name: 'Gamma',
                    version: '3.0.0',
                    license: 'MIT',
                    noticeText: 'Shared notice'
                },
                2
            )
        ]);

        expect(notice).toContain('Frontend bundle');
        expect(notice).toContain(
            '## Used by\n- Beta 2.0.0 (MIT)\n- Gamma 3.0.0 (MIT)\n\nShared notice'
        );
        expect(notice.match(/Shared notice/g)).toHaveLength(1);
        expect(notice).toContain(
            '## Alpha 1.0.0\n\nNo local license text was generated for this entry.'
        );
        expect(notice.endsWith('\n')).toBe(true);
    });

    it('credits the Independent JPEG Group only when an IJG-licensed dependency is bundled', () => {
        const ijgCredit =
            'This software is based in part on the work of the Independent JPEG Group.';
        const mitOnly = createThirdPartyNoticeText([
            normalizeFrontendEntry({ name: 'Beta', license: 'MIT' }, 0)
        ]);
        const withIjg = createThirdPartyNoticeText([
            normalizeFrontendEntry({ name: 'Beta', license: 'MIT' }, 0),
            normalizeFrontendEntry(
                {
                    name: 'jpeg-encoder',
                    license: '(MIT OR Apache-2.0) AND IJG'
                },
                1
            )
        ]);

        expect(mitOnly).not.toContain(ijgCredit);
        expect(withIjg.match(new RegExp(ijgCredit, 'g'))).toHaveLength(1);
    });

    it('stores each license text once in the manifest and points entries at it', () => {
        const manifest = createLicenseManifest([
            normalizeFrontendEntry(
                { name: 'Beta', noticeText: 'Shared notice' },
                0
            ),
            normalizeFrontendEntry(
                { name: 'Gamma', noticeText: 'Shared notice' },
                1
            ),
            normalizeFrontendEntry({ name: 'Alpha' }, 2)
        ]);

        expect(manifest.noticeTexts).toEqual(['Shared notice']);
        expect(
            manifest.entries.map((entry) => entry.noticeTextIndexes)
        ).toEqual([[0], [0], []]);
    });

    it('parses cargo metadata through an explicit boundary', () => {
        expect(
            parseCargoMetadata({
                workspace_members: ['workspace 0.1.0'],
                packages: [
                    {
                        id: 'dependency 1.0.0',
                        name: 'dependency',
                        version: '1.0.0',
                        license: 'MIT',
                        license_file: null,
                        repository: 'https://example.test/dependency',
                        homepage: null
                    }
                ]
            })
        ).toEqual({
            workspaceMembers: ['workspace 0.1.0'],
            packages: [
                {
                    id: 'dependency 1.0.0',
                    name: 'dependency',
                    version: '1.0.0',
                    license: 'MIT',
                    licenseFile: '',
                    repository: 'https://example.test/dependency',
                    homepage: '',
                    manifestPath: ''
                }
            ]
        });
    });
});

describe('recorder build fingerprint', () => {
    const crateDirs = ['crates/core', 'crates/logger'];
    const linuxTree = {
        target: 'x86_64-unknown-linux-musl',
        lines: ['serde v1.0.229', 'tokio v1.48.0']
    };
    const windowsTree = {
        target: 'x86_64-pc-windows-msvc',
        lines: ['serde v1.0.229', 'slint v1.19.0', 'tokio v1.48.0']
    };

    function writeFile(root: string, file: string, content: string) {
        fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
        fs.writeFileSync(path.join(root, file), content);
    }

    function workspace(): string {
        const root = createTemporaryDirectory();
        writeFile(
            root,
            'crates/logger/Cargo.toml',
            '[package]\nname = "vrcx-0-logger"\nversion = "2.36.0"\nedition = "2021"\n\n[dependencies]\nserde = "1"\n'
        );
        writeFile(root, 'crates/logger/src/main.rs', 'fn main() {}\n');
        writeFile(root, 'crates/logger/tests/recording.rs', '#[test]\n');
        writeFile(root, 'crates/logger/Dockerfile', 'FROM scratch\n');
        writeFile(
            root,
            'crates/core/Cargo.toml',
            '[package]\nname = "vrcx-0-core"\nversion = "0.1.0"\n'
        );
        writeFile(root, 'crates/core/src/lib.rs', 'pub fn core() {}\n');
        writeFile(root, 'crates/core/src/location/mod.rs', 'pub mod a;\n');
        writeFile(root, 'guides/recorder.md', '# Recorder\n');
        writeFile(
            root,
            'src-tauri/tauri.conf.json',
            '{ "version": "2.36.0" }\n'
        );
        writeFile(
            root,
            'src-tauri/Cargo.toml',
            '[package]\nname = "vrcx-0"\nversion = "2.36.0"\n'
        );
        return root;
    }

    function fingerprint(root: string, trees = [linuxTree, windowsTree]) {
        return computeFingerprint(fingerprintFiles(root, crateDirs), trees);
    }

    it('changes when the source of a crate the recorder depends on changes', () => {
        const root = workspace();
        const before = fingerprint(root);

        writeFile(root, 'crates/core/src/location/mod.rs', 'pub mod b;\n');

        expect(fingerprint(root)).not.toBe(before);
    });

    it('changes when the Dockerfile changes', () => {
        const root = workspace();
        const before = fingerprint(root);

        writeFile(root, 'crates/logger/Dockerfile', 'FROM distroless\n');

        expect(fingerprint(root)).not.toBe(before);
    });

    it('changes when the cargo build configuration changes', () => {
        const root = workspace();
        const before = fingerprint(root);

        writeFile(
            root,
            '.cargo/config.toml',
            '[target.x86_64-unknown-linux-musl]\nrustflags = ["-C", "target-cpu=x86-64-v3"]\n'
        );

        expect(fingerprint(root)).not.toBe(before);
    });

    it('ignores the recorder version, its tests and the guides', () => {
        const root = workspace();
        const before = fingerprint(root);

        syncVersionToManifests('2.40.0', root);
        writeFile(
            root,
            'crates/logger/tests/recording.rs',
            '#[test]\nfn a() {}\n'
        );
        writeFile(root, 'guides/recorder.md', '# Recorder, updated\n');

        expect(
            fs.readFileSync(path.join(root, 'crates/logger/Cargo.toml'), 'utf8')
        ).toContain('version = "2.40.0"');
        expect(fingerprint(root)).toBe(before);
    });

    it('still counts other changes to the recorder manifest', () => {
        const root = workspace();
        const before = fingerprint(root);

        writeFile(
            root,
            'crates/logger/Cargo.toml',
            '[package]\nname = "vrcx-0-logger"\nversion = "2.36.0"\nedition = "2021"\n\n[dependencies]\nserde = "1.0.230"\n'
        );

        expect(fingerprint(root)).not.toBe(before);
    });

    it('counts a dependency change that only the Windows build pulls in', () => {
        const root = workspace();

        expect(
            fingerprint(root, [
                linuxTree,
                {
                    ...windowsTree,
                    lines: ['serde v1.0.229', 'slint v1.19.1', 'tokio v1.48.0']
                }
            ])
        ).not.toBe(fingerprint(root));
    });

    it('keeps third-party crates from cargo tree and drops workspace crates and repeat markers', () => {
        expect(
            externalDependencyLines(
                [
                    'vrcx-0-logger v2.36.0 (/home/runner/work/VRCX-0/crates/logger)',
                    'axum v0.8.4',
                    'vrcx-0-core v0.1.0 (/home/runner/work/VRCX-0/crates/core)',
                    'serde_derive v1.0.229 (proc-macro)',
                    'axum v0.8.4 (*)',
                    'serde_derive v1.0.229 (proc-macro) (*)',
                    ''
                ].join('\n'),
                new Set(['vrcx-0-logger', 'vrcx-0-core'])
            )
        ).toEqual(['axum v0.8.4', 'serde_derive v1.0.229 (proc-macro)']);
    });

    it('follows normal and build dependencies to workspace crates, not dev dependencies', () => {
        const root = createTemporaryDirectory();
        const manifest = (dir: string) =>
            path.join(root, 'crates', dir, 'Cargo.toml');
        const local = (dir: string) => path.join(root, 'crates', dir);
        const metadata = {
            packages: [
                {
                    name: 'vrcx-0-logger',
                    source: null,
                    manifest_path: manifest('logger'),
                    dependencies: [
                        { name: 'serde', kind: null },
                        {
                            name: 'vrcx-0-core',
                            kind: null,
                            path: local('core')
                        },
                        {
                            name: 'vrcx-0-codegen',
                            kind: 'build',
                            path: local('codegen')
                        },
                        {
                            name: 'vrcx-0-test-kit',
                            kind: 'dev',
                            path: local('test-kit')
                        }
                    ]
                },
                {
                    name: 'vrcx-0-core',
                    source: null,
                    manifest_path: manifest('core'),
                    dependencies: [
                        {
                            name: 'vrchat-location',
                            kind: null,
                            path: local('vrchat-location')
                        }
                    ]
                },
                {
                    name: 'vrcx-0-codegen',
                    source: null,
                    manifest_path: manifest('codegen'),
                    dependencies: []
                },
                {
                    name: 'vrchat-location',
                    source: null,
                    manifest_path: manifest('vrchat-location'),
                    dependencies: []
                },
                {
                    name: 'vrcx-0-test-kit',
                    source: null,
                    manifest_path: manifest('test-kit'),
                    dependencies: []
                },
                {
                    name: 'serde',
                    source: 'registry+https://github.com/rust-lang/crates.io-index',
                    manifest_path: '/registry/serde/Cargo.toml',
                    dependencies: []
                }
            ]
        };

        expect(
            loggerLocalCrates(metadata, root).map((crate) => crate.dir)
        ).toEqual([
            'crates/vrchat-location',
            'crates/codegen',
            'crates/core',
            'crates/logger'
        ]);
    });
});

describe('recorder release plan', () => {
    const previous = `${JSON.stringify({
        version: '2.36.0',
        fingerprint: 'sha256:aaa',
        releaseTag: 'v2.36.0'
    })}\n`;
    const release = { version: '2.37.0', tag: 'v2.37.0', force: false };

    it('copies the previous recorder unchanged when nothing it is built from changed', () => {
        const plan = planLoggerRelease({
            ...release,
            fingerprint: 'sha256:aaa',
            previousManifestText: previous
        });

        expect(plan.build).toBe(false);
        expect(plan.manifestText).toBe(previous);
        expect(plan.note).toContain('2.36.0');
        expect(plan.note).toContain('unchanged');
    });

    it.each([
        {
            reason: 'its inputs changed',
            fingerprint: 'sha256:bbb',
            text: previous,
            force: false
        },
        {
            reason: 'the last release has no recorder manifest',
            fingerprint: 'sha256:aaa',
            text: null,
            force: false
        },
        {
            reason: 'the manifest cannot be read',
            fingerprint: 'sha256:aaa',
            text: 'Not Found',
            force: false
        },
        {
            reason: 'a build is forced',
            fingerprint: 'sha256:aaa',
            text: previous,
            force: true
        }
    ])(
        'builds a new recorder with this release version when $reason',
        ({ fingerprint, text, force }) => {
            const plan = planLoggerRelease({
                ...release,
                force,
                fingerprint,
                previousManifestText: text
            });

            expect(plan.build).toBe(true);
            expect(JSON.parse(plan.manifestText)).toEqual({
                version: '2.37.0',
                fingerprint,
                releaseTag: 'v2.37.0'
            });
            expect(plan.note).toContain('2.37.0');
        }
    );
});
