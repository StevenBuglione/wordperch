package wordperch.ui.screens

import kotlinx.coroutines.suspendCancellableCoroutine
import wordperch.ui.screens.setup.AdminHooks
import kotlin.coroutines.resume

/** Gives the admin what only a browser has here: a file picker for plugins and the clipboard. */
internal fun installAdminHooks() {
    AdminHooks.pickFile = { accept -> pickFile(accept) }
    AdminHooks.copyText = { text -> copyToClipboard(text) }
}

/** Asks the reader for one file; null when they cancel. */
private suspend fun pickFile(accept: String): ByteArray? = suspendCancellableCoroutine { done ->
    openPicker(accept) { picked ->
        if (done.isActive) done.resume(picked?.let { bytes -> ByteArray(byteLength(bytes)) { byteAt(bytes, it).toByte() } })
    }
}

private fun openPicker(accept: String, done: (JsAny?) -> Unit): Unit = js(
    """{
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = accept;
    let settled = false;
    const finish = (value) => { if (!settled) { settled = true; done(value); } };
    input.addEventListener('change', async () => {
        const file = input.files && input.files[0];
        if (!file) { finish(null); return; }
        try { finish(new Int8Array(await file.arrayBuffer())); } catch (e) { finish(null); }
    });
    input.addEventListener('cancel', () => finish(null));
    input.click();
}""",
)

private fun byteLength(bytes: JsAny): Int = js("bytes.length")
private fun byteAt(bytes: JsAny, index: Int): Int = js("bytes[index]")

private fun copyToClipboard(text: String): Unit = js("{ try { navigator.clipboard.writeText(text); } catch (e) {} }")
