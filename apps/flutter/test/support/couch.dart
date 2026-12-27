import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/television.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'phone_tour.dart' show SampleReplies;

typedef Remote = LogicalKeyboardKey;

class Couch {
  Couch(this.tester);
  final WidgetTester tester;
  final keysPressed = <Remote>[];

  static void screen(WidgetTester tester) {
    tester.view
      ..physicalSize = const Size(1920, 1080)
      ..devicePixelRatio = 2;
    addTearDown(tester.view.reset);
  }

  static Future<Couch> page(WidgetTester tester, Widget page) async {
    screen(tester);
    await tester.pumpWidget(
      MaterialApp(
        builder: (_, child) => Television(child: child!),
        home: Material(child: page),
      ),
    );
    final couch = Couch(tester);
    await couch.settle();
    return couch;
  }

  static Future<void> app(
    WidgetTester tester,
    Future<void> Function(Couch couch) body, {
    Map<String, Object> replies = const {},
    Map<String, String> settings = const {},
    double textScale = 1,
    void Function(StudioLibrary library)? before,
    String state = 'standard',
  }) async {
    screen(tester);
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    final storage = DeviceStorage({
      'welcomed': '1',
      'ui.language': 'en',
      ...settings,
    });
    await storage.isolate(() async {
      final library = StudioLibrary(state);
      before?.call(library);
      final Api api = library.open(
        tv: true,
        wrap: (inner) => SampleReplies(inner, {
          for (final MapEntry(:key, :value) in replies.entries) key: value,
        }),
      );
      await tester.pumpWidget(
        ReaderApplication(
          api,
          key: UniqueKey(),
          style: DeviceStyle(await ReadingSettings.open(null)),
        ),
      );
      final couch = Couch(tester);
      await couch.settle();
      try {
        await body(couch);
      } finally {
        await tester.pumpWidget(const SizedBox());
        await tester.pump(const Duration(seconds: 31));
        api.close();
      }
    });
  }

  Future<void> settle([int frames = 14]) async {
    for (var i = 0; i < frames; i++) {
      await tester.pump(const Duration(milliseconds: 120));
    }
  }

  Future<void> walk(
    String task,
    List<Remote> keys, {
    required int most,
    String? to,
    Finder? sees,
  }) async {
    final from = lit.join(' + ');
    final path = <String>[];
    for (final key in keys) {
      key == Remote.goBack ? await back() : await press(key);
      path.add('${key.keyLabel} → ${lit.join(' + ')}');
    }
    await settle();
    final told = '$task, from "$from":\n  ${path.join('\n  ')}';
    if (to != null) expect(lit, [to], reason: told);
    if (sees != null) expect(sees, findsWidgets, reason: told);
    expect(keys.length, lessThanOrEqualTo(most), reason: told);
    debugPrint('KEYS ${keys.length} of $most: $told');
  }

  Future<void> menu(String page) async {
    await back();
    await press(Remote.arrowUp, 9);
    for (var i = 0; i < 9 && !focused.endsWith(page); i++) {
      await press(Remote.arrowDown);
    }
    expect(focused, endsWith(page));
    await press(Remote.select);
    await settle();
  }

  Future<int> along(Remote key, String to, {int most = 60}) async {
    for (var i = 0; i <= most; i++) {
      if (lit.length == 1 && focused == to) return i;
      await press(key);
    }
    fail('"$to" was not reached in $most presses of ${key.keyLabel}');
  }

  Future<void> press(Remote key, [int times = 1]) async {
    for (var i = 0; i < times; i++) {
      keysPressed.add(key);
      await tester.sendKeyEvent(key, platform: 'android');
      await settle(4);
    }
  }

  Future<void> hold(Remote key, int repeats) async {
    await tester.sendKeyDownEvent(key, platform: 'android');
    for (var i = 0; i < repeats; i++) {
      await tester.pump(const Duration(milliseconds: 50));
      await tester.sendKeyRepeatEvent(key, platform: 'android');
    }
    await tester.pump(const Duration(milliseconds: 50));
    await tester.sendKeyUpEvent(key, platform: 'android');
  }

  Future<void> holdOk() async {
    await tester.sendKeyDownEvent(Remote.select, platform: 'android');
    await tester.pump(const Duration(milliseconds: 700));
    await tester.sendKeyUpEvent(Remote.select, platform: 'android');
    await settle();
  }

  Future<void> back() async {
    keysPressed.add(Remote.goBack);
    await tester.binding.handlePopRoute();
    await settle();
  }

  List<String> get lit => [
    for (final element in find.byType(Standing).evaluate())
      if ((element.widget as Standing).focused &&
          (ModalRoute.of(element)?.isCurrent ?? true))
        _nameOf(element),
  ];

  String get focused => lit.single;

  static String _nameOf(Element element) {
    var name = '';
    element.visitAncestorElements((above) {
      if (above.widget case Semantics(
        :final properties,
      ) when properties.label != null) {
        name = properties.label!;
        return false;
      }
      return true;
    });
    return name;
  }

  Rect get place {
    final element = find
        .byType(Standing)
        .evaluate()
        .where((e) => (e.widget as Standing).focused)
        .last;
    final box = element.findRenderObject()! as RenderBox;
    return MatrixUtils.transformRect(
      box.getTransformTo(null),
      Offset.zero & box.size,
    );
  }
}
