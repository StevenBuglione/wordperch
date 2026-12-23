import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/system_shelf.dart';

void main() {
  final messenger =
      TestWidgetsFlutterBinding.ensureInitialized().defaultBinaryMessenger;
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    messenger.setMockMethodCallHandler(SystemShelf.channel, null);
  });

  test('A book chosen outside the app opens once', () async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    final sent = <MethodCall>[];
    String? waiting = 'first';
    messenger.setMockMethodCallHandler(SystemShelf.channel, (call) async {
      sent.add(call);
      if (call.method != 'take') return null;
      final book = waiting;
      waiting = null;
      return book;
    });
    final opened = <String>[];
    await const SystemShelf().listen(opened.add);
    expect(opened, ['first']);

    Future<void> tap() => messenger.handlePlatformMessage(
      SystemShelf.channel.name,
      SystemShelf.channel.codec.encodeMethodCall(const MethodCall('open')),
      (_) {},
    );
    await tap();
    expect(opened, ['first']);
    waiting = '';
    await tap();
    expect(opened, ['first', '']);

    await const SystemShelf().show([
      (id: 'a', title: 'The River Gate', author: null, cover: null),
    ]);
    expect(sent.last.arguments, [
      {'id': 'a', 'title': 'The River Gate'},
    ]);
    const SystemShelf().stop();
  });

  test('A book chosen while the app is locked waits', () async {
    debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
    messenger.setMockMethodCallHandler(
      SystemShelf.channel,
      (call) async => call.method == 'take' ? 'first' : null,
    );
    final unlocked = Completer<void>();
    final opened = <String>[];
    final listening = const SystemShelf().listen(
      opened.add,
      ready: () => unlocked.future,
    );
    await Future<void>.delayed(Duration.zero);
    expect(opened, isEmpty);
    unlocked.complete();
    await listening;
    expect(opened, ['first']);
    const SystemShelf().stop();
  });

  test('Other devices never share the shelf', () async {
    debugDefaultTargetPlatformOverride = TargetPlatform.android;
    messenger.setMockMethodCallHandler(
      SystemShelf.channel,
      (_) => throw StateError('unexpected'),
    );
    await const SystemShelf().show(const []);
    await const SystemShelf().clear();
  });
}
