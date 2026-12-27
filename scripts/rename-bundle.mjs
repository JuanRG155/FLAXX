// Renombra el instalador generado por `tauri build` para quitarle la version y
// la arquitectura del nombre del archivo:
//   FLAXX_0.1.0_x64-setup.exe  ->  FLAXX-setup.exe
// Tauri no permite configurar esto (siempre usa productName + version), por eso
// se ejecuta este script justo despues de compilar.
import { existsSync, readdirSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const conf = JSON.parse(readFileSync(join(root, 'src-tauri', 'tauri.conf.json'), 'utf8'));
const product = conf.productName; // "FLAXX"

// Carpeta donde Tauri deja el instalador NSIS.
const dir = join(root, 'src-tauri', 'target', 'release', 'bundle', 'nsis');
if (!existsSync(dir)) {
  console.log('[rename-bundle] No hay bundle NSIS todavia; nada que renombrar.');
  process.exit(0);
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
// Coincide con "FLAXX_<version>_<arch>-setup.exe" y su firma ".exe.sig".
const pattern = new RegExp(`^${escape(product)}_.+?-setup(\\.exe(?:\\.sig)?)$`);

let count = 0;
for (const name of readdirSync(dir)) {
  const match = name.match(pattern);
  if (!match) continue;
  const target = `${product}-setup${match[1]}`;
  const targetPath = join(dir, target);
  rmSync(targetPath, { force: true }); // evita error si ya existia de un build previo
  renameSync(join(dir, name), targetPath);
  console.log(`[rename-bundle] ${name}  ->  ${target}`);
  count++;
}
console.log(`[rename-bundle] ${count} archivo(s) renombrado(s).`);
