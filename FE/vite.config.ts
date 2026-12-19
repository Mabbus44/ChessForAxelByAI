import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const BE_ORIGIN = 'http://localhost:3000';

const API_PATHS = ['/state', '/has_moved_on', '/start_game', '/move', '/give_up'];

export default defineConfig({
  plugins: [react()],
  server: {
    proxy: Object.fromEntries(API_PATHS.map((path) => [path, BE_ORIGIN]))
  }
});
