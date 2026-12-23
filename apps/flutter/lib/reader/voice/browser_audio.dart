import 'dart:async';
import 'dart:js_interop';

import 'package:flutter/foundation.dart';

import 'audio.dart';

@JS('wordperchVoice')
external _BrowserDevice _device();

extension type _BrowserDevice(JSObject _) implements JSObject {
  external JSPromise<JSAny> hear(JSFunction receive, JSFunction? lost);
  external int delay();
  external void stopHearing();
  external void play(JSUint8Array bytes, JSFunction drained);
  external void silence();
  external void release();
}

class DeviceAudio implements VoiceAudio {
  final _browser = _device();
  bool _leaving = false;
  @override
  int get delay => _browser.delay();
  @override
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) async {
    final answer = await _browser
        .hear(
          ((JSUint8Array bytes) {
            chunk(bytes.toDart);
          }).toJS,
          lost == null ? null : (() => lost(null)).toJS,
        )
        .toDart;
    return microphoneFrom(answer.dartify());
  }

  @override
  void stopHearing() => _browser.stopHearing();
  @override
  void play(Uint8List pcm, VoidCallback drained) =>
      _browser.play(pcm.toJS, drained.toJS);
  @override
  void silence() => _browser.silence();
  @override
  void chime(Uint8List pcm, {VoidCallback? over}) => play(pcm, over ?? () {});
  @override
  Future<void> release([Uint8List? last]) async {
    if (_leaving) return;
    _leaving = true;
    if (last != null) {
      final said = Completer<void>();
      play(last, () {
        if (!said.isCompleted) said.complete();
      });
      await said.future.timeout(longestGoodbye, onTimeout: () {});
    }
    _browser.release();
  }
}
