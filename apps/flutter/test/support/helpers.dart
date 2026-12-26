import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

void deviceIn(WidgetTester tester, String? zone) {
  const channel = MethodChannel('wordperch/screen');
  final messenger = tester.binding.defaultBinaryMessenger
    ..setMockMethodCallHandler(
      channel,
      (call) async => call.method == 'zone' ? zone : null,
    );
  addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
}
