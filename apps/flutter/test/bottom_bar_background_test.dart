import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/chats/memory.dart';
import 'package:wordperch_playground/reader/composer/dock.dart';
import 'package:wordperch_playground/reader/composer/switch.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/studio/chat_preview/memory.dart';
import 'package:wordperch_playground/studio/chat_preview/server.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

const _screen = Size(402, 874);
const _dock = 152.0, _margin = 16.0;

bool _paints(Widget widget) => switch (widget) {
  ColoredBox(:final color) => color.a > 0,
  DecoratedBox() ||
  BackdropFilter() ||
  ShaderMask() ||
  PhysicalModel() ||
  PhysicalShape() ||
  RawImage() => true,
  CustomPaint(:final painter, :final foregroundPainter) =>
    painter != null || foregroundPainter != null,
  _ => false,
};

Rect? _place(Element element) {
  final box = element.findRenderObject();
  return box is RenderBox && box.attached && box.hasSize
      ? box.localToGlobal(Offset.zero) & box.size
      : null;
}

Element _page(WidgetTester tester) {
  final pages =
      find
          .byWidgetPredicate(
            (widget) =>
                widget is Scrollable &&
                axisDirectionToAxis(widget.axisDirection) == Axis.vertical,
          )
          .hitTestable()
          .evaluate()
          .toList()
        ..sort(
          (a, b) => _place(b)!.longestSide.compareTo(_place(a)!.longestSide),
        );
  return pages.first;
}

List<String> _behindTheBar(WidgetTester tester, String page) {
  final content = _page(tester);
  final bars = find.byWidgetPredicate(
    (widget) => widget is ScrollingPhoneBar || widget is ChatDock,
  );
  final reach = _place(content)!.bottom;
  final found = <String>[
    if (bars.evaluate().isEmpty) '$page has no bottom bar to check',
    if (reach < _screen.height) '$page stops at $reach, above the screen edge',
  ];
  content.visitAncestorElements((element) {
    final widget = element.widget;
    if (widget is ShaderMask ||
        widget is DecoratedBox &&
            widget.position == DecorationPosition.foreground) {
      found.add('$page is faded by ${widget.runtimeType}');
    }
    return true;
  });
  var above = false;
  void visit(Element element) {
    if (element == content) {
      above = true;
      return;
    }
    if (element.widget is GlassSurface) return;
    if (above && _paints(element.widget)) {
      final place = _place(element);
      if (place != null &&
          (Offset.zero & _screen).overlaps(place) &&
          place.bottom > _screen.height - _dock &&
          place.width > _screen.width - 2 * _margin) {
        found.add('$page has ${element.widget.runtimeType} at $place');
      }
    }
    element.visitChildren(visit);
  }

  tester.binding.rootElement!.visitChildren(visit);
  return found;
}

void main() {
  for (final appearance in ['DARK', 'PAPER', 'CONTRAST']) {
    testWidgets(
      'Nothing is painted between a page and the bottom bar in $appearance',
      (tester) async {
        newChatInTests = true;
        addTearDown(() => newChatInTests = null);
        tester.view
          ..physicalSize = _screen
          ..devicePixelRatio = 1
          ..padding = const FakeViewPadding(top: 59, bottom: 34)
          ..viewPadding = const FakeViewPadding(top: 59, bottom: 34);
        addTearDown(tester.view.reset);
        final storage = DeviceStorage({
          'welcomed': '1',
          'ui.language': 'en',
          'mode': appearance,
        });
        await storage.isolate(() async {
          final library = StudioLibrary('standard');
          final api = library.open(
            tv: false,
            wrap: (inner) =>
                ChatPreviewClient(inner, ChatPreviewState(), library.books),
          );
          addTearDown(api.close);
          final style = DeviceStyle(await ReadingSettings.open(null));
          Future<void> settle() async {
            for (var i = 0; i < 12; i++) {
              await tester.pump(const Duration(milliseconds: 120));
            }
          }

          await tester.pumpWidget(
            SpaceScope(
              SampleSpaces(),
              child: ReaderApplication(api, style: style, navigate: (_) {}),
            ),
          );
          await settle();
          final found = <String>[..._behindTheBar(tester, 'Home')];
          Future<void> visit(String name, Finder target) async {
            await tester.tap(target.hitTestable().first);
            await settle();
            found.addAll(_behindTheBar(tester, name));
          }

          Future<void> back() async {
            await tester.binding.handlePopRoute();
            await settle();
          }

          await visit('A book', find.text('The River Gate'));
          await back();
          await visit('Library', find.text('Library'));
          await visit('Authors', find.text('Authors'));
          await visit('An author', find.text('Mae Linden'));
          await back();
          await back();
          await visit('Notebook', find.text('Notebook'));
          await visit('Search', find.text('Search'));
          await tester.tap(find.text('Chats').hitTestable().first);
          await settle();
          await visit(
            'Chats',
            find.byWidgetPredicate(
              (widget) =>
                  widget is Semantics && widget.properties.label == 'All chats',
            ),
          );
          await visit('A book in Chats', find.text('A World of Tides'));
          await back();
          await visit('A chat', find.text('Rivers that run backwards'));
          expect(found, isEmpty);
          await tester.pumpWidget(const SizedBox());
          await tester.pump(const Duration(seconds: 31));
        });
      },
    );
  }
}
