"""Exercise browser speech callbacks and real checkpoints using synthetic speech."""
from playwright.sync_api import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_modes, reading_server


def leave(page):
    """Close the player. Minimizing keeps the book in the small player below the page."""
    click(page, "More")
    click(page, "Close book")


def verify(browser, width, height):
    errors = []
    with reading_server() as (wp, book):
        page = open_reader(browser, wp.origin, width, height, errors)
        try:
            page.evaluate("""() => {
                window.events = []
                // Simulate a speech service even on hosts without installed voices.
                Object.defineProperty(window, 'speechSynthesis', {value: {
                    getVoices() { return [] },
                    speak(v) {
                        events.push(v.text)
                        window.late = v.onboundary
                        v.onstart(new Event('start'))
                        v.onboundary({charIndex: 4, charLength: 7})
                    },
                    cancel() { events.push('cancel') }
                }})
                if (!window.SpeechSynthesisUtterance) {
                    window.SpeechSynthesisUtterance = class {
                        constructor(text) { this.text = text }
                    }
                }
            }""")
            # Listen on Details is temporary. Opening and leaving the paused
            # player must preserve the book's chosen reading mode.
            click(page, "Close book")
            click(page, "Listen")
            expect(button(page, "Play")).to_be_visible()
            assert page.evaluate("events") == []
            leave(page)
            click(page, "Start" if width < 900 else "Start reading")
            expect(button(page, "Reading mode")).to_be_visible()
            reading_modes(page)
            click(page, "Listen")
            expect(button(page, "Play")).to_be_visible()
            assert page.evaluate("events") == []
            click(page, "Play")
            click(page, "Pause")
            spoken, stopped = page.evaluate("events")
            assert spoken.startswith("The lantern") and stopped == "cancel"
            page.evaluate("late({charIndex: 12, charLength: 2})")
            leave(page)
            # Four characters rounds to zero percent. The full label follows
            # the saved mode, the compact version only indicates progress.
            label = "Start" if width < 900 else "Start listening"
            expect(button(page, label)).to_be_visible()
            expect(button(page, "Listen")).to_have_count(0)
            click(page, label)
            expect(button(page, "Play")).to_be_visible()
            assert page.evaluate("events") == [spoken, stopped]
            _, reader = wp.request("auth/kavita", body={"key": "synthetic-reader"})
            copy, _ = wp.request(f"books/{book}/prepare", method="POST", session=reader)
            progress, _ = wp.request(f"editions/{copy['editionId']}/progress", session=reader)
            assert progress["offset"] == 4, progress
            assert not errors, errors
            print(browser.browser_type.name, "simulated speech, pause and checkpoint passed", flush=True)
        finally:
            page.context.close()


if __name__ == "__main__":
    with sync_playwright() as pw, pw.chromium.launch() as chrome, pw.webkit.launch() as webkit:
        verify(chrome, 402, 874)
        verify(webkit, 1194, 834)
