#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..');
const GEMINI_DIR = path.join(os.homedir(), '.gemini');
const CONFIG_DIR = path.join(GEMINI_DIR, 'config');
const PLUGIN_DEST = path.join(CONFIG_DIR, 'plugins', 'agy-cost-dashboard');
const TRACKER_DEST = path.join(GEMINI_DIR, 'agy-cost-tracker');
const HOOKS_PATH = path.join(CONFIG_DIR, 'hooks.json');

const args = new Set(process.argv.slice(2));
const skipNpm = args.has('--skip-npm');
const skipHooks = args.has('--skip-hooks');
const skipBackfill = args.has('--skip-backfill');

function copyDirRecursive(src, dest, excludeNames = new Set()) {
  fs.mkdirSync(dest, { recursive: true });
  for (const entry of fs.readdirSync(src, { withFileTypes: true })) {
    if (excludeNames.has(entry.name)) continue;
    const srcPath = path.join(src, entry.name);
    const destPath = path.join(dest, entry.name);
    if (entry.isDirectory()) {
      copyDirRecursive(srcPath, destPath, excludeNames);
    } else if (entry.isFile()) {
      fs.copyFileSync(srcPath, destPath);
    }
  }
}

function writeJsonAtomic(filePath, data) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true });
  const tmpPath = `${filePath}.${process.pid}.tmp`;
  fs.writeFileSync(tmpPath, `${JSON.stringify(data, null, 2)}\n`, 'utf8');
  try {
    fs.renameSync(tmpPath, filePath);
  } catch {
    fs.copyFileSync(tmpPath, filePath);
    try {
      fs.unlinkSync(tmpPath);
    } catch {
      // ignore temp cleanup failure
    }
  }
}

function installTracker() {
  const srcDir = path.join(REPO_ROOT, 'tracker');
  fs.mkdirSync(TRACKER_DEST, { recursive: true });
  for (const file of ['app-cost-hook.mjs', 'lib.mjs', 'report.mjs', 'backfill.mjs']) {
    const src = path.join(srcDir, file);
    if (fs.existsSync(src)) {
      fs.copyFileSync(src, path.join(TRACKER_DEST, file));
    }
  }
  const destConfig = path.join(TRACKER_DEST, 'config.json');
  const exampleConfig = path.join(srcDir, 'config.example.json');
  if (!fs.existsSync(destConfig) && fs.existsSync(exampleConfig)) {
    fs.copyFileSync(exampleConfig, destConfig);
    console.log(`Created default config: ${destConfig}`);
  } else if (fs.existsSync(destConfig)) {
    console.log(`Kept existing config:   ${destConfig}`);
  }
  console.log(`Installed tracker:      ${TRACKER_DEST}`);
}

function installPlugin() {
  const srcDir = path.join(REPO_ROOT, 'plugin');
  copyDirRecursive(srcDir, PLUGIN_DEST, new Set(['node_modules']));
  console.log(`Installed plugin:       ${PLUGIN_DEST}`);

  if (skipNpm) {
    console.log('Skipped npm install (--skip-npm).');
    return;
  }

  const result =
    process.platform === 'win32'
      ? spawnSync('npm ci --omit=dev', { cwd: PLUGIN_DEST, stdio: 'inherit', shell: true })
      : spawnSync('npm', ['ci', '--omit=dev'], { cwd: PLUGIN_DEST, stdio: 'inherit' });
  if (result.status !== 0) {
    console.warn(
      `\nWarning: "npm ci --omit=dev" exited with code ${result.status ?? 'unknown'}.\n` +
        `Run it manually inside: ${PLUGIN_DEST}`,
    );
  }
}

function mergeHooks() {
  if (skipHooks) {
    console.log('Skipped hooks.json update (--skip-hooks).');
    return;
  }

  let existing = {};
  if (fs.existsSync(HOOKS_PATH)) {
    const raw = fs.readFileSync(HOOKS_PATH, 'utf8').trim();
    if (raw) {
      try {
        const parsed = JSON.parse(raw);
        if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
          existing = parsed;
        } else {
          throw new Error('Top-level JSON value must be an object.');
        }
      } catch (err) {
        console.warn(
          `\nWarning: Could not parse existing ${HOOKS_PATH} (${err.message}).\n` +
            'Skipping hooks.json merge to avoid overwriting your hooks.',
        );
        return;
      }
    }
  }

  const hookScript = path.join(TRACKER_DEST, 'app-cost-hook.mjs');
  const command =
    process.platform === 'win32'
      ? `call "${process.execPath}" "${hookScript}"`
      : `"${process.execPath}" "${hookScript}"`;
  existing['agy-cost-tracker'] = {
    Stop: [{ type: 'command', command, timeout: 5 }],
    PreInvocation: [{ type: 'command', command, timeout: 5 }],
  };

  writeJsonAtomic(HOOKS_PATH, existing);
  console.log(`Updated hooks config:   ${HOOKS_PATH}`);
}

function runBackfill() {
  if (skipBackfill) {
    console.log('Skipped history backfill (--skip-backfill).');
    return;
  }

  const installedBackfill = path.join(TRACKER_DEST, 'backfill.mjs');
  const repoBackfill = path.join(REPO_ROOT, 'scripts', 'backfill.mjs');
  const backfillScript = fs.existsSync(installedBackfill) ? installedBackfill : repoBackfill;
  if (!fs.existsSync(backfillScript)) {
    console.warn(
      `\nWarning: Could not find backfill script at ${installedBackfill} or ${repoBackfill}.\n` +
        'Skipping initial history backfill.',
    );
    return;
  }

  console.log('\nRunning initial history backfill...');
  const result = spawnSync(process.execPath, [backfillScript, '--cycle'], { stdio: 'inherit' });
  if (result.status !== 0) {
    console.warn(
      `\nWarning: Initial history backfill exited with code ${result.status ?? 'unknown'}.\n` +
        'You can re-run it manually with: node scripts/backfill.mjs --cycle',
    );
  }
}

function main() {
  console.log('Installing AGY Token & Cost Tracker...\n');
  installTracker();
  installPlugin();
  mergeHooks();
  runBackfill();

  console.log('\nDone. Suggested next steps:');
  console.log(`  1. ${skipBackfill ? 'Backfill recent local history (preview first):' : 'Initial history backfill ran automatically; re-run anytime (preview first):'}`);
  console.log('     node scripts/backfill.mjs --cycle --dry-run');
  console.log('     node scripts/backfill.mjs --cycle');
  console.log('  2. Check your CLI summary:');
  console.log(`     node "${path.join(TRACKER_DEST, 'report.mjs')}"`);
  console.log('  3. Restart Antigravity to load the Cost Dashboard side-pane plugin and hooks.');
  console.log('  4. Optional: build the native desktop dashboard (requires Rust):');
  console.log('     cd desktop && cargo build --release');
  console.log(`  5. Edit monthlySubUsd, billingResetDay, or pricingPer1M in: ${path.join(TRACKER_DEST, 'config.json')}`);
}

main();
