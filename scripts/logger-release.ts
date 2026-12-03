import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const rootDir = path.join(import.meta.dirname, '..');
const LOGGER_PACKAGE = 'vrcx-0-logger';
const LOGGER_CARGO_MANIFEST = 'crates/logger/Cargo.toml';
const EXTRA_INPUTS = [
    '.cargo/config.toml',
    'crates/logger/Dockerfile',
    'src-tauri/icons/32x32.png'
];
const TREE_TARGETS = ['x86_64-unknown-linux-musl', 'x86_64-pc-windows-msvc'];

type JsonRecord = Record<string, unknown>;

type LocalCrate = { name: string; dir: string };

type FingerprintFile = { path: string; content: Buffer };

type DependencyTree = { target: string; lines: string[] };

type LoggerManifest = {
    version: string;
    fingerprint: string;
    releaseTag: string;
};

type LoggerReleasePlan = {
    build: boolean;
    manifestText: string;
    note: string;
};

function isRecord(value: unknown): value is JsonRecord {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function readArg(argName: string, fallback = ''): string {
    const prefix = `--${argName}=`;
    const inline = process.argv.find((arg) => arg.startsWith(prefix));
    if (inline) {
        return inline.slice(prefix.length);
    }
    const index = process.argv.indexOf(`--${argName}`);
    if (index >= 0 && index + 1 < process.argv.length) {
        return process.argv[index + 1];
    }
    return fallback;
}

function requireArg(argName: string): string {
    const value = readArg(argName).trim();
    if (!value) {
        throw new Error(`Missing --${argName}`);
    }
    return value;
}

function toPosix(value: string): string {
    return value.split(path.sep).join('/');
}

function loggerLocalCrates(metadata: unknown, root: string): LocalCrate[] {
    if (!isRecord(metadata) || !Array.isArray(metadata.packages)) {
        throw new Error('Cargo metadata must list packages');
    }
    const localPackages = new Map<string, JsonRecord>();
    for (const pkg of metadata.packages) {
        if (isRecord(pkg) && pkg.source === null) {
            localPackages.set(String(pkg.name), pkg);
        }
    }
    const found = new Map<string, LocalCrate>();
    const pending = [LOGGER_PACKAGE];
    while (pending.length > 0) {
        const name = pending.pop() ?? '';
        const pkg = localPackages.get(name);
        if (!pkg || found.has(name)) {
            continue;
        }
        found.set(name, {
            name,
            dir: toPosix(
                path.relative(root, path.dirname(String(pkg.manifest_path)))
            )
        });
        const dependencies = Array.isArray(pkg.dependencies)
            ? pkg.dependencies.filter(isRecord)
            : [];
        for (const dependency of dependencies) {
            if (
                typeof dependency.path === 'string' &&
                dependency.kind !== 'dev'
            ) {
                pending.push(String(dependency.name));
            }
        }
    }
    if (!found.has(LOGGER_PACKAGE)) {
        throw new Error(`${LOGGER_PACKAGE} is not a local package`);
    }
    return [...found.values()].sort((left, right) =>
        left.name.localeCompare(right.name)
    );
}

function listFiles(root: string, relativeDir: string): string[] {
    const absolute = path.join(root, relativeDir);
    if (!fs.existsSync(absolute)) {
        return [];
    }
    return fs
        .readdirSync(absolute, { withFileTypes: true })
        .flatMap((entry) => {
            const child = `${relativeDir}/${entry.name}`;
            if (entry.isDirectory()) {
                return listFiles(root, child);
            }
            return entry.isFile() ? [child] : [];
        });
}

function stripPackageVersion(content: string): string {
    return content.replace(
        /(^\[package\][\s\S]*?)^version\s*=\s*"[^"]*"[^\S\n]*\r?\n/m,
        '$1'
    );
}

function fingerprintFiles(
    root: string,
    crateDirs: readonly string[]
): FingerprintFile[] {
    const paths = new Set<string>(EXTRA_INPUTS);
    for (const dir of crateDirs) {
        paths.add(`${dir}/Cargo.toml`);
        paths.add(`${dir}/build.rs`);
        for (const file of listFiles(root, `${dir}/src`)) {
            paths.add(file);
        }
    }
    return [...paths]
        .filter((file) => fs.existsSync(path.join(root, file)))
        .sort()
        .map((file) => {
            const content = fs.readFileSync(path.join(root, file));
            return {
                path: file,
                content:
                    file === LOGGER_CARGO_MANIFEST
                        ? Buffer.from(
                              stripPackageVersion(content.toString('utf8'))
                          )
                        : content
            };
        });
}

function externalDependencyLines(
    output: string,
    localNames: ReadonlySet<string>
): string[] {
    const lines = new Set<string>();
    for (const rawLine of output.split('\n')) {
        const line = rawLine.trim().replace(/\s+\(\*\)$/, '');
        const name = /^(\S+) v/.exec(line)?.[1];
        if (name && !localNames.has(name)) {
            lines.add(line);
        }
    }
    return [...lines].sort();
}

function computeFingerprint(
    files: readonly FingerprintFile[],
    trees: readonly DependencyTree[]
): string {
    const hash = createHash('sha256');
    for (const file of files) {
        hash.update(`file\0${file.path}\0${file.content.length}\0`);
        hash.update(file.content);
    }
    for (const tree of trees) {
        hash.update(`tree\0${tree.target}\0${tree.lines.join('\n')}\0`);
    }
    return `sha256:${hash.digest('hex')}`;
}

function parseLoggerManifest(text: string | null): LoggerManifest | null {
    if (!text) {
        return null;
    }
    let value: unknown;
    try {
        value = JSON.parse(text);
    } catch {
        return null;
    }
    if (
        !isRecord(value) ||
        typeof value.version !== 'string' ||
        typeof value.fingerprint !== 'string' ||
        typeof value.releaseTag !== 'string'
    ) {
        return null;
    }
    return {
        version: value.version,
        fingerprint: value.fingerprint,
        releaseTag: value.releaseTag
    };
}

function planLoggerRelease(options: {
    fingerprint: string;
    previousManifestText: string | null;
    force: boolean;
    version: string;
    tag: string;
}): LoggerReleasePlan {
    const previous = parseLoggerManifest(options.previousManifestText);
    if (
        previous &&
        options.previousManifestText &&
        !options.force &&
        previous.fingerprint === options.fingerprint
    ) {
        return {
            build: false,
            manifestText: options.previousManifestText,
            note: `Recorder: ${previous.version} (unchanged in this release; built in ${previous.releaseTag}).`
        };
    }
    const manifest: LoggerManifest = {
        version: options.version,
        fingerprint: options.fingerprint,
        releaseTag: options.tag
    };
    return {
        build: true,
        manifestText: `${JSON.stringify(manifest, null, 4)}\n`,
        note: `Recorder: ${options.version} (updated in this release).`
    };
}

function runCargo(args: string[]): string {
    return execFileSync(
        'cargo',
        [...args, '--manifest-path', path.join(rootDir, 'Cargo.toml')],
        { encoding: 'utf8', maxBuffer: 1024 * 1024 * 64 }
    );
}

function workspaceFingerprint(): string {
    const crates = loggerLocalCrates(
        JSON.parse(runCargo(['metadata', '--format-version', '1', '--locked'])),
        rootDir
    );
    const localNames = new Set(crates.map((crate) => crate.name));
    const trees = TREE_TARGETS.map((target) => ({
        target,
        lines: externalDependencyLines(
            runCargo([
                'tree',
                '-p',
                LOGGER_PACKAGE,
                '--locked',
                '-e',
                'normal,build',
                '--prefix',
                'none',
                '--format',
                '{p} {f}',
                '--target',
                target
            ]),
            localNames
        )
    }));
    return computeFingerprint(
        fingerprintFiles(
            rootDir,
            crates.map((crate) => crate.dir)
        ),
        trees
    );
}

function writeOutputs(outputs: Record<string, string>): void {
    const lines = Object.entries(outputs).map(
        ([key, value]) => `${key}=${value}`
    );
    for (const line of lines) {
        console.log(line);
    }
    if (process.env.GITHUB_OUTPUT) {
        fs.appendFileSync(process.env.GITHUB_OUTPUT, `${lines.join('\n')}\n`);
    }
}

function main(): void {
    const command = process.argv[2];
    if (command === 'fingerprint') {
        writeOutputs({ fingerprint: workspaceFingerprint() });
        return;
    }
    if (command !== 'plan') {
        throw new Error('Usage: logger-release.ts fingerprint | plan ...');
    }
    const previousPath = readArg('previous');
    const plan = planLoggerRelease({
        fingerprint: workspaceFingerprint(),
        previousManifestText:
            previousPath && fs.existsSync(previousPath)
                ? fs.readFileSync(previousPath, 'utf8')
                : null,
        force: readArg('force') === 'true',
        version: requireArg('version'),
        tag: requireArg('tag')
    });
    const out = requireArg('out');
    fs.mkdirSync(path.dirname(out), { recursive: true });
    fs.writeFileSync(out, plan.manifestText);
    writeOutputs({ build: String(plan.build), note: plan.note });
}

if (
    process.argv[1] &&
    import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href
) {
    try {
        main();
    } catch (error) {
        console.error(error);
        process.exitCode = 1;
    }
}

export {
    computeFingerprint,
    externalDependencyLines,
    fingerprintFiles,
    loggerLocalCrates,
    planLoggerRelease
};
