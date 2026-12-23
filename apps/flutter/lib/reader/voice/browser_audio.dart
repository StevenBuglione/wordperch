import 'dart:js_interop';

import 'package:flutter/foundation.dart';

import 'audio.dart';

@JS('wordperchVoice')
external _BrowserDevice _device();

extension type _BrowserDevice(JSObject _) implements JSObject {
  external JSPromise<JSBoolean> hear(JSFunction receive, JSFunction? lost);
  external int delay();
  external void stopHearing();
  external void play(JSUint8Array bytes, JSFunction drained);
  external void silence();
  external void release();
}

class DeviceAudio implements VoiceAudio {
  final _browser = _device();
  @override
  int get delay => _browser.delay();
  @override
  Future<bool> hear(
    ValueChanged<Uint8List> chunk, {
    VoidCallback? lost,
  }) async =>
      (await _browser
              .hear(
                ((JSUint8Array bytes) {
                  chunk(bytes.toDart);
                }).toJS,
                lost?.toJS,
              )
              .toDart)
          .toDart;
  @override
  void stopHearing() => _browser.stopHearing();
  @override
  void play(Uint8List pcm, VoidCallback drained) =>
      _browser.play(pcm.toJS, drained.toJS);
  @override
  void silence() => _browser.silence();
  @override
  void release() => _browser.release();
}
