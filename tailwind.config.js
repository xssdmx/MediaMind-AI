/** @type {import('tailwindcss').Config} */
export default {
  content: [
    "./index.html",
    "./src/**/*.{js,ts,jsx,tsx}",
  ],
  theme: {
    extend: {
      colors: {
        primary: {
          50: '#f5f3ff',
          100: '#ede9fe',
          200: '#ddd6fe',
          300: '#c4b5fd',
          400: '#a89df5',
          500: '#8b7cf0',
          600: '#6c5ce7',
          700: '#5847d6',
          800: '#4939b5',
          900: '#3d3190',
          950: '#251d52',
        },
        surface: {
          50: '#f5f5f7',
          100: '#e8e8ed',
          200: '#ceced8',
          300: '#aaaab8',
          400: '#898996',
          500: '#6e6e7b',
          600: '#51515d',
          700: '#373740',
          800: '#23242c',
          900: '#17191f',
          950: '#101116',
        },
        accent: '#dfff76',
      },
      fontFamily: {
        sans: ['DM Sans', 'Inter', 'ui-sans-serif', 'system-ui', 'sans-serif'],
      },
      boxShadow: {
        glow: '0 10px 34px rgba(108, 92, 231, 0.24)',
        panel: '0 18px 50px rgba(0, 0, 0, 0.28)',
      },
    },
  },
  plugins: [],
}
