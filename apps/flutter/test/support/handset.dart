import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

class Handset {
  Handset(this.tester) {
    _messages.setMockMethodCallHandler(_bridge, _asked);
    addTearDown(() => _messages.setMockMethodCallHandler(_bridge, null));
  }
  static const _bridge = MethodChannel('wordperch/voice');
  final WidgetTester tester;
  final asked = <String>[];
  final sounds = <Uint8List>[];
  final _speaking = <Timer>[];
  int? microphone;
  int? _output;
  int overlaps = 0;
  Object? answer = true;

  TestDefaultBinaryMessenger get _messages =>
      tester.binding.defaultBinaryMessenger;
  bool get speaking => _speaking.any((timer) => timer.isActive);

  Future<Object?> _asked(MethodCall call) async {
    asked.add(call.method);
    final args = call.arguments;
    switch (call.method) {
      case 'hear':
        microphone = (args as Map)['id'] as int;
        return answer;
      case 'stopHearing':
        microphone = null;
      case 'play' || 'chime':
        final (id, pcm) = ((args as Map)['id'] as int, args['pcm']);
        if (speaking && _output != id) overlaps++;
        _output = id;
        sounds.add(pcm as Uint8List);
        _speaking.add(
          Timer(Duration(milliseconds: pcm.length ~/ 48), () {
            if (_output == id) unawaited(_tell('drained', {'id': id}));
          }),
        );
        return 0;
      case 'silence':
        _quiet();
      case 'release':
        microphone = null;
        _quiet();
    }
    return null;
  }

  void _quiet() {
    _output = null;
    for (final timer in _speaking) {
      timer.cancel();
    }
    _speaking.clear();
  }

  Future<void> _tell(String method, Map<String, Object?> about) =>
      _messages.handlePlatformMessage(
        _bridge.name,
        _bridge.codec.encodeMethodCall(MethodCall(method, about)),
        (_) {},
      );

  Future<bool> say(Uint8List words) async {
    final id = microphone;
    if (id == null) return false;
    await _tell('chunk', {'id': id, 'pcm': words});
    return true;
  }
}
