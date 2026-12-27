// Git hooks and commit message rules, all run by Solo: https://github.com/tedem/solo#configure.
// CONTRIBUTING.md explains them.
import { defineConfig } from '@tedem/solo';

export default defineConfig({
  commitMessage: {
    style: 'strict',
    rules: {
      // What each kind of file is in this project. The app is what people run: the Rust crates,
      // the desktop UI and its Tauri shell. The files a release changes (CONTRIBUTING.md,
      // "Releases") are build files, so the release commit may change them.
      'type-fits-files': [
        2,
        'always',
        {
          app: [
            'crates/*/src/**',
            'apps/desktop/index.html',
            'apps/desktop/public/**',
            'apps/desktop/src/**',
            'apps/desktop/src-tauri/src/**',
            'apps/desktop/src-tauri/capabilities/**',
            'apps/desktop/src-tauri/icons/**',
            'apps/desktop/src-tauri/licenses/**',
            'apps/desktop/src-tauri/windows/**',
            // Window settings and the content security policy live here, next to the version.
            'apps/desktop/src-tauri/tauri.conf.json',
          ],
          tests: ['crates/*/tests/**', 'apps/desktop/src/**/*.test.ts'],
          build: [
            '.gitattributes',
            '.npmrc',
            'scripts/**',
            'apps/desktop/.npmrc',
            'Cargo.toml',
            'Cargo.lock',
            'crates/*/Cargo.toml',
            'apps/desktop/src-tauri/Cargo.toml',
            'apps/desktop/src-tauri/build.rs',
            'apps/desktop/src-tauri/tauri.conf.json',
            // The settings of one system or of the release: `tauri.macos.conf.json` and the like.
            'apps/desktop/src-tauri/tauri.*.conf.json',
            'package.json',
            'package-lock.json',
            'apps/desktop/package.json',
            'apps/desktop/package-lock.json',
            'apps/desktop/vite.config.ts',
            'apps/desktop/tsconfig.json',
            'apps/desktop/tsconfig.node.json',
            'CHANGELOG.md',
          ],
          docs: ['**/*.md'],
          ci: ['.github/workflows/**'],
          server: false,
        },
      ],
      'names-spelled-by-makers': [
        2,
        'always',
        {
          add: ['Netwend', 'Tauri', 'Rust', 'Cargo', 'WARP', 'Cloudflare', 'macOS', 'WireGuard', 'DoH'],
          remove: ['Laravel', 'PHPStan', 'Wayfinder'],
        },
      ],
    },
  },

  // Before each commit.
  secrets: true,
  conflicts: true,
  debug: true,
  whitespace: true,
  fileNames: true,
  fileSize: '5 MB',
  lockfile: true,
  author: true,
  branch: { words: 5 },
  // One writing style in the lines a commit adds to Markdown and text files.
  text: { style: 'strict' },
  staged: {
    // Formats only the staged Rust files, in the workspace's edition.
    '*.rs': ['rustfmt --edition 2024'],
    // TypeScript is checked as a whole, since a change in one file can break another.
    'apps/desktop/**/*.{ts,tsx}': () => 'npm --prefix apps/desktop exec -- tsc --noEmit -p apps/desktop/tsconfig.json',
  },

  // Before each push: formatting, Clippy, the tests, and the UI build.
  prePush: ['npm run check'],
  // Straight to main is fine; its history stays.
  protect: { direct: true },
  history: true,
  tags: { name: true, keep: true, commit: true, verify: true },
  release: { verbs: true },

  // Written on this computer only. With `limits`, agents leave pushing to a person.
  agents: { limits: true },
});
