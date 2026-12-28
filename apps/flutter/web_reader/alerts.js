// Use the existing reader worker and the server's Web Push key.
// Only the device toggle may show the browser's permission prompt.
globalThis.wordperchAlerts = {
  get supported() { return typeof Notification === 'function'; },
  get name() {
    const ua = navigator.userAgent;
    const browser = ua.includes('Edg/') ? 'Edge' : ua.includes('Firefox/') ? 'Firefox'
      : ua.includes('OPR/') ? 'Opera' : ua.includes('Chrome/') ? 'Chrome'
      : ua.includes('Safari/') ? 'Safari' : wordperchWords.hostWebBrowser;
    const system = ['iPhone', 'iPad', 'Android', 'Mac OS X', 'Windows', 'CrOS', 'Linux'].find(s => ua.includes(s));
    const label = { 'Mac OS X': 'macOS', CrOS: 'ChromeOS' }[system] || system;
    return label ? wordperchWords.hostBrowserOn.replace('%1$s', browser).replace('%2$s', label) : browser;
  },
  get form() {
    const small = Math.min(screen.width, screen.height);
    const phone = (navigator.maxTouchPoints > 0 || matchMedia('(pointer: coarse)').matches) && small > 0 && small < 600;
    return innerWidth < 600 || (phone && innerWidth < 1100) ? 'phone' : innerWidth < 1100 ? 'tablet' : 'computer';
  },
  async allow() {
    if (!this.supported) return false;
    if (Notification.permission === 'granted') return true;
    try { return await Notification.requestPermission() === 'granted'; }
    catch (_) { return false; }
  },
  show(tag, title, body) {
    if (!this.supported || Notification.permission !== 'granted') return;
    try {
      if (navigator.serviceWorker?.controller) {
        navigator.serviceWorker.ready.then(reg => reg.showNotification(title, {body, tag})).catch(() => {});
      } else {
        new Notification(title, {body, tag});
      }
    } catch (_) { /* The Inbox remains available. */ }
  },
  async subscribe(key) {
    if (!isSecureContext || !navigator.serviceWorker || !('PushManager' in window)
        || !this.supported || Notification.permission !== 'granted') return null;
    try {
      const reg = await navigator.serviceWorker.getRegistration('./') ??
        await navigator.serviceWorker.register('sw.js', {scope: './'});
      await navigator.serviceWorker.ready;
      const raw = atob(key.replace(/-/g, '+').replace(/_/g, '/'));
      const bytes = Uint8Array.from(raw, c => c.charCodeAt(0));
      let sub = await reg.pushManager.getSubscription();
      if (sub) {
        const old = new Uint8Array(sub.options?.applicationServerKey || 0);
        if (old.length !== bytes.length || old.some((v, i) => v !== bytes[i])) {
          await sub.unsubscribe();
          sub = null;
        }
      }
      if (!sub) sub = await reg.pushManager.subscribe({userVisibleOnly: true, applicationServerKey: bytes});
      const {endpoint, keys} = sub.toJSON();
      return JSON.stringify({transport: 'webpush', endpoint, p256dh: keys.p256dh, auth: keys.auth});
    } catch (_) { return null; }
  },
  async unsubscribe() {
    if (!this.supported || Notification.permission !== 'granted' || !('PushManager' in window)) return;
    try {
      const reg = await navigator.serviceWorker?.getRegistration('./');
      const sub = await reg?.pushManager?.getSubscription();
      if (sub) await sub.unsubscribe();
    } catch (_) { /* Already unavailable. */ }
  }
};
