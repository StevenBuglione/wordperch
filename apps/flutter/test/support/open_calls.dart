import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

class OpenCalls {
  OpenCalls(this._tester) {
    _messenger.allMessagesHandler = _send;
  }

  static const patience = 200;

  final WidgetTester _tester;
  int _open = 0;

  TestDefaultBinaryMessenger get _messenger =>
      _tester.binding.defaultBinaryMessenger;

  Future<ByteData?>? _send(
    String channel,
    MessageHandler? handler,
    ByteData? message,
  ) {
    if (handler != null) return handler(message);
    final answer = _messenger.delegate.send(channel, message);
    if (answer == null) return null;
    _open++;
    return answer.whenComplete(() => _open--);
  }

  Future<void> answered() async {
    for (var i = 0; i < patience && _open > 0; i++) {
      await _tester.runAsync(() => Future<void>.delayed(Duration.zero));
      await _tester.pump();
    }
    _messenger.allMessagesHandler = null;
  }
}
