/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,jsx,ts,tsx}'],
  theme: {
    extend: {
      fontFamily: {
        sans: ['"Plus Jakarta Sans"', 'system-ui', '-apple-system', 'sans-serif'],
        mono: ['ui-monospace', 'SFMono-Regular', 'Menlo', 'Monaco', 'Consolas', 'monospace'],
      },
      colors: {
        void: '#090a0e',
        surface: '#101218',
        surface2: '#161922',
        surface3: '#1d212d',
        ink: '#f4f6fb',
        muted: '#9ca3b5',
        faint: '#687085',
        crimson: '#FA243C',
        skyaccent: '#38bdf8',
        cobalt: '#2563eb',
        mint: '#30D158',
        amber: '#FF9F0A',
      },
      boxShadow: {
        card: '0 18px 50px rgba(0, 0, 0, .42), inset 0 1px 0 rgba(255, 255, 255, .05)',
        hero: '0 36px 110px rgba(0, 0, 0, .72), 0 0 90px rgba(250, 36, 60, .14)',
        btn: '0 1px 2px rgba(0, 0, 0, .35), 0 10px 28px rgba(255, 255, 255, .10)',
      },
    },
  },
  plugins: [],
};
