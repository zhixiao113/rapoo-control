// Syntax-checks every JS module under src/, scripts/ and tests/ so new files
// are covered without editing package.json.
import { readdirSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const files = ['src', 'scripts', 'tests'].flatMap((dir) =>
  readdirSync(root + dir, { recursive: true })
    .filter((name) => /\.(m?js)$/.test(name))
    .map((name) => `${dir}/${name.replaceAll('\\', '/')}`),
).sort();

let failed = 0;
for (const file of files) {
  const result = spawnSync(process.execPath, ['--check', file], { cwd: root, stdio: 'inherit' });
  if (result.status !== 0) failed += 1;
}
console.log(`checked ${files.length} files, ${failed} failed`);
process.exit(failed ? 1 : 0);
