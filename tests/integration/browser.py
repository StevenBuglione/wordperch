"""Playwright for the browser checks. Server checks share their code, and run in the gate, where it isn't installed."""
try:
    from playwright.sync_api import expect, sync_playwright
except ModuleNotFoundError as missing:
    absent = missing

    def sync_playwright():
        raise absent

    expect = None

__all__ = ["expect", "sync_playwright"]
