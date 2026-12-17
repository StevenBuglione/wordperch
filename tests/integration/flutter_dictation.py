"""Exercise one-shot browser speech with synthetic results and no audio."""
from urllib.parse import quote, urlsplit
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server


# Both constructor names are in use by the shipping reader.
RECOGNIZER = """
window.prompts = 0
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
    const result = {length: 1, item: () => ({transcript: window.transcript})}
    this.onresult({results: {length: 1, item: () => result}})
    this.onend(new Event('end'))
    this.onend(new Event('end'))
  }
  abort() { window.aborted = true }
}
"""


def verify(engine, width, height, name):
    errors, questions = [], []
    with reading_server(flutter=True) as (wp, book), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)
        reader = wp.origin + "/reader/#/ask/" + quote(book, safe="")
        page.add_init_script(RECOGNIZER.replace("NAME", repr(name)))

        def record(request):
            if request.method == "POST" and urlsplit(request.url).path.endswith("/ask"):
                questions.append(request.post_data_json)

        page.on("request", record)
        try:
            click(page, "Close book")
            page.goto("about:blank")
            page.goto(reader)
            accessible(page)
            mic = "Ask by voice"
            expect(button(page, mic)).to_be_visible()
            assert page.evaluate("prompts") == 0
            page.evaluate("window.behavior = 'denied'")
            click(page, mic)
            assert not questions and page.evaluate("prompts") == 1
            page.evaluate("window.behavior = 'result'")
            click(page, mic)
            expect(button(page, "Refine")).to_be_visible()
            assert len(questions) == 1 and questions[0]["question"] == "Who are the characters so far?"
            page.evaluate("window.behavior = 'wait'")
            click(page, mic)
            click(page, "Back")
            page.wait_for_function("window.aborted === true")
            page.evaluate("window.promptUnderTest.onend(new Event('end'))")
            assert len(questions) == 1 and not errors, errors
            print(engine.name, "explicit dictation, denial, one result, cancellation passed", flush=True)
        except Exception:
            print(len(questions), page.locator("body").aria_snapshot()[-1160:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1194, 834, "SpeechRecognition")
        verify(pw.webkit, 402, 874, "webkitSpeechRecognition")
