"""The reader keeps its UI language without touching books or user content."""
import re
from playwright.sync_api import expect, sync_playwright
from flutter_reader import accessible, button, click, open_reader, reading_server, settings


def verify(engine, width, height):
    errors = []
    with reading_server() as (wp, _), engine.launch() as browser:
        page = open_reader(browser, wp.origin, width, height, errors)

        def choose(label):
            name = re.compile(label)
            page.get_by_role("button", name=name).or_(page.get_by_role("checkbox", name=name)).first.click()

        def select(language, tag):
            with page.expect_response(lambda r: r.url.endswith("/me/preferences") and
                                      r.request.method == "PUT") as reply:
                choose("^" + language)
            assert reply.value.ok
            assert reply.value.request.post_data_json == {"values": {"ui.language": tag}}

        try:
            for label in ("Close book", "Back"):
                click(page, label)
            settings(page)
            choose("^Theme & text" if width < 600 else "^Personalize")
            choose("^Language")
            select("Español", "es")
            expect(page.get_by_role("heading", name="Tema y texto" if width < 600 else "Personalizar")).to_be_visible()
            assert page.evaluate("localStorage.getItem('wordperch.ui.language')") == "es"
            if width < 600:
                click(page, "Atrás")
                click(page, "Cerrar")
            click(page, "Inicio")
            expect(button(page, "Inicio")).to_be_visible()
            expect(button(page, "Cuaderno")).to_be_visible()
            click(page, "Biblioteca")
            expect(button(page, "The Lantern")).to_be_visible()
            page.evaluate("localStorage.removeItem('wordperch.ui.language')")
            page.reload()
            accessible(page)
            expect(button(page, "Biblioteca")).to_be_visible()
            expect(button(page, "The Lantern")).to_be_visible()
            assert page.url.endswith("#/library")
            if width < 600:
                click(page, "Inicio")
            click(page, "Cuenta")
            if width >= 600:
                click(page, "Ajustes")
            choose("^Tema y texto" if width < 600 else "^Personalizar")
            choose("^Idioma")
            select("Idioma del dispositivo", "device")
            expect(page.get_by_role("heading", name="Theme & text" if width < 600 else "Personalize")).to_be_visible()
            assert page.evaluate("localStorage.getItem('wordperch.ui.language')") is None
            assert not errors, errors
            print(engine.name, "Spanish, unchanged title, server preference, device default passed", flush=True)
        except Exception:
            print(page.locator("body").aria_snapshot()[-1450:], flush=True)
            raise


if __name__ == "__main__":
    with sync_playwright() as pw:
        verify(pw.chromium, 1440, 900)
        verify(pw.webkit, 402, 874)
