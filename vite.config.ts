import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// In a browser the engine is behind `cargo run --bin bridge`.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { host: '127.0.0.1', port: 5196, strictPort: true, proxy: { '/api': 'http://127.0.0.1:5197' }, watch: { ignored: ['**/target/**'] } },
  build: { target: 'safari15', chunkSizeWarningLimit: 900 },
})
