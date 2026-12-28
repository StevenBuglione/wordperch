"""Exercise browser speech callbacks and real checkpoints using synthetic speech."""
from browser import expect, sync_playwright

from flutter_reader import button, click, open_reader, reading_server
from wording import WORDS


def leave(page):
    """Close the player. Minimizing keeps the book in the small player below the page."""
    click(page, WORDS.clientCloseBook)


def back_in(page, width, start=WORDS.libraryStart):
    """Return to the book. On a phone the small player stands for it, and its page shows no second button."""
    if width < 600:
        expect(button(page, start)).to_have_count(0)
        click(page, WORDS.libraryContinueListening)
    else:
        click(page, start)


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
            # Listen is the way back into the book once it was used. Opening and leaving it says nothing.
            click(page, WORDS.clientCloseBook)
            click(page, WORDS.settingsListen)
            expect(button(page, WORDS.readerChromePlay)).to_be_visible()
            assert page.evaluate("events") == []
            leave(page)
            back_in(page, width)
            expect(button(page, WORDS.readerChromePlay)).to_be_visible()
            assert page.evaluate("events") == []
            click(page, WORDS.readerChromePlay)
            # The browser lists no voice of its own, so nothing is said before the one question is answered.
            expect(button(page, WORDS.onlineAgree)).to_be_visible()
            assert page.evaluate("events") == []
            click(page, WORDS.onlineAgree)
            click(page, WORDS.readerPlaybackPause)
            spoken, stopped = page.evaluate("events")
            assert spoken.startswith("The lantern") and stopped == "cancel"
            page.evaluate("late({charIndex: 12, charLength: 2})")
            leave(page)
            # Four characters are read by now, and a book counts as begun from its first words.
            back_in(page, width, WORDS.libraryBookResume)
            expect(button(page, WORDS.readerChromePlay)).to_be_visible()
            assert page.evaluate("events") == [spoken, stopped]
            _, reader = wp.sign_in()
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
