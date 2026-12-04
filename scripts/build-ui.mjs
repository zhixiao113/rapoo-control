import { cp, rm } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const dist = fileURLToPath(new URL('../dist/', import.meta.url));

await rm(dist, { recursive: true, force: true });
for (const name of ['index.html', 'src', 'assets']) {
  await cp(root + name, dist + name, { recursive: true });
}
console.log('ui copied to dist/');
