import { cp, mkdir, access } from "node:fs/promises";
import { resolve } from "node:path";

const source = resolve(process.cwd(), "src-tauri", "icons");
const destination = resolve(process.cwd(), "public", "icons");

try {
  await access(source);
} catch {
  throw new Error(`Required Tauri icon directory was not found: ${source}`);
}

await mkdir(destination, { recursive: true });
await cp(source, destination, { recursive: true, force: true });
