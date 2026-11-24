// Reads the current version and its release notes for CI and the release
// workflow. Fails if firmware and changelog disagree, so a half-done release
// can never be tagged.
//
// Inputs (environment):
//   VERSION_HEADER  path to version.h with #define FW_VERSION "x.y.z"
//   CHANGELOG       path to CHANGELOG.md (Keep a Changelog, "## [x.y.z] - date")
// Outputs:
//   version=<x.y.z> in $GITHUB_OUTPUT, notes in release-notes.md

import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';

// GitHub Actions treats log lines starting with "::" as commands. Changelog
// content therefore only goes to release-notes.md, and error messages are
// escaped so a newline in a value cannot start a command line.
function escapeCommandData(text) {
  return String(text).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A');
}

function fail(message) {
  console.error(`::error::${escapeCommandData(message)}`);
  process.exit(1);
}

const headerPath = process.env.VERSION_HEADER;
const changelogPath = process.env.CHANGELOG;
if (!headerPath || !changelogPath) fail('VERSION_HEADER and CHANGELOG must be set.');

const version = readFileSync(headerPath, 'utf8').match(/^#define\s+FW_VERSION\s+"([^"]*)"/m)?.[1];
if (!version) fail(`No FW_VERSION in ${headerPath}.`);
// Plain SemVer only, so nothing unexpected ends up in tag names or commands.
if (!/^\d+\.\d+\.\d+$/.test(version)) fail(`Invalid version: ${version}`);

// Split into "## [x.y.z] - date" sections; the first one must be this version.
const sections = readFileSync(changelogPath, 'utf8').split(/^## /m).slice(1);
const head = sections[0]?.match(/^\[([^\]]+)\]\s*-\s*(\d{4}-\d{2}-\d{2})/);
if (!head) fail(`${changelogPath} has no "## [x.y.z] - YYYY-MM-DD" entry.`);
if (head[1] !== version) fail(`Version mismatch: ${headerPath}=${version}, ${changelogPath}=${head[1]}`);

const body = sections[0].split('\n').slice(1).join('\n').trim();
if (!/^- /m.test(body)) fail(`The changelog entry for ${version} has no items.`);

const date = new Date(`${head[2]}T12:00:00Z`).toLocaleDateString('de-DE');
writeFileSync('release-notes.md', `Veröffentlicht am ${date}.\n\n${body.replace(/^### /gm, '## ')}\n`);
if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `version=${version}\n`);
// Only checked values in the log.
console.log(`Version ${version} matches the changelog, notes in release-notes.md`);
