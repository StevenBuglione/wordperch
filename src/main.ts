import '@astryxdesign/core/reset.css'
import '@astryxdesign/core/astryx.css'
import '@fontsource/instrument-serif/latin-400.css'
import './style.css'
import { Capacitor } from '@capacitor/core'
import { mount } from './app'

import {attachNativeHost,nativeHostPort} from './perch-host'

const nativeHost = nativeHostPort()
const onHomeScreen = /\/(?:wordperch|flowread)\/reader\/?$/.test(location.pathname)
const native = Capacitor.isNativePlatform()
const hostedGateway = onHomeScreen ? new URL(location.pathname.replace(/\/reader\/?$/, ''), location.origin).href : undefined
const sharedGateway = !onHomeScreen ? import.meta.env.VITE_WORDPERCH_SHARED_GATEWAY || undefined : undefined
const app = mount({native: (native && !nativeHost) || onHomeScreen, hostedGateway, sharedGateway})
if(nativeHost) attachNativeHost(app,nativeHost)
if (onHomeScreen && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('./sw.js').catch(() => {})
}
if (!native && !onHomeScreen && !new URLSearchParams(location.search).has('phone')) {
  void import('./glasses').then(({ connectGlasses }) => connectGlasses(app)).catch(error => {
    console.warn('Even Hub is unavailable', error)
  })
}
