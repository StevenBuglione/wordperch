import 'dart:io';
import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/typography.dart';

import 'heard_order.dart';
import 'page_measure.dart';
import 'phone_pages.dart';
import 'phone_tour.dart';
import 'steady_binding.dart';
import 'titles_through.dart';

const _backdrop = 700.0, _notch = 59.0;
double _above = 59, _below = 34;
bool _sideways = false;
final _pictures = Platform.environment['PAGE_PICTURES'];

String _span(Piece piece) =>
    '${piece.name} (${piece.place.top.round()} to '
    '${piece.place.bottom.round()})';

bool _solid(Piece piece) => piece.place.height < _backdrop;

List<String> _covered(
  PageMeasure page,
  Size screen, {
  required bool atTop,
  bool level = false,
}) {
  final area = switch (page.scroll) {
    final scroll? => placeOf(scroll)!,
    _ => Offset.zero & screen,
  };
  final near = math.min(area.height / 2, 200);
  final scrolling = page.content.where((p) => p.scrolls && _solid(p)).toList();
  final fixed = page.content
      .where((p) => !p.scrolls && p.name != 'a picture')
      .followedBy(page.bars)
      .toList();
  final wrong = <String>[];
  for (final bar in fixed) {
    final beside = atTop
        ? bar.place.center.dy < area.top + near
        : bar.place.center.dy > area.bottom - near;
    if (!beside) continue;
    for (final piece in scrolling) {
      if (_overlap(piece, bar, level && atTop)) {
        wrong.add('${_span(piece)} is under ${_span(bar)}');
      }
    }
  }
  final placed = atTop
      ? fixed.where((p) => p.name != 'a button')
      : const <Piece>[];
  for (final piece in [...scrolling, ...placed]) {
    if (atTop && piece.place.top < _above - 1) {
      wrong.add('${_span(piece)} is under the status bar');
    }
    final reach = piece.scrolls && atTop ? double.infinity : screen.height;
    if (piece.place.bottom > reach - _below + (piece.scrolls ? 1 : 11)) {
      wrong.add('${_span(piece)} is under the home indicator');
    }
  }
  return wrong;
}

bool _overlap(Piece piece, Piece bar, bool level) {
  final shared = piece.place.intersect(bar.place);
  return shared.height > 1 &&
      (piece.name != 'a picture' && !level || shared.width > 1);
}

List<String> _underTheNotch(PageMeasure page, Size screen) => [
  for (final piece in page.content.followedBy(page.bars))
    if (_sideways && piece.name.startsWith('"'))
      if (piece.place.left < _notch - 1 && piece.place.right > 0 ||
          piece.place.right > screen.width - _notch + 1)
        '${piece.name} is under the camera',
];

List<String> _low(WidgetTester tester) => [
  for (final title in find.byType(PhoneTitle).hitTestable().evaluate())
    if (placeOf(title) case final place? when place.top > _above + 24)
      '"${(title.widget as PhoneTitle).label}" starts low, at ${place.top.round()}',
];

List<String> _cut(PageMeasure measure) {
  final position = measure.position, page = measure.page;
  if (position == null || page == null || !measure.wholePage) return const [];
  if (position.maxScrollExtent <= position.minScrollExtent) return const [];
  final area = placeOf(measure.scroll!)!;
  return [
    if (area.top > page.top + 1 && !measure.unclipped)
      'scrolling stops at ${area.top.round()}, below the top',
    if (area.bottom < page.bottom - 1 && !measure.unclipped)
      'scrolling stops at ${area.bottom.round()}, above the bottom',
  ];
}

List<String> _otherFades(PageMeasure measure) {
  final scroll = measure.scroll;
  if (scroll == null || !measure.wholePage) return const [];
  final wrong = <String>[];
  var fades = 0;
  scroll.visitAncestorElements((element) {
    final widget = element.widget;
    if (widget is ClearTop) fades++;
    if (widget is ShaderMask ||
        widget is DecoratedBox &&
            widget.position == DecorationPosition.foreground) {
      wrong.add('${widget.runtimeType} fades the page. Only ClearTop may');
    }
    return true;
  });
  return [...wrong, if (fades > 1) 'the page fades $fades times'];
}

List<String> _throughTheClock(PageMeasure measure) {
  final scroll = measure.scroll;
  if (scroll == null || !measure.wholePage) return const [];
  if (_sideways) return const [];
  if (placeOf(scroll)!.top > _above - 1 && !measure.unclipped) return const [];
  var cleared = false;
  scroll.visitAncestorElements((element) {
    if (element.widget case ClearTop(:final clock, :final enabled)) {
      final top = placeOf(element)!.top;
      cleared = enabled && top + clock >= _above;
    }
    return !cleared;
  });
  return [if (!cleared) 'words show through the clock'];
}

const _nearTop = 130, _nearFoot = 110, _step = 3, _across = .97;

Future<List<String>> _hardEdges(PhoneTour tour) async {
  final (:width, :height, :bytes) = await tour.pixels();
  bool changes(int x, int y) {
    final here = (y * width + x) * 4, above = here - width * 4;
    var most = 0;
    for (var i = 0; i < 3; i++) {
      most = math.max(most, (bytes[here + i] - bytes[above + i]).abs());
    }
    return most >= _step;
  }

  return [
    for (var y = 1; y < height; y++)
      if (y < _nearTop || y > height - _nearFoot)
        if ([
              for (var x = 0; x < width; x++)
                if (changes(x, y)) x,
            ].length >
            width * _across)
          'the background has a hard edge across the page at $y',
  ];
}

void checkPageTops(
  Size screen, {
  double textScale = 1,
  String appearance = 'DARK',
  Set<String>? only,
  bool heard = false,
}) {
  final light = appearance == 'PAPER';
  _sideways = screen.width > screen.height && screen.height < 510;
  if (_sideways) {
    _above = 0;
    _below = 21;
  }
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);
  final seen = <String>{};
  var opened = 0;
  for (final (index, page) in phonePages.indexed) {
    if (only?.contains(page.name) == false) continue;
    testWidgets('${page.name} clears its bars', (tester) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          Future<void> photograph(String moment) async {
            if (_pictures == null) return;
            final name = page.name.replaceAll(RegExp('[^A-Za-z0-9]+'), '-');
            await tour.photograph(
              '$_pictures/${'$index'.padLeft(3, '0')}-$name-$moment.png',
            );
          }

          await page.open(tour);
          await tour.loadPictures();
          final found = <String>[];
          if (heard && !inAnotherOrder.containsKey(page.name)) {
            final handle = tester.ensureSemantics();
            await tour.settle(1);
            if (heardOutOfOrder(tester, page.name) case final wrong?) {
              found.add(wrong);
            }
            handle.dispose();
          }
          var measure = PageMeasure(tester);
          final position = measure.position;
          final upward = measure.direction == AxisDirection.up;
          Future<void> reach({required bool top}) async {
            if (position == null) return;
            for (var i = 0, last = double.nan; i < 40; i++) {
              if (i > 5 && position.pixels == last) break;
              last = position.pixels;
              final end = top == upward
                  ? position.maxScrollExtent
                  : position.minScrollExtent;
              position.jumpTo(
                end.isFinite
                    ? end
                    : position.pixels + position.viewportDimension,
              );
              await tour.settle(3);
            }
            measure = PageMeasure(tester);
          }

          await photograph('rest');
          found.addAll(await _hardEdges(tour));
          if (upward) await reach(top: true);
          found
            ..addAll(_covered(measure, screen, atTop: true, level: page.level))
            ..addAll(_underTheNotch(measure, screen))
            ..addAll(_low(tester))
            ..addAll(page.flows ? _cut(measure) : const []);
          seen.addAll(measure.kinds);
          if (position != null && position.maxScrollExtent > 0) {
            position.jumpTo(math.min(90, position.maxScrollExtent));
            await tour.settle(3);
            measure = PageMeasure(tester);
            if (page.flows) {
              found
                ..addAll(measure.bands.map((b) => '$b is behind a bar'))
                ..addAll(_otherFades(measure))
                ..addAll(_throughTheClock(measure));
            }
            found.addAll(TitleMeasure(tester).through(light: light));
            await photograph('scrolled');
          }
          await reach(top: false);
          await photograph('end');
          found.addAll(_covered(measure, screen, atTop: false));
          expect(
            found,
            isEmpty,
            reason: '${page.name}: ${found.toSet().join('; ')}',
          );
          opened++;
        },
        screen: screen,
        textScale: textScale,
        appearance: appearance,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
    });
  }
  if (only != null) {
    test('Every page asked for is opened', () => expect(opened, only.length));
    return;
  }
  test('Every page in the source is opened or named', () {
    if (opened < phonePages.length) {
      markTestSkipped(
        'Only $opened of ${phonePages.length} pages cleared their bars in '
        'this run. Run the whole file to check that every page is opened.',
      );
      return;
    }
    expect(pageClasses().difference(seen), unopened.keys.toSet());
  });
}

void checkPageTitles(
  Size screen, {
  FakeViewPadding edges = FakeViewPadding.zero,
  Set<String>? only,
}) {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);
  final pages = [
    for (final page in phonePages)
      if (only?.contains(page.name) ?? true) page,
  ];
  test('Every page asked for exists', () {
    expect(pages.length, only?.length ?? phonePages.length);
  });
  for (final page in pages) {
    testWidgets('no letters show through a title of ${page.name}', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          final found = <String>{};
          for (final by in [24.0, 48.0, 90.0, 400.0]) {
            await scrollLists(tester, by, () => tour.settle(5));
            found.addAll(TitleMeasure(tester).through(light: false));
          }
          expect(found, isEmpty, reason: '${page.name}: ${found.join('; ')}');
        },
        screen: screen,
        edges: edges,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
    });
  }
}

final _frame = RegExp(
  r'(?<![\w.])(?:Scaffold|PreferencePage|PhoneSettingsPage|Subpage|MarketPage'
  r'|AccountPanel|_AccountPanel|ReachTop|PageTop|PhoneForm|SettingsHeading'
  r'|UnderFloating|UnderHeading|studyPage|PageFrame)(?:\.\w+)?\(',
);
final _class = RegExp(
  r'^(?:\w+ )*class (\w+)(?:<[^{]*?>)?(?: extends State<(\w+))?',
  multiLine: true,
);

Set<String> pageClasses() {
  final found = <String>{};
  final files = Directory('lib/reader')
      .listSync(recursive: true)
      .whereType<File>()
      .where((f) => f.path.endsWith('.dart'));
  for (final file in files) {
    final source = file.readAsStringSync();
    final classes = _class.allMatches(source).toList();
    for (final use in _frame.allMatches(source)) {
      final owner = classes.where((c) => c.start < use.start).lastOrNull;
      if (owner == null || owner.end > use.start) continue;
      found.add(owner[2] ?? owner[1]!);
    }
  }
  return found;
}
