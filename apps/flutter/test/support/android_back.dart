import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

class AndroidBack {
  AndroidBack(this.tester);
  final WidgetTester tester;

  Future<Object?> _say(String method, [Object? facts]) async {
    const codec = StandardMethodCodec();
    Object? answer;
    await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
      'flutter/backgesture',
      codec.encodeMethodCall(MethodCall(method, facts)),
      (reply) => answer = reply == null ? null : codec.decodeEnvelope(reply),
    );
    await tester.pump();
    return answer;
  }

  static Map<String, Object?> _finger(double progress, {bool right = false}) =>
      {
        'touchOffset': [right ? 380.0 : 6.0, 400.0],
        'progress': progress,
        'swipeEdge': right ? 1 : 0,
      };

  Future<bool> start({bool right = false}) async =>
      await _say('startBackGesture', _finger(0, right: right)) == true;

  Future<bool> button() async =>
      await _say('startBackGesture', {
        'touchOffset': null,
        'progress': 0.0,
        'swipeEdge': 0,
      }) ==
      true;

  Future<void> pull(double progress) =>
      _say('updateBackGestureProgress', _finger(progress));

  Future<void> commit() => _say('commitBackGesture');
  Future<void> cancel() => _say('cancelBackGesture');
}
