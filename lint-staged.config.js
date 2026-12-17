// Runs on staged files before every commit.

export default {
  // Formats only the staged Rust files, in the workspace's edition.
  '*.rs': ['rustfmt --edition 2024'],
  // TypeScript is checked as a whole, since a change in one file can break another.
  'apps/desktop/**/*.{ts,tsx}': () => 'npm --prefix apps/desktop exec -- tsc --noEmit -p apps/desktop/tsconfig.json',
};
