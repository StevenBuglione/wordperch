import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

class Voice {
  Voice(this.tester) {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      calls.add(call.method);
      if (call.method == 'ready') prepared.add((call.arguments as Map)['text']);
      if (call.method != 'speak' && call.method != 'follow') return null;
      final asked = call.arguments as Map;
      said.add(asked['text'] as String);
      _turn = asked['turn'] as int;
      next = asked['next'] as Map?;
      if (!works) await done(ok: false);
      return queues ? true : null;
    });
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      ),
    );
  }
  static const channel = MethodChannel('wordperch/speech');
  final WidgetTester tester;
  final said = <String>[];
  final calls = <String>[];
  final prepared = <Object?>[];
  bool works = true, queues = false;
  Map<Object?, Object?>? next;
  int _turn = 0;

  Future<void> word(int start, int end, {int? turn}) =>
      _tell('word', {'turn': turn ?? _turn, 'start': start, 'end': end});

  Future<void> begin() => _tell('begin', {'turn': _turn});

  Future<void> done({bool ok = true}) =>
      _tell('done', {'turn': _turn, 'ok': ok});

  Future<void> _tell(String event, Map<String, Object> about) =>
      tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(MethodCall(event, about)),
        (_) {},
      );
}
