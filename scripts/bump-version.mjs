#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SEMVER_RE = /^\d+\.\d+\.\d+$/;

const CARGO_TOML_PATH = path.join(ROOT, 'src-tauri', 'Cargo.toml');
const CARGO_LOCK_PATH = path.join(ROOT, 'src-tauri', 'Cargo.lock');
const TAURI_CONF_PATH = path.join(ROOT, 'src-tauri', 'tauri.conf.json');
const ROOT_PKG_PATH = path.join(ROOT, 'package.json');
const ROOT_LOCK_PATH = path.join(ROOT, 'package-lock.json');

function fail(message) {
  console.error(`Error: ${message}`);
  process.exit(1);
}

function stripLeadingV(value) {
  return value.startsWith('v') ? value.slice(1) : value;
}

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, 'utf8'));
}

function writeJson(filePath, data, eol = '\n') {
  const serialized = JSON.stringify(data, null, 2) + '\n';
  fs.writeFileSync(filePath, eol === '\r\n' ? serialized.replace(/\n/g, '\r\n') : serialized, 'utf8');
}

function detectEol(content) {
  return content.includes('\r\n') ? '\r\n' : '\n';
}

function readCargoPackageVersion(content) {
  const sectionMatch = content.match(/^\[package\][ \t]*\r?\n([\s\S]*?)(?=^\[|(?![\s\S]))/m);
  if (!sectionMatch) {
    fail('Could not find [package] section in src-tauri/Cargo.toml');
  }
  const versionMatch = sectionMatch[1].match(/^version\s*=\s*"([^"]+)"/m);
  if (!versionMatch) {
    fail('Could not find version = "..." inside [package] in src-tauri/Cargo.toml');
  }
  return versionMatch[1];
}

function updateCargoPackageVersion(content, nextVersion) {
  let replaced = false;
  const updated = content.replace(
    /(^\[package\][ \t]*\r?\n)([\s\S]*?)(?=^\[|(?![\s\S]))/m,
    (full, header, body) => {
      const nextBody = body.replace(/^(version\s*=\s*)"[^"]+"/m, (_, prefix) => {
        replaced = true;
        return `${prefix}"${nextVersion}"`;
      });
      return `${header}${nextBody}`;
    }
  );
  if (!replaced) {
    fail('Failed to update version inside [package] in src-tauri/Cargo.toml');
  }
  return updated;
}

function readCargoLockPackageVersion(lockContent, pkgName) {
  const re = new RegExp(
    `\\[\\[package\\]\\]\\r?\\nname\\s*=\\s*"${pkgName}"\\r?\\nversion\\s*=\\s*"([^"]+)"`,
    'm'
  );
  const m = lockContent.match(re);
  return m ? m[1] : null;
}

function readAllVersions() {
  const entries = [
    {
      file: 'src-tauri/Cargo.toml',
      version: readCargoPackageVersion(fs.readFileSync(CARGO_TOML_PATH, 'utf8')),
    },
    { file: 'src-tauri/tauri.conf.json', version: readJson(TAURI_CONF_PATH).version },
    { file: 'package.json', version: readJson(ROOT_PKG_PATH).version },
  ];

  if (fs.existsSync(ROOT_LOCK_PATH)) {
    const lock = readJson(ROOT_LOCK_PATH);
    entries.push({ file: 'package-lock.json', version: lock.version });
    if (lock.packages && lock.packages['']) {
      entries.push({ file: 'package-lock.json (packages[""])', version: lock.packages[''].version });
    }
  }
  if (fs.existsSync(CARGO_LOCK_PATH)) {
    const cargoLock = fs.readFileSync(CARGO_LOCK_PATH, 'utf8');
    entries.push({
      file: 'src-tauri/Cargo.lock (wheninrom)',
      version: readCargoLockPackageVersion(cargoLock, 'wheninrom'),
    });
  }

  return entries;
}

function checkVersions(expectedRaw) {
  const entries = readAllVersions();
  const expected = expectedRaw ? stripLeadingV(expectedRaw) : null;

  if (expected && !SEMVER_RE.test(expected)) {
    fail(`Expected version "${expectedRaw}" is not valid SemVer (expected X.Y.Z or vX.Y.Z).`);
  }

  let hasError = false;
  const firstVersion = entries[0].version;

  for (const entry of entries) {
    if (typeof entry.version !== 'string' || !SEMVER_RE.test(entry.version)) {
      console.error(`Invalid SemVer in ${entry.file}: ${entry.version}`);
      hasError = true;
    } else if (entry.version !== firstVersion) {
      hasError = true;
    } else if (expected && entry.version !== expected) {
      hasError = true;
    }
  }

  if (hasError) {
    console.error('Version mismatch detected:');
    if (expected) {
      console.error(`  expected: ${expected}`);
    }
    for (const entry of entries) {
      console.error(`  ${entry.file}: ${entry.version}`);
    }
    process.exit(1);
  }

  console.log(`Versions in sync: ${firstVersion}`);
  return firstVersion;
}

function computeNextVersion(current, targetArg) {
  if (!SEMVER_RE.test(current)) {
    fail(`Current version "${current}" in src-tauri/Cargo.toml is not valid SemVer (X.Y.Z).`);
  }
  const [major, minor, patch] = current.split('.').map(Number);
  if (targetArg === 'patch') return `${major}.${minor}.${patch + 1}`;
  if (targetArg === 'minor') return `${major}.${minor + 1}.0`;
  if (targetArg === 'major') return `${major + 1}.0.0`;

  const explicit = stripLeadingV(targetArg);
  if (!SEMVER_RE.test(explicit)) {
    fail(`Invalid version argument "${targetArg}". Use patch, minor, major, or X.Y.Z.`);
  }
  return explicit;
}

function updateJsonVersionFile(filePath, nextVersion, { isLockfile = false } = {}) {
  if (!fs.existsSync(filePath)) return false;
  const raw = fs.readFileSync(filePath, 'utf8');
  const eol = detectEol(raw);
  const data = JSON.parse(raw);
  data.version = nextVersion;
  if (isLockfile && data.packages && data.packages['']) {
    data.packages[''].version = nextVersion;
  }
  writeJson(filePath, data, eol);
  return true;
}

function resolveCargoBin() {
  if (process.platform === 'win32') {
    const fallback = path.join(os.homedir(), '.cargo', 'bin', 'cargo.exe');
    try {
      execFileSync('cargo', ['--version'], { stdio: 'ignore' });
      return 'cargo';
    } catch (err) {
      if (err && err.code === 'ENOENT' && fs.existsSync(fallback)) {
        return fallback;
      }
      throw err;
    }
  }
  return 'cargo';
}

function runGit(args, options = {}) {
  return execFileSync('git', args, {
    cwd: ROOT,
    encoding: 'utf8',
    stdio: options.capture ? ['ignore', 'pipe', 'pipe'] : 'inherit',
  });
}

function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args.includes('--help') || args.includes('-h')) {
    console.log('Usage:');
    console.log('  node scripts/bump-version.mjs --check [vX.Y.Z|X.Y.Z]');
    console.log('  node scripts/bump-version.mjs <patch|minor|major|X.Y.Z> [--no-git]');
    process.exit(args.length === 0 ? 1 : 0);
  }

  if (args[0] === '--check') {
    checkVersions(args[1]);
    return;
  }

  const noGit = args.includes('--no-git');
  const positional = args.filter((a) => !a.startsWith('-'));
  if (positional.length !== 1) {
    fail('Provide exactly one target: patch, minor, major, or X.Y.Z.');
  }

  const cargoRaw = fs.readFileSync(CARGO_TOML_PATH, 'utf8');
  const current = readCargoPackageVersion(cargoRaw);
  const next = computeNextVersion(current, positional[0]);

  if (next === current) {
    fail(`Target version ${next} is already the current version.`);
  }

  // Validate Cargo.toml update pattern and required JSON files before mutating
  const updatedCargo = updateCargoPackageVersion(cargoRaw, next);
  for (const required of [TAURI_CONF_PATH, ROOT_PKG_PATH]) {
    if (!fs.existsSync(required)) {
      fail(`Required file is missing: ${required}`);
    }
    readJson(required);
  }

  const tag = `v${next}`;
  if (!noGit) {
    const status = runGit(['status', '--porcelain'], { capture: true }).trim();
    if (status.length > 0) {
      fail('Working tree is not clean. Commit or stash your changes first, or pass --no-git.');
    }
    const existingTag = runGit(['tag', '-l', tag], { capture: true }).trim();
    if (existingTag === tag) {
      fail(`Git tag ${tag} already exists.`);
    }
  }

  // Update src-tauri/Cargo.toml ([package] only)
  fs.writeFileSync(CARGO_TOML_PATH, updatedCargo, 'utf8');

  // Update JSON manifests and lockfiles
  const touched = ['src-tauri/Cargo.toml'];
  if (updateJsonVersionFile(TAURI_CONF_PATH, next)) {
    touched.push('src-tauri/tauri.conf.json');
  }
  if (updateJsonVersionFile(ROOT_PKG_PATH, next)) {
    touched.push('package.json');
  }
  if (updateJsonVersionFile(ROOT_LOCK_PATH, next, { isLockfile: true })) {
    touched.push('package-lock.json');
  }

  // Refresh src-tauri/Cargo.lock offline
  const cargoBin = resolveCargoBin();
  execFileSync(
    cargoBin,
    ['metadata', '--manifest-path', CARGO_TOML_PATH, '--format-version', '1', '--offline'],
    {
      cwd: ROOT,
      stdio: ['ignore', 'ignore', 'inherit'],
    }
  );
  if (fs.existsSync(CARGO_LOCK_PATH)) {
    touched.push('src-tauri/Cargo.lock');
  }

  // Verify consistency across all manifests
  checkVersions(next);

  console.log(`Bumped version: ${current} -> ${next}`);
  console.log(`Updated files: ${touched.join(', ')}`);

  if (!noGit) {
    runGit(['add', ...touched]);
    runGit(['commit', '-m', `chore: release ${tag}`]);
    runGit(['tag', tag]);
    console.log('');
    console.log(`Created commit and tag ${tag}.`);
    console.log('To publish this release, run:');
    console.log('  git push origin main --follow-tags');
  } else {
    console.log('');
    console.log('Skipped git commit/tag (--no-git).');
    console.log(`Remember to commit these files and create tag ${tag} when ready.`);
  }
}

main();
