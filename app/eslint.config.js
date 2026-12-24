// A light check of the window's scripts: mistakes, not style. Run from this folder:
//   npx eslint@9 shell/ui
export default [
  {
    files: ['shell/ui/**/*.js'],
    languageOptions: {
      ecmaVersion: 2023,
      sourceType: 'script',
      globals: Object.fromEntries(
        ['window', 'document', 'console', 'setTimeout', 'clearTimeout', 'setInterval', 'requestAnimationFrame', 'cancelAnimationFrame', 'performance',
          'matchMedia', 'addEventListener', 'APP', 'screen', 'location', 'parent', 'innerWidth', 'innerHeight', 'getComputedStyle', 'navigator'].map(n => [n, 'readonly'])
      )
    },
    rules: {
      'no-undef': 'error',
      'no-unused-vars': ['error', { args: 'none', varsIgnorePattern: '^_|^[xfh]$', ignoreRestSiblings: true }],
      'no-dupe-keys': 'error',
      'no-dupe-args': 'error',
      'no-unreachable': 'error',
      'no-cond-assign': 'error',
      'no-self-assign': 'error',
      'use-isnan': 'error',
      'valid-typeof': 'error'
    }
  }
];
