"""Exercise one-shot browser speech with synthetic results and no audio."""
import json
from urllib.parse import quote
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, focus_field, open_reader, reading_server


SAID = "Who are the characters so far?"
# Both constructor names are in use by the shipping reader.
RECOGNIZER = """
window.prompts = 0
window.aborted = 0
window.transcript = 'Who are the characters so far?'
window.SpeechRecognition = undefined
window.webkitSpeechRecognition = undefined
window[NAME] = class {
  start() {
    window.prompts++
    window.promptUnderTest = this
    if (this.interimResults !== false || this.maxAlternatives !== 1 || !this.lang) {
      throw Error('unexpected recognition settings')
    }
    if (window.behavior === 'wait') return
    if (window.behavior === 'denied') this.onerror(new Event('error'))
    this.finish()
  }
  finish() {
    const result = {length: 1, item: () => ({transcript: window.transcript})}
    this.onresult({results: {length: 1, item: () => result}})
    this.onend(new Event('end'))
    this.onend(new Event('end'))
  }
  stop() { setTimeout(() => this.finish(), 300) }
  abort() { window.aborted++ }
}
"""

# A phone offers the message box only to a reader with an account to ask.
MODELS = dict(
    accounts=[dict(id="synthetic", label="Synthetic", provider="anthropic", monogram="S", costLine="", privacyLine="",
                   models=[dict(id="model", label="Synthetic model", reasoning=False, tools=True, vision=False)])],
    defaults=dict(ask=dict(account="synthetic", model="model")), favorites=[], recent=[])


def verify(engine, width, height, name):
    phone = width < 600
    errors, questions = [], []
    threads = "/api/v2/me/ai/threads"
    allowed = {("POST", threads)}
    with reading_server() as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors, allowed_ai_writes=allowed,
                           service_workers="block")
        page.add_init_script(RECOGNIZER.replace("NAME", repr(name)))
        page.route("**/api/v2/me/ai/models", lambda route: route.fulfill(json=MODELS))

        def start(route):
            """The server keeps the chat. It doesn't know the synthetic account, so the chat starts without one."""
            if route.request.method != "POST":
                return route.fallback()
            body = {key: value for key, value in route.request.post_data_json.items() if key != "choice"}
            reply = route.fetch(post_data=json.dumps(body))
            allowed.add(("POST", threads + "/" + reply.json()["id"] + "/messages"))
            route.fulfill(response=reply)

        def ask(route):
            questions.append(route.request.post_data_json)
            route.fulfill(status=503, json=dict(code="unavailable"))

        page.route("**" + threads, start)
        page.route("**" + threads + "/*/messages", ask)

        def visit(route):
            page.goto("about:blank")
            page.goto(wp.origin + "/reader/#/" + route)
            accessible(page)

        def holds(words):
            """The browser learns what a message box holds only while it has the focus."""
            box = page.locator("flt-semantics-host").get_by_role("textbox").last
            focus_field(page, box)
            expect(box).to_have_value(words)

        def speak(mic, *, done=None):
            """A denial, one result and a late event. Nothing is asked until the reader sends it."""
            asked = len(questions)
            expect(button(page, mic)).to_be_visible()
            assert page.evaluate("prompts") == 0
            page.evaluate("window.behavior = 'denied'")
            click(page, mic)
            assert page.evaluate("prompts") == 1
            expect(button(page, mic)).to_be_visible()
            holds("")
            if done:
                page.evaluate("window.behavior = 'wait'")
                click(page, mic)
                expect(button(page, done)).to_be_visible()
                click(page, "Cancel")
                expect(button(page, mic)).to_be_visible()
                page.evaluate("window.promptUnderTest.finish()")
                holds("")
                aborted = page.evaluate("aborted")
                click(page, mic)
                click(page, done)
                holds(SAID)
                assert page.evaluate("aborted") == aborted, "Done keeps what was said"
            else:
                page.evaluate("window.behavior = 'result'")
                click(page, mic)
                holds(SAID)
            page.evaluate("window.promptUnderTest.onend(new Event('end'))")
            holds(SAID)
            assert len(questions) == asked, "what was heard waits for the reader"

        def send():
            asked = len(questions)
            click(page, "Send")
            page.wait_for_timeout(500)
            assert len(questions) == asked + 1 and questions[-1]["text"] == SAID, questions

        def leave(mic, away):
            page.evaluate("window.behavior = 'wait'")
            asked, aborted = len(questions), page.evaluate("aborted")
            click(page, mic)
            click(page, away)
            page.wait_for_function("before => window.aborted > before", arg=aborted)
            page.evaluate("window.promptUnderTest.finish()")
            page.wait_for_timeout(300)
            assert len(questions) == asked

        try:
            click(page, "Close book")
            if phone:
                for route in ("ask", "ask/" + quote(book, safe="")):
                    visit(route)
                    speak("Dictate", done="Done")
                    send()
                visit("ask")
                expect(button(page, "Dictate")).to_be_visible()
                leave("Dictate", "All chats")
                visit("")
                click(page, "The Lantern")
                click(page, "Start")
                click(page, "Reading mode")
                click(page, "Ask")
                holds(SAID)
                click(page, "New chat")
                speak("Dictate", done="Done")
                page.keyboard.press("Control+a")
                page.keyboard.press("Backspace")
                leave("Dictate", "Back")
            else:
                visit("ask/" + quote(book, safe=""))
                speak("Speak a question")
                send()
                visit("ask/" + quote(book, safe=""))
                expect(button(page, "Speak a question")).to_be_visible()
                leave("Speak a question", "Back")
            assert not errors, errors
            print(engine.name, "explicit dictation, denial, one result, cancellation passed", flush=True)
        except Exception:
            print(len(questions), page.locator("body").aria_snapshot()[-1160:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834, "SpeechRecognition")
        verify(pw.webkit, 402, 874, "webkitSpeechRecognition")
