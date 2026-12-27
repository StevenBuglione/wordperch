"""Keeps every browser, emulator and player a test starts away from this computer's speakers.

On import it gives this process, and so every program it starts, sound addresses that lead nowhere: PulseAudio, PipeWire,
ALSA, SDL and GStreamer's sinks. A film still plays and its clock still runs, because GStreamer and the browsers count the
time themselves when there is no sound device. Chromium's --mute-audio is not enough: WebKit and Firefox have no such switch.

tests/integration/browser.py, tests/integration/reader_javascript.py, tests/integration/android_emulator.py, tools/dev/look
and tools/dev/sealed_tests.py import it. tools/dev/test_silent.py fails when something starts a browser or an emulator
without it, and tests/integration/browser_silence.py plays a clip in real browsers and fails when one asks for a speaker.
There is deliberately no switch to turn it off.
"""
import os

NOWHERE = "/nonexistent/wordperch-tests-make-no-sound"
SINKS = ("pulsesink", "pipewiresink", "alsasink", "jackaudiosink", "osssink", "oss4sink", "openalsink", "sndiosink")
SILENT = {
    "PULSE_SERVER": f"unix:{NOWHERE}",
    "PIPEWIRE_REMOTE": NOWHERE,
    "PIPEWIRE_RUNTIME_DIR": NOWHERE,
    "ALSA_CONFIG_PATH": "/dev/null",
    "SDL_AUDIODRIVER": "dummy",
    "GST_PLUGIN_FEATURE_RANK": ",".join(f"{sink}:NONE" for sink in SINKS),
}


def silenced(environment=None):
    """A copy of environment, or of this process's own, in which nothing can reach a speaker."""
    return {**(os.environ if environment is None else environment), **SILENT}


os.environ.update(SILENT)
