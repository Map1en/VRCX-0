import { execFileSync } from 'node:child_process';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const crate = fileURLToPath(new URL('.', import.meta.url));
const pkg = new URL('pkg/', import.meta.url);

execFileSync(
    'wasm-pack',
    [
        'build',
        '--release',
        '--target',
        'nodejs',
        '--out-name',
        'vrchat_output_log'
    ],
    { cwd: crate, stdio: 'inherit' }
);

const manifestUrl = new URL('package.json', pkg);
const manifest = JSON.parse(readFileSync(manifestUrl, 'utf8'));
manifest.name = 'vrchat-output-log';
manifest.keywords = ['vrchat', 'log', 'parser', 'output-log'];
for (const license of ['LICENSE-MIT', 'LICENSE-APACHE']) {
    copyFileSync(
        new URL(`../vrchat-output-log/${license}`, import.meta.url),
        new URL(license, pkg)
    );
    if (!manifest.files.includes(license)) manifest.files.push(license);
}
writeFileSync(manifestUrl, `${JSON.stringify(manifest, null, 2)}\n`);
