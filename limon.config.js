// Git hooks and commit message rules. CONTRIBUTING.md explains each rule.
import { defineConfig } from '@tedem/limon';

export default defineConfig({
  commitMessage: {
    style: 'strict',
    rules: {
      // What each kind of file is in this project. The app is what people run: the Rust crates,
      // the desktop UI and its Tauri shell. The files a release changes (CONTRIBUTING.md,
      // "Releases") are build files, so the release commit is `build: release x.y.z`.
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
            'apps/desktop/src-tauri/build.rs',
            // Window settings and the content security policy live here, next to the version.
            'apps/desktop/src-tauri/tauri.conf.json',
          ],
          tests: ['crates/*/tests/**'],
          build: [
            '.gitattributes',
            'Cargo.toml',
            'Cargo.lock',
            'crates/*/Cargo.toml',
            'apps/desktop/src-tauri/Cargo.toml',
            'apps/desktop/src-tauri/tauri.conf.json',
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
      // A breaking change is marked by `!` after the type, a `BREAKING CHANGE:` footer, or both.
      'breaking-change-both': [0],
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
  fileSize: '5 MB',
  lockfile: true,
  staged: {
    // Formats only the staged Rust files, in the workspace's edition.
    '*.rs': ['rustfmt --edition 2024'],
    // TypeScript is checked as a whole, since a change in one file can break another.
    'apps/desktop/**/*.{ts,tsx}': () => 'npm --prefix apps/desktop exec -- tsc --noEmit -p apps/desktop/tsconfig.json',
  },

  // Before each push: formatting, Clippy, the tests and the UI build.
  prePush: 'npm run check',

  agents: true,
});
