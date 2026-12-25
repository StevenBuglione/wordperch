import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'audio.dart';

AudioOutput makeAudioOutput() =>
    (Zone.current[AudioOutput] as AudioOutput Function()?)?.call() ??
    WebAudio();

const _silence =
    'data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEAQB8AAEAfAAABAAgAZGF0YQAAAAA=';

class WebAudio implements AudioOutput {
  final _element = web.HTMLAudioElement();
  Completer<bool>? _active;
  String? _source;
  bool _ready = false;

  @override
  void prepare() {
    if (_ready) return;
    _ready = true;
    _element.src = _silence;
    unawaited(_element.play().toDart.then((_) {}, onError: (Object _) {}));
  }

  @override
  Future<bool> play(
    Uint8List audio,
    String type,
    AudioProgress onProgress,
  ) async {
    stop();
    final current = Completer<bool>();
    _active = current;
    final source = web.URL.createObjectURL(
      web.Blob([audio.toJS].toJS, web.BlobPropertyBag(type: type)),
    );
    _source = source;
    _element
      ..ontimeupdate = ((web.Event _) {
        final length = _element.duration;
        if (current == _active && length.isFinite && length > 0) {
          onProgress(
            (_element.currentTime / length).clamp(0, 1),
            (_element.currentTime * 1000).round(),
          );
        }
      }).toJS
      ..onended = ((web.Event _) {
        if (current == _active) _finish(true);
      }).toJS
      ..onerror = ((JSAny? _) {
        if (current == _active) _finish(false);
      }).toJS
      ..src = source;
    try {
      await _element.play().toDart;
    } on Object catch (_) {
      if (current == _active) _finish(false);
    }
    return current.future;
  }

  void _finish(bool ok) {
    _element
      ..ontimeupdate = null
      ..onended = null
      ..onerror = null;
    if (_source case final source?) web.URL.revokeObjectURL(source);
    _source = null;
    final active = _active;
    _active = null;
    active?.complete(ok);
  }

  @override
  void stop() {
    if (_active == null) return;
    _element.pause();
    _finish(false);
  }

  @override
  void dispose() => stop();
}
