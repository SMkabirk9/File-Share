import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
// Old phones open this page too, so the output stays conservative.
export default defineConfig({ plugins: [svelte()], build: { target: ['chrome87', 'safari14', 'firefox85'], assetsInlineLimit: 0 } })
