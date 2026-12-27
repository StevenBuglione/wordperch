"""Settings on wide screens in a browser: every row, going back, search, sheets, reloads and the server's pages.

The server is disposable. Its reader also holds the admin's session, except where the check says otherwise.
"""
import re

from browser import expect, sync_playwright

from flutter_reader import accessible, button, click, note_errors, reading_server, sign_in
from kavita_contract import PASSPHRASE
from wording import WORDS

WINDOWS = ((1440, 900), (1194, 834), (834, 1194))
ROWS = {
    WORDS.appTabInbox: "inbox",
    WORDS.clientReadingActivity: "settings/activity",
    WORDS.phoneAiActivity: "settings/aiActivity",
    WORDS.helpersTitle: "settings/helpers",
    WORDS.phoneThemeText: "settings/theme",
    WORDS.phoneAiVoice: "settings/intelligence",
    WORDS.settingsSectionDevices: "settings/devices",
    WORDS.settingsSectionNotifications: "settings/notifications",
    WORDS.phoneLibraryDownloads: "settings/library",
    WORDS.settingsHelp: "settings/help",
    WORDS.phoneYourServer: "admin",
}
SERVER = {
    WORDS.serverPeople: "admin/readers",
    WORDS.adminPlaceLibraries: "admin/libraries",
    WORDS.musicTitle: "admin/music",
    WORDS.adminPlacePlugins: "admin/plugins",
    WORDS.specialDays: "admin/special-days",
    WORDS.backupsTitle: "admin/backups",
    WORDS.adminUpdates: "admin/updates",
    WORDS.diagnosticsProblems: "admin/problems",
    WORDS.phoneAdvanced: "admin/advanced",
}


class Settings:
    def __init__(self, page):
        self.page = page

    def row(self, name):
        """A row of the list or of the page, whatever it says after its name."""
        return self.page.get_by_role("button", name=re.compile(f"^{re.escape(name)}(\\W|$)"))

    def heading(self, name):
        return self.page.get_by_role("heading", name=name, exact=True).first

    def at(self, path, title):
        expect(self.heading(title)).to_be_visible()
        expect(self.page).to_have_url(re.compile(f"#/{re.escape(path)}$"))

    def escape(self):
        self.page.keyboard.press("Escape")
        self.page.wait_for_timeout(700)

    def reload(self):
        self.page.reload()
        accessible(self.page)

    def beside(self):
        """The list is still there."""
        expect(button(self.page, WORDS.wideSettingsLeave)).to_be_visible()


def enter(browser, wp, size, errors, owner=None):
    context = browser.new_context(viewport=dict(zip(("width", "height"), size)))
    context.set_default_timeout(30000)
    note_errors(context, wp.origin, errors)
    if owner:
        name, value = owner.split("=", 1)
        context.add_cookies([dict(url=wp.origin, name=name, value=value, httpOnly=True)])
    page = context.new_page()
    page.goto(wp.origin + "/reader/")
    accessible(page)
    sign_in(page)
    account = button(page, WORDS.settingsAccount)
    welcome = button(page, WORDS.libraryStartReading)
    expect(account.or_(welcome).first).to_be_visible()
    if welcome.count():
        click(page, WORDS.libraryStartReading)
    account.click()
    settings = Settings(page)
    settings.at("settings", WORDS.settingsAccount)
    return settings


def rows(settings):
    for name, path in ROWS.items():
        settings.row(name).first.click()
        settings.at(path, name)
        settings.beside()


def server(settings):
    """Starts and ends on Your server."""
    page = settings.page
    for name, path in SERVER.items():
        settings.row(name).last.click()
        settings.at(path, name)
        settings.beside()
        settings.escape()
        settings.at("admin", WORDS.phoneYourServer)
    settings.row(WORDS.serverPeople).last.click()
    settings.at("admin/readers", WORDS.serverPeople)
    page.go_back()
    settings.at("admin", WORDS.phoneYourServer)


def special_days(settings, wp, owner):
    """A day added with only the keyboard leads Home. Escape and Back wait while a slow server removes it."""
    page = settings.page
    settings.row(WORDS.specialDays).last.click()
    settings.row(WORDS.specialDaysAdd).last.click()
    page.wait_for_timeout(700)
    page.keyboard.type("Lantern night")
    page.get_by_role("switch", name=WORDS.specialDaysYearly).click()
    button(page, WORDS.specialDaysAddShort).click()
    day = settings.row("Lantern night").last
    expect(day).to_be_visible()
    holidays = page.get_by_role("switch", name=WORDS.specialDaysHolidays)
    holidays.click()
    expect(holidays).not_to_be_checked()
    home, _ = wp.request("admin/home", session=owner)
    assert home["holidays"] is False and [(d["title"], d["yearly"]) for d in home["dates"]] == [("Lantern night", True)]
    holidays.click()
    expect(holidays).to_be_checked()
    day.click()
    button(page, WORDS.commonRemove).last.click()
    page.wait_for_timeout(700)
    held = []
    slow = re.compile("admin/home/dates/")
    page.route(slow, lambda route: held.append(route))
    button(page, WORDS.commonRemove).last.click()
    page.wait_for_timeout(700)
    page.keyboard.press("Escape")
    page.go_back()
    page.wait_for_timeout(700)
    assert len(held) == 1
    with page.expect_response(lambda reply: reply.request.method == "DELETE" and "admin/home" in reply.url):
        held[0].continue_()
    page.unroute(slow)
    settings.at("admin/special-days", WORDS.specialDays)
    expect(settings.row(WORDS.specialDaysAdd).last).to_be_visible()
    expect(settings.row("Lantern night")).to_have_count(0)
    settings.escape()
    settings.at("admin", WORDS.phoneYourServer)


def reloads(settings):
    """A page opened again by its address is the same page, and going back from it works."""
    page = settings.page
    for name, path in ((WORDS.serverPeople, "admin/readers"), (WORDS.backupsTitle, "admin/backups")):
        settings.row(name).last.click()
        settings.at(path, name)
        settings.reload()
        settings.at(path, name)
        settings.beside()
        click(page, WORDS.commonBack)
        settings.at("admin", WORDS.phoneYourServer)
    settings.row(WORDS.phoneThemeText).first.click()
    settings.reload()
    settings.at("settings/theme", WORDS.phoneThemeText)
    settings.beside()


def search(settings):
    """The keyboard finds a setting, opens it and leaves without a pointer."""
    page = settings.page
    page.keyboard.press("Control+f")
    page.wait_for_timeout(500)
    page.keyboard.type("quiet")
    page.wait_for_timeout(500)
    page.keyboard.press("Enter")
    settings.at("settings/notifications", WORDS.settingsSectionNotifications)
    settings.escape()
    settings.beside()
    expect(settings.row(WORDS.settingsHelp).first).to_be_visible()


def sheets(settings):
    page = settings.page
    settings.row(WORDS.settingsSectionDevices).first.click()
    for name in (WORDS.devicesConnectPhone, WORDS.clientConnectTV):
        settings.row(name).last.click()
        expect(button(page, WORDS.commonClose).or_(button(page, WORDS.commonBack)).first).to_be_visible()
        settings.escape()
        settings.at("settings/devices", WORDS.settingsSectionDevices)
        expect(settings.row(name).last).to_be_visible()


def television(settings, wp):
    """Both switches show when a TV connects, and the TV's page has them later."""
    page = settings.page
    offer, _ = wp.request("pairings", body={"name": "Sample TV", "apiMajor": 2}, status=201)
    settings.row(WORDS.clientConnectTV).last.click()
    page.wait_for_timeout(700)
    page.keyboard.type(offer["code"])
    page.keyboard.press("Enter")
    lends = page.get_by_role("switch", name=WORDS.tvUseAi)
    asks = page.get_by_role("switch", name=WORDS.wideTvAskFirst)
    expect(lends).not_to_be_checked()
    expect(asks).not_to_be_checked()
    lends.click()
    expect(lends).to_be_checked()
    click(page, WORDS.devicesConnect)
    settings.at("settings/devices", WORDS.settingsSectionDevices)
    _, display = wp.request(f'pairings/{offer["id"]}/exchange', body={"proof": offer["proof"]})
    settings.row("Sample TV").last.click()
    expect(lends).to_be_checked()
    expect(asks).not_to_be_checked()
    wp.request("display/session", method="DELETE", session=display, status=(200, 204, 404, 405))
    settings.escape()


def verify(browser):
    errors = []
    with reading_server(owner=True) as (wp, _, owner):
        plain = enter(browser, wp, WINDOWS[0], errors)
        expect(plain.row(WORDS.phoneYourServer)).to_have_count(0)
        expect(button(plain.page, WORDS.wideAdminOffer)).to_have_count(0)
        plain.page.context.close()
        for size in WINDOWS:
            settings = enter(browser, wp, size, errors, owner)
            rows(settings)
            expect(button(settings.page, WORDS.wideAdminOffer)).to_be_visible()
            server(settings)
            special_days(settings, wp, owner)
            reloads(settings)
            search(settings)
            sheets(settings)
            television(settings, wp)
            print(browser.browser_type.name, "wide Settings passed at", *size, flush=True)
            if size != WINDOWS[-1]:
                settings.page.context.close()
        settings.row(WORDS.phoneYourServer).first.click()
        button(settings.page, WORDS.wideAdminOffer).click()
        settings.page.wait_for_timeout(700)
        settings.page.keyboard.type(PASSPHRASE)
        settings.page.keyboard.press("Enter")
        expect(button(settings.page, WORDS.wideAdminOffer)).to_have_count(0)
        settings.at("admin", WORDS.phoneYourServer)
        settings.page.context.close()
        again = enter(browser, wp, WINDOWS[0], errors)
        again.row(WORDS.phoneYourServer).first.click()
        expect(again.heading(WORDS.phoneYourServer)).to_be_visible()
        again.page.context.close()
        assert not errors, errors
        print(browser.browser_type.name, "the code offer comes and goes as it should", flush=True)


if __name__ == "__main__":
    expect.set_options(timeout=20000)
    with sync_playwright() as pw, pw.chromium.launch() as chrome:
        print(chrome.browser_type.name, chrome.version, flush=True)
        verify(chrome)
