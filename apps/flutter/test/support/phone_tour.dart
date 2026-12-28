import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/biometrics.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/diagnostics/reports.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/store_build.dart';
import 'package:wordperch_playground/reader/admin/fixed_sheet.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/focus/frame.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/music/replies.dart';
import 'package:wordperch_playground/studio/sample_devices.dart';
import 'package:wordperch_playground/studio/sample_glance.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

import 'faded_glass.dart';
import 'open_calls.dart';
import 'orb_view.dart';
import 'page_measure.dart';

class SampleReplies extends http.BaseClient {
  SampleReplies(this.inner, this.replies);
  final http.Client inner;
  final Map<String, Object> replies;

  @override
  Future<http.StreamedResponse> send(http.BaseRequest request) async {
    final path = request.url.path.substring('/api/v2/'.length);
    final reply =
        replies['${request.method} $path'] ?? replies[path] ?? replies['*'];
    final answer = switch (reply) {
      final http.Response? Function(http.BaseRequest) asked => asked(request),
      final http.Response? Function() now => now(),
      final Future<http.Response> Function() later => await later(),
      final Future<http.Response?> Function(http.BaseRequest) later =>
        await later(request),
      _ => null,
    };
    if (answer == null && reply is! Json && path == 'admin/glance') {
      return _whole(
        await sampleGlance(
          (part) async => http.Response.fromStream(
            await send(
              http.Request('GET', request.url.replace(path: '/api/v2/$part')),
            ),
          ),
        ),
        request,
      );
    }
    if (answer != null) return _whole(answer, request);
    if (reply == null || reply is Function) return inner.send(request);
    return http.StreamedResponse(
      Stream.value(utf8.encode(jsonEncode(reply))),
      200,
      headers: {'content-type': 'application/json'},
      request: request,
    );
  }

  static http.StreamedResponse _whole(
    http.Response answer,
    http.BaseRequest request,
  ) => http.StreamedResponse(
    Stream.value(answer.bodyBytes),
    answer.statusCode,
    headers: answer.headers,
    request: request,
  );

  @override
  void close() => inner.close();
}

class PhoneTour {
  PhoneTour(this.tester, this.library, this.api, this.chats);
  final WidgetTester tester;
  final StudioLibrary library;
  final Api api;
  final ChatPreviewClient chats;

  static const _links = MethodChannel('plugins.flutter.io/url_launcher');

  static Future<void> loadFonts() async {
    final families =
        jsonDecode(await rootBundle.loadString('FontManifest.json')) as List;
    for (final family in families.cast<Json>()) {
      final font = FontLoader(family['family'] as String);
      for (final file in (family['fonts'] as List).cast<Json>()) {
        font.addFont(rootBundle.load(file['asset'] as String));
      }
      await font.load();
    }
  }

  static Future<void> run(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    required Size screen,
    double textScale = 1,
    String appearance = 'DARK',
    String state = 'owner',
    bool signedOut = false,
    bool welcomed = true,
    List<String> path = const [],
    String? layout,
    Map<String, Object> replies = const {},
    SampleMusic? music,
    SampleNovel? novel,
    Map<String, String> settings = const {},
    bool store = storeBuild,
    bool tv = false,
    bool browser = false,
    Widget Function(Widget app, StudioLibrary library)? around,
    ChatPreviewState? chats,
    DeviceReports? reports,
    BrowserHistory? history,
    FakeViewPadding? edges,
  }) async {
    final insets =
        edges ??
        (screen.width > screen.height && screen.height < 510
            ? const FakeViewPadding(left: 59, right: 59, bottom: 21)
            : const FakeViewPadding(top: 59, bottom: 34));
    tester.view
      ..physicalSize = screen
      ..devicePixelRatio = 1
      ..padding = insets
      ..viewPadding = insets;
    tester.platformDispatcher.textScaleFactorTestValue = textScale;
    final messenger = tester.binding.defaultBinaryMessenger
      ..setMockMethodCallHandler(_links, (_) async => true);
    addTearDown(() => messenger.setMockMethodCallHandler(_links, null));
    addTearDown(() => OrbLight.leftToPictures = null);
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    final storage = DeviceStorage({
      if (welcomed) 'welcomed': '1',
      'ui.language': 'en',
      'mode': appearance,
      ...settings,
    });
    Future<void> visit() async {
      final library = StudioLibrary(
        state,
        signedOut: signedOut,
        layout: layout,
        music: music,
        novel: novel,
      );
      late final ChatPreviewClient talks;
      final api = library.open(
        tv: tv,
        store: store,
        watch: reports,
        wrap: (inner) => SampleReplies(
          talks = ChatPreviewClient(
            inner,
            chats ?? ChatPreviewState(),
            library.books,
          ),
          replies,
        ),
      );
      final tour = PhoneTour(tester, library, api, talks);
      final calls = OpenCalls(tester);
      final glass = screen.shortestSide < 600 ? GlassWatch.start(tester) : null;
      final app = ReaderApplication(
        api,
        key: UniqueKey(),
        style: DeviceStyle(await ReadingSettings.open(null)),
        navigate: (_) {},
        startPath: path,
        browser: browser,
        history: history,
      );
      final view = OrbView(tester.view)..leaveOrbToPictures();
      await pumpOrbView(tester, view, around?.call(app, library) ?? app);
      await tour.settle();
      try {
        await body(tour);
        final faded = glass?.found ?? const <String>{};
        expect(faded, isEmpty, reason: faded.join('\n'));
      } finally {
        glass?.stop();
        await pumpOrbView(tester, view, const SizedBox());
        await tester.pump(const Duration(seconds: 31));
        api.close();
        await calls.answered();
      }
    }

    await storage.isolate(
      () => runZoned(
        visit,
        zoneValues: {
          Biometrics: SampleFace(known: state == 'facePhone' ? 'k' * 43 : null),
        },
      ),
    );
  }

  ReadingSession get focused =>
      tester.widget<FocusFrame>(find.byType(FocusFrame)).r;

  LibrarySession get session =>
      tester.widget<DiscoveryView>(find.byType(DiscoveryView)).session;

  BuildContext get context =>
      tester.element(find.byType(Overlay).first).findRenderObject()!.attached
      ? _innermost()
      : tester.element(find.byType(Navigator).first);

  BuildContext _innermost() {
    BuildContext? found;
    void look(Element element) {
      if (element.widget is Material || element.widget is Scaffold) {
        if (ModalRoute.of(element)?.isCurrent ?? false) found ??= element;
      }
      if (found == null) element.visitChildren(look);
    }

    tester.binding.rootElement!.visitChildren(look);
    return found!;
  }

  CatalogBook get book => CatalogBook.fromJson(library.books.first);

  Future<void> becomes(Size screen, [FakeViewPadding? edges]) async {
    tester.view.physicalSize = screen;
    if (edges != null) {
      tester.view
        ..padding = edges
        ..viewPadding = edges;
    }
    await settle();
  }

  Future<void> settle([int frames = 14]) async {
    for (var i = 0; i < frames; i++) {
      await tester.pump(const Duration(milliseconds: 120));
    }
  }

  Future<void> show(Widget page) async {
    start(showPage<void>(context, page));
    await settle();
  }

  Future<void> prefer(Widget page) async {
    start(openPreference<void>(context, page));
    await settle();
  }

  Future<void> panel(Widget content) async {
    start(showPanel<void>(context, content));
    await settle();
  }

  Future<void> sheet(Widget content) async {
    start(showFixedSheet<void>(context, content));
    await settle();
  }

  void start(Future<Object?> work) => work.ignore();

  Future<void> steps(List<String> names) async {
    for (final name in names) {
      if (name.startsWith('?')) {
        if (_shows(name.substring(1))) await tap(name.substring(1));
      } else {
        await tap(name.split('|').firstWhere(_shows, orElse: () => name));
      }
    }
  }

  bool _shows(String name) => labels.contains(name);

  Future<void> allBooks() async {
    await tap('Library');
    if (!displayOf(context).roomy) await tapStarting('All ');
  }

  Future<void> visit(List<String> path) async {
    ReaderNavigation.of(context)!.visit!(ReaderLocation(path)).ignore();
    await settle();
  }

  Future<void> tap(String name) => _tap(name, (label) => label == name);

  Future<void> tapStarting(String name) =>
      _tap(name, (label) => label?.startsWith(name) ?? false);

  Future<void> _tap(String name, bool Function(String? label) named) async {
    final all = find.byWidgetPredicate(
      (widget) =>
          widget is Text && named(widget.data) ||
          widget is Tooltip && named(widget.message) ||
          widget is Semantics && named(widget.properties.label),
    );
    final scroll = PageMeasure(tester).position;
    do {
      for (final element in all.evaluate().toList().reversed) {
        if (!element.mounted) continue;
        if (!(ModalRoute.of(element)?.isCurrent ?? true)) continue;
        await Scrollable.ensureVisible(element, alignment: .5);
        await settle(2);
        final hit = find.byElementPredicate((e) => e == element).hitTestable();
        if (hit.evaluate().isEmpty) continue;
        await tester.tap(hit);
        await settle();
        return;
      }
    } while (await _further(scroll) || await _beside(scroll));
    throw StateError(
      'Nothing called "$name" can be tapped among ${labels.join(' | ')}',
    );
  }

  Future<bool> _beside(ScrollPosition? page) async {
    for (final list in tester.stateList<ScrollableState>(
      find.byType(Scrollable).hitTestable(),
    )) {
      if (list.position == page || list.position.axis != Axis.vertical) {
        continue;
      }
      if (await _further(list.position)) return true;
    }
    return false;
  }

  Future<bool> _further(ScrollPosition? scroll) async {
    if (scroll == null || scroll.pixels >= scroll.maxScrollExtent) return false;
    scroll.jumpTo(math.min(scroll.pixels + 240, scroll.maxScrollExtent));
    await settle(2);
    return true;
  }

  Set<String> get labels => {
    for (final element
        in find
            .byType(Text)
            .evaluate()
            .followedBy(find.byType(Tooltip).evaluate()))
      if (ModalRoute.of(element)?.isCurrent ?? true)
        switch (element.widget) {
          Text(:final data?) => data,
          Tooltip(:final message?) => message,
          _ => '',
        },
    for (final element in find.byType(Semantics).evaluate())
      if (ModalRoute.of(element)?.isCurrent ?? true)
        (element.widget as Semantics).properties.label ?? '',
  };

  Future<T> _picture<T>(Future<T> Function(ui.Image picture) use) async {
    final view = tester.binding.renderViews.first;
    final layer = view.debugLayer! as OffsetLayer;
    final result = await tester.runAsync(() async {
      final picture = await layer.toImage(Offset.zero & view.size);
      try {
        return await use(picture);
      } finally {
        picture.dispose();
      }
    });
    return result as T;
  }

  Future<void> photograph(String file) => _picture((picture) async {
    final data = await picture.toByteData(format: ui.ImageByteFormat.png);
    File(file)
      ..parent.createSync(recursive: true)
      ..writeAsBytesSync(data!.buffer.asUint8List());
  });

  Future<({int width, int height, Uint8List bytes})> pixels() =>
      _picture((picture) async {
        final data = await picture.toByteData();
        return (
          width: picture.width,
          height: picture.height,
          bytes: data!.buffer.asUint8List(),
        );
      });

  Future<void> loadPictures() async {
    for (var i = 0; i < 6; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 25)),
      );
      await settle(2);
    }
  }
}
