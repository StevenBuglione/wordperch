import 'dart:convert';
import 'dart:js_interop';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/library.dart';

@JS('navigator.userAgent.toString')
external String browser();

@JS('performance.now')
external double sinceNavigation();

Future<void> main() async {
  final began = sinceNavigation();
  final binding = WidgetsFlutterBinding.ensureInitialized();
  final storage = DeviceStorage({
    'welcomed': '1',
    'ui.language': 'en',
    'mode': 'DARK',
  });
  await storage.isolate(() async {
    final results = <String, Object>{};
    final frames = <ui.FrameTiming>[];
    binding.addTimingsCallback(frames.addAll);
    final ticks = <(int, bool)>[];
    int clock() => binding.currentSystemFrameTimeStamp.inMicroseconds;
    void observe(Duration _) {
      ticks.add((clock(), binding.hasScheduledFrame));
      binding.addPostFrameCallback(observe);
    }

    binding.addPostFrameCallback(observe);
    try {
      final style = DeviceStyle(await ReadingSettings.open(null));
      final library = StudioLibrary('standard');
      runApp(
        ReaderApplication(
          library.open(
            tv: false,
            wrap: (inner) => ChatPreviewClient(
              ManyBooks(inner),
              ChatPreviewState(),
              library.books,
            ),
          ),
          style: style,
          navigate: (_) {},
        ),
      );
      await binding.waitUntilFirstFrameRasterized;
      results['began'] = began;
      results['first'] = sinceNavigation();
      for (var i = 0; i < 400 && !shownWords().contains('Library'); i++) {
        await Future<void>.delayed(const Duration(milliseconds: 10));
      }
      await binding.endOfFrame;
      results['ready'] = sinceNavigation();
      final started = clock();
      results['started'] = started;
      await Future<void>.delayed(const Duration(milliseconds: 5000));
      for (final label in const ['Library', 'Books']) {
        press(label);
        await Future<void>.delayed(const Duration(milliseconds: 1500));
      }
      final opened = <List<int>>[];
      for (var turn = 0; turn < 20; turn++) {
        await binding.endOfFrame;
        final from = clock();
        press('More filters');
        await Future<void>.delayed(const Duration(milliseconds: 800));
        if (turn == 0) results['open'] = shownWords();
        tapAt(const Offset(60, 640));
        await Future<void>.delayed(const Duration(milliseconds: 800));
        opened.add([from, clock()]);
      }
      await Future<void>.delayed(const Duration(milliseconds: 1500));
      final view = binding.platformDispatcher.views.first;
      results['browser'] = browser();
      results['wasm'] = const bool.fromEnvironment('dart.tool.dart2wasm');
      results['size'] = '${view.physicalSize} ${view.devicePixelRatio}';
      results['openings'] = opened;
      results['phases'] = [
        for (final f in frames)
          [for (final p in ui.FramePhase.values) f.timestampInMicroseconds(p)],
      ];
      results['ticks'] = [
        for (final t in ticks) [t.$1, t.$2 ? 1 : 0],
      ];
    } on Object catch (error, trace) {
      results['failure'] = '$error $trace';
    }
    await http.post(Uri.base.resolve('/result'), body: jsonEncode(results));
  });
}

class ManyBooks extends http.BaseClient {
  ManyBooks(this.inner);
  final http.Client inner;
  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final address = request.url.toString(),
        plain = address.replaceAll(RegExp(r'x\d+-'), '');
    http.BaseRequest asked = request;
    if (plain != address) {
      asked = http.Request(request.method, Uri.parse(plain))
        ..headers.addAll(request.headers);
    }
    final reply = await inner.send(asked);
    if (request.method != 'GET' ||
        reply.statusCode != 200 ||
        !(request.url.path.endsWith('/home') ||
            request.url.path.endsWith('/books'))) {
      return reply;
    }
    final bytes = await reply.stream.toBytes();
    final value = jsonDecode(utf8.decode(bytes)) as Map<String, dynamic>;
    final few = (value['books'] as List).cast<Map<String, dynamic>>();
    value['books'] = [
      ...few,
      if (few.isNotEmpty)
        for (var i = 0; few.length + i < 90; i++)
          {
            ...few[i % few.length],
            'id': 'x$i-${few[i % few.length]['id']}',
            'title': '${few[i % few.length]['title']} ${i + 2}',
            'coverPath': 'books/x$i-${few[i % few.length]['id']}/cover',
            'status': 'unread',
            'progressPercent': 0,
          },
    ];
    if (value.containsKey('total')) {
      value['total'] = (value['books'] as List).length;
    }
    final out = utf8.encode(jsonEncode(value));
    return http.StreamedResponse(
      Stream.value(out),
      200,
      contentLength: out.length,
      headers: {...reply.headers}..remove('content-length'),
    );
  }
}

void press(String label) {
  Offset? at;
  for (final e in _shown()) {
    final w = e.widget;
    if (w is Semantics && w.properties.label == label ||
        w is Tooltip && w.message == label ||
        w is Text && w.data == label) {
      final box = e.findRenderObject();
      if (box is RenderBox && box.hasSize) {
        at ??= box.localToGlobal(box.size.center(Offset.zero));
      }
    }
  }
  if (at == null) throw StateError('nothing called $label');
  tapAt(at);
}

void tapAt(Offset at) => GestureBinding.instance
  ..handlePointerEvent(PointerDownEvent(pointer: 91, position: at))
  ..handlePointerEvent(PointerUpEvent(pointer: 91, position: at));

Iterable<Element> _shown() sync* {
  final found = <Element>[];
  void look(Element e) {
    final w = e.widget;
    if (w is Offstage && w.offstage ||
        w is Visibility && !w.visible ||
        w is TickerMode && !w.enabled) {
      return;
    }
    found.add(e);
    e.visitChildren(look);
  }

  WidgetsBinding.instance.rootElement!.visitChildren(look);
  yield* found;
}

String shownWords() => [
  for (final e in _shown())
    if (e.widget case final Text t) t.data ?? '',
].where((w) => w.length > 2).join('|');
