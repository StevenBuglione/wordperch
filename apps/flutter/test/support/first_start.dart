import 'dart:async';
import 'dart:convert';
import 'dart:io' show HandshakeException;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/native/code_scanner.dart';
import 'package:wordperch_playground/native/installation.dart';
import 'package:wordperch_playground/native_main.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/perch/art.dart';
import 'package:wordperch_playground/reader/perch/director.dart';
import 'package:wordperch_playground/studio/library.dart';

class SampleVault implements CookieVault {
  final values = <String, String>{};
  bool locked = false, silent = false;
  @override
  Future<String?> read(String origin) async {
    if (silent) await Completer<void>().future;
    return locked ? throw StateError('locked') : values[origin];
  }

  @override
  Future<void> write(String origin, String? value) async {
    if (silent) await Completer<void>().future;
    if (locked) throw StateError('locked');
    if (value == null) {
      values.remove(origin);
    } else {
      values[origin] = value;
    }
  }
}

class SampleScanner implements CodeScanner {
  bool present = true;
  CameraAccess access = CameraAccess.ready;
  ValueChanged<SeenCode>? _seen;
  int started = 0, stopped = 0, settings = 0;
  bool get running => _seen != null;

  @override
  Future<bool> available() async => present;
  @override
  Future<CameraAccess> start(ValueChanged<SeenCode> seen) async {
    started++;
    if (access == CameraAccess.ready) _seen = seen;
    return access;
  }

  @override
  Future<void> stop() async {
    stopped++;
    _seen = null;
  }

  @override
  Future<void> openSettings() async => settings++;
  @override
  Widget picture() => const ColoredBox(color: Color(0xff4a3a2c));

  void show(String text) =>
      _seen!(SeenCode(text, const Rect.fromLTWH(.25, .35, .5, .23)));
}

typedef SampleReply = Object Function(http.Request request);

class FirstStart {
  FirstStart._(this.tester, this.vault, this.storage, this.scanner);
  final WidgetTester tester;
  final SampleVault vault;
  final DeviceStorage storage;
  final SampleScanner scanner;
  final asked = <Uri>[];
  final library = StudioLibrary('owner', signedOut: true);
  Map<String, Object> replies = {
    'setup/status': {'state': 'owner_exists'},
    'showcase': {'covers': <Object>[], 'name': 'Rosewood Library'},
  };
  Map<String, int> refuse = {};
  Duration wait = Duration.zero;

  static Future<void> run(
    WidgetTester tester,
    Future<void> Function(FirstStart start) body, {
    Map<String, String> settings = const {},
    Uri? remembered,
    bool still = false,
    bool locked = false,
    bool silent = false,
    SampleScanner? scanner,
    Size screen = const Size(393, 852),
  }) async {
    const insets = FakeViewPadding(top: 59, bottom: 34);
    tester.view
      ..physicalSize = screen
      ..devicePixelRatio = 1
      ..padding = insets
      ..viewPadding = insets;
    addTearDown(tester.view.reset);
    if (still) {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(
        tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
      );
    }
    const channel = MethodChannel('wordperch/first-start');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      channel,
      (call) async => call.method == 'finishImport' ? true : {'tv': false},
    );
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        channel,
        null,
      ),
    );
    final vault = SampleVault()
      ..locked = locked
      ..silent = silent;
    if (remembered != null) vault.values['last-server'] = '$remembered';
    final storage = DeviceStorage({
      'ui.language': 'en',
      'welcomed': '1',
      'mode': 'DARK',
      ...settings,
    });
    await storage.isolate(() async {
      final start = FirstStart._(
        tester,
        vault,
        storage,
        scanner ?? SampleScanner(),
      );
      await tester.pumpWidget(
        NativeReader(
          style: DeviceStyle(await ReadingSettings.open(null)),
          installations: Installations(vault, channel: channel),
          transport: () => MockClient(start._answer),
          scanner: start.scanner,
        ),
      );
      await start.frames(3);
      try {
        await body(start);
      } finally {
        await tester.pumpWidget(const SizedBox());
        await tester.pump(const Duration(seconds: 31));
      }
    });
  }

  Future<http.Response> _answer(http.Request request) async {
    asked.add(request.url);
    if (wait > Duration.zero) await Future<void>.delayed(wait);
    if (request.url.host == 'nobody.example.com') {
      throw http.ClientException('No route to host');
    }
    if (request.url.host == 'stranger.example.com') {
      throw const HandshakeException('CERTIFICATE_VERIFY_FAILED');
    }
    if (request.url.host == 'other.example.com') {
      return http.Response('<html>Welcome</html>', 200);
    }
    final path = request.url.path.split('/api/v2/').last;
    if (refuse[path] case final status?) return http.Response('{}', status);
    if (replies[path] case final reply?) {
      return http.Response(
        jsonEncode(reply is SampleReply ? reply(request) : reply),
        200,
        headers: {'content-type': 'application/json'},
      );
    }
    return (await library.handle(
          http.Request(
            request.method,
            request.url.replace(path: '/api/v2/$path'),
          )..bodyBytes = request.bodyBytes,
        )) ??
        http.Response('{}', 404);
  }

  PerchDirector get director =>
      tester.widget<PerchArt>(find.byType(PerchArt)).director;

  Future<void> frames([int count = 1, int each = 40]) async {
    for (var i = 0; i < count; i++) {
      await tester.pump(Duration(milliseconds: each));
    }
  }

  Future<void> connect(String address) async {
    await tester.enterText(find.byType(TextField), address);
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await frames(30);
  }

  bool get onServerStep => find.text('Connect').evaluate().isNotEmpty;
  bool get onAccountStep => find.text('Sign in').evaluate().isNotEmpty;
  String? get remembered => vault.values['last-server'];
}
