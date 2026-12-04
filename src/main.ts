import './style.css'
import { Capacitor } from '@capacitor/core'
import { mount } from './app'

const onHomeScreen = /\/flowread\/reader\/?$/.test(location.pathname)
const native = Capacitor.isNativePlatform()
const app = mount({native: native || onHomeScreen})
if (onHomeScreen && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./sw.js').catch(() => {})
}
if (!native && !onHomeScreen && !new URLSearchParams(location.search).has('phone')) {
  void import('./glasses').then(({ connectGlasses }) => connectGlasses(app)).catch(error => {
    console.warn('Even Hub is unavailable', error)
  })
}
