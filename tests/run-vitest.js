// Starts Vitest from the spelling of the project path that Windows stores.
//
// Some Windows terminals, such as the one built into VS Code, report the drive letter
// in lower case (`c:\…`). Vitest 5 then loads its own modules under both spellings and
// every test file fails with "Vitest failed to find the current suite".
// `realpathSync.native` returns the stored spelling (`C:\…`); elsewhere it changes nothing.
import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const root = realpathSync.native(process.cwd());
process.chdir(root);
await import(pathToFileURL(join(root, 'node_modules', 'vitest', 'vitest.mjs')).href);
