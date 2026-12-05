// Checks that the Mac app has one version everywhere and that its changelog
// knows it, so a bump in one file cannot slip through alone.
//
// The app version lives in package.json, tauri.conf.json and both Cargo.toml
// files. The first "## [x.y.z] - date" entry in companion/CHANGELOG.md must
// be that version; "## [Unveröffentlicht]" above it collects what comes next.

import { readFileSync } from 'node:fs';

// GitHub Actions treats log lines starting with "::" as commands. Only
// checked SemVer values reach the log, error text is escaped.
function escapeCommandData(text) {
  return String(text).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A');
}

function fail(message) {
  console.error(`::error::${escapeCommandData(message)}`);
  process.exit(1);
}

const SEMVER = /^\d+\.\d+\.\d+$/;
const read = (path) => readFileSync(path, 'utf8');
const cargoVersion = (path) => read(path).match(/^version\s*=\s*"([^"]*)"/m)?.[1];

const sources = {
  'companion/package.json': JSON.parse(read('companion/package.json')).version,
  'companion/src-tauri/tauri.conf.json': JSON.parse(read('companion/src-tauri/tauri.conf.json')).version,
  'companion/src-tauri/Cargo.toml': cargoVersion('companion/src-tauri/Cargo.toml'),
  'companion/core/Cargo.toml': cargoVersion('companion/core/Cargo.toml'),
};

const versions = new Set(Object.values(sources));
if (versions.size !== 1) fail(`App versions differ: ${JSON.stringify(sources)}`);
const [version] = versions;
if (!SEMVER.test(version ?? '')) fail('App version is not plain SemVer (x.y.z).');

// The first entry with a version number; "Unveröffentlicht" has none
const released = read('companion/CHANGELOG.md').match(/^## \[(\d+\.\d+\.\d+)\] - \d{4}-\d{2}-\d{2}/m)?.[1];
if (!released) fail('companion/CHANGELOG.md has no "## [x.y.z] - YYYY-MM-DD" entry.');
if (released !== version) fail(`App version ${version} but companion/CHANGELOG.md starts with ${released}.`);

console.log(`App version ${version} matches companion/CHANGELOG.md`);
