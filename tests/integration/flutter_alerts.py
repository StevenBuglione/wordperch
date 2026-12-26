"""Exercise actual notification settings with synthetic OS and push endpoints only."""
import re
from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, open_reader, reading_server, sign_out
from wording import WORDS

DEVICE = """() => {
  const log = window.alertLog = { asked: 0, subscriptions: 0, removed: 0 };
  class Notice {
    static permission = 'default';
    static async requestPermission() {
      log.asked++;
      return this.permission = log.asked === 1 ? 'denied' : 'granted';
    }
  }
  Object.defineProperty(window, 'Notification', { value: Notice });
  Object.defineProperty(window, 'PushManager', { value: class {} });
  let active = null;
  const pushManager = {
    getSubscription: async () => active,
    subscribe: async options => {
      if (!options.userVisibleOnly || !options.applicationServerKey.length) throw Error('Missing subscription options');
      log.subscriptions++;
      return active = {
        options,
        toJSON: () => ({endpoint: 'https://synthetic.invalid/news', keys: {p256dh: 'test', auth: 'fixture'}}),
        unsubscribe: async () => { log.removed++; active = null; }
      };
    }
  };
  const reg = {pushManager};
  Object.defineProperty(navigator, 'serviceWorker', {value: {
    register: async () => reg, ready: Promise.resolve(reg), getRegistration: async () => reg
  }});
  if (location.protocol === 'http:') localStorage.setItem('wordperch.push.device', 'legacyDeviceTest');
}"""


def verify(engine, width, height):
    errors, calls = [], []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, service_workers="block")

        def push(route):
            req = route.request
            if req.url.endswith("/config"):
                route.fulfill(json={"webPushKey": "AQID", "relay": False})
                return
            assert req.url.startswith(wp.origin + "/api/v2/me/push/legacyDeviceTest")
            calls.append((req.method, req.post_data_json if req.method == "PUT" else {}))
            route.fulfill(json={"sent": True} if req.method == "POST" else {})

        page.route("**/api/v2/me/push/**", push)
        page.add_init_script("("+DEVICE+")()")
        page.goto("about:blank")
        page.goto(wp.origin + "/reader/#/settings")
        accessible(page)
        try:
            page.get_by_role("button", name=re.compile("^Notifications( Inbox)?$")).first.click()
            phone = page.viewport_size["width"] < 600
            if not phone:
                click(page, "New books Inbox only")
                click(page, "All devices")
            toggle = page.get_by_role("switch", name=re.compile("^Alerts on this")).first
            expect(toggle).to_be_attached()
            assert not calls and not page.evaluate("alertLog.asked")
            (page.get_by_role("switch", name=re.compile("^New books")).first if phone else toggle).click()
            page.wait_for_function("alertLog.asked === 1")
            expect(toggle).not_to_be_checked()
            assert not calls and not page.evaluate("alertLog.subscriptions")
            toggle.click()
            device = "phone" if width < 600 else "(tablet|computer)"
            expect(page.get_by_role("button", name=re.compile(
                f"^Send a test alert Checks that news reaches this {device} while")).first).to_be_attached()
            assert len(calls) == 1 and calls[0][0] == "PUT"
            payload = calls[0][1]
            assert payload["transport"] == "webpush" and payload["endpoint"] == "https://synthetic.invalid/news"
            assert payload["form"] == ("phone" if width < 600 else "computer")
            assert page.evaluate("alertLog.subscriptions") == 1
            page.get_by_role("button", name=re.compile("^Send a test alert")).first.click()
            page.wait_for_timeout(450)
            assert [c[0] for c in calls] == ["PUT", "POST"]
            if page.viewport_size["width"] < 600:
                click(page, WORDS.commonBack)
                click(page, WORDS.commonClose)
            else:
                click(page, WORDS.appTabHome)
            click(page, WORDS.settingsAccount)
            sign_out(page)
            expect(button(page, WORDS.optionsAccountSignIn)).to_be_visible()
            assert [c[0] for c in calls] == ["PUT", "POST", "DELETE"]
            assert page.evaluate("alertLog.removed") == 1
            assert not page.evaluate("localStorage.getItem('wordperch.push.registered')")
            assert not errors, errors
            print(engine.name, "notification route, permission refusal, old device, test, sign-out cleanup passed", flush=True)
        except Exception:
            print(errors, page.locator("body").aria_snapshot()[-1290:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 402, 874)
        verify(pw.webkit, 1194, 834)
