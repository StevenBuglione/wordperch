import 'dart:convert';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/personal.dart';
import 'package:wordperch_playground/native/account_preview.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  final server = Uri.parse('https://reader.example/household');
  const channel = MethodChannel('wordperch/account-preview');
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  tearDown(() {
    debugDefaultTargetPlatformOverride = null;
    messenger.setMockMethodCallHandler(channel, null);
  });

  test('opt-in on iOS, always hidden on TV, enabled on Android debug', () {
    for (final platform in TargetPlatform.values) {
      debugDefaultTargetPlatformOverride = platform;
      if (platform == TargetPlatform.iOS &&
          const bool.fromEnvironment('WORDPERCH_ACCOUNT_PREVIEW')) {
        expect(accountPreview(server, tv: false)!.supported, {
          PersonalProvider.chatgpt,
        });
      }
      expect(accountPreview(server, tv: true), isNull);
      expect(
        accountPreview(server, tv: false) != null,
        platform == TargetPlatform.android ||
            platform == TargetPlatform.iOS &&
                const bool.fromEnvironment('WORDPERCH_ACCOUNT_PREVIEW'),
      );
    }
  });

  test(
    'native preview scopes account and cancellation to the active reader and slot',
    () async {
      debugDefaultTargetPlatformOverride = TargetPlatform.android;
      final target = accountPreview(server, tv: false)!;
      final sent = <MethodCall>[];
      messenger.setMockMethodCallHandler(channel, (call) async {
        sent.add(call);
        return '{"state":"SIGNED_OUT","notice":"CANCELLED"}';
      });
      expect(target.passages, isFalse);
      expect(target.supported, PersonalProvider.values.toSet());
      await target.command(
        'reader',
        PersonalProvider.openrouter,
        PersonalAction.cancel,
        slot: 1,
      );
      expect(sent, isEmpty);
      final result = await target.command(
        'reader',
        PersonalProvider.chatgpt,
        PersonalAction.cancel,
        slot: 2,
      );
      expect(result.notice, 'CANCELLED');
      expect(sent.single.method, 'account');
      expect(sent.single.arguments, {
        'server': server.toString(),
        'command': jsonEncode({
          'reader': 'reader',
          'provider': 'CHATGPT',
          'action': 'CANCEL',
          'slot': 2,
        }),
      });
    },
  );
}
