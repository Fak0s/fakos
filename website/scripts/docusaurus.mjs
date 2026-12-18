import {createRequire} from 'node:module';
import path from 'node:path';
import {pathToFileURL} from 'node:url';

const require = createRequire(import.meta.url);
const semver = require('semver');
const version = process.versions.node;

if (semver.prerelease(version)) {
  const stable = `${semver.major(version)}.${semver.minor(version)}.${semver.patch(version)}`;
  if (semver.satisfies(stable, '>=20.0.0')) {
    Object.defineProperty(process, 'version', {
      configurable: true,
      value: `v${stable}`,
    });
  }
}

const cli = path.resolve('node_modules/@docusaurus/core/bin/docusaurus.mjs');
await import(pathToFileURL(cli).href);
