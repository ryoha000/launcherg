import { mount } from 'svelte'
import App from './App.svelte'
import 'virtual:uno.css'
import '@unocss/reset/tailwind-compat.css'
import '@fontsource/space-mono/latin-400.css'
import './index.scss'
import 'tippy.js/dist/tippy.css'
import 'simplebar'
import 'simplebar/dist/simplebar.min.css'
import './toast.scss'

const app = mount(App, { target: document.getElementById('app')! })

export default app
