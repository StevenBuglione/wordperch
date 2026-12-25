import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

class Voice {
  Voice(this.tester) {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
      call,
    ) async {
      if (call.method != 'speak') return null;
      final asked = call.arguments as Map;
      said.add(asked['text'] as String);
      _turn = asked['turn'] as int;
      if (!works) await done(ok: false);
      return null;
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
  bool works = true;
  int _turn = 0;

  Future<void> done({bool ok = true}) =>
      tester.binding.defaultBinaryMessenger.handlePlatformMessage(
        channel.name,
        channel.codec.encodeMethodCall(
          MethodCall('done', {'turn': _turn, 'ok': ok}),
        ),
        (_) {},
      );
}
