import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/symbol_pen.dart';
import 'package:wordperch_playground/ui/symbol_pose.dart';
import 'package:wordperch_playground/ui/wp_symbol.dart';

import '../tool/symbols.dart';

void main() {
  test('a page cannot draw a Material icon', () {
    const page = 'lib/reader/library.dart';
    for (final code in [
      'leading: const Icon(Icons.login),',
      'child: ImageIcon(picture),',
      'return ExpansionTile(title: title);',
    ]) {
      expect(drawn(page, code), hasLength(1), reason: code);
    }
    for (final code in [
      'leading: const WpGlyph(Icons.login),',
      'painter: _Icon(kind, color),',
      'return ExpansionTile(trailing: const ExpandMark());',
    ]) {
      expect(drawn(page, code), isEmpty, reason: code);
    }
  });

  test('an icon name needs a drawing', () {
    final names = known('Icons.close: WpSymbol.close,');
    expect(unknown('a.dart', 'WpGlyph(Icons.close)', names), isEmpty);
    expect(unknown('a.dart', 'WpGlyph(Icons.alarm)', names), hasLength(1));
  });

  test('the list of exceptions only shrinks', () {
    expect(weigh({'a.dart': 2}, {'a.dart': 2}), isEmpty);
    expect(weigh({'a.dart': 3}, {'a.dart': 2}), hasLength(1));
    expect(weigh({'a.dart': 1}, {'a.dart': 2}), hasLength(1));
    expect(weigh({'b.dart': 1}, {}), hasLength(1));
  });

  test('every icon stays inside its box at every weight', () {
    for (final symbol in WpSymbol.values) {
      for (final weight in SymbolWeight.values) {
        final reach = reachOf(symbol, weight.stroke(20));
        expect(
          const Rect.fromLTRB(0, 0, 24, 24).expandToInclude(reach),
          const Rect.fromLTRB(0, 0, 24, 24),
          reason: '${symbol.name} ${weight.name} $reach',
        );
      }
    }
  });

  test('a morph starts and ends on the icon itself', () {
    const pairs = [
      (WpSymbol.viewFocus, WpSymbol.viewListen),
      (WpSymbol.viewListen, WpSymbol.viewPage),
      (WpSymbol.viewPage, WpSymbol.viewFocus),
      (WpSymbol.bookmark, WpSymbol.bookmarkFilled),
      (WpSymbol.play, WpSymbol.pause),
      (WpSymbol.more, WpSymbol.close),
    ];
    for (final (a, b) in pairs) {
      final from = SymbolPose.of(a)!, to = SymbolPose.of(b)!;
      expect(from.reaches(to), isTrue, reason: '${a.name} ${b.name}');
      for (final (t, symbol) in [(0.0, a), (1.0, b)]) {
        final drawn = _reach(from.toward(to, t).parts());
        final still = _reach(symbol.parts);
        expect(drawn.left, closeTo(still.left, .12), reason: symbol.name);
        expect(drawn.top, closeTo(still.top, .12), reason: symbol.name);
        expect(drawn.right, closeTo(still.right, .12), reason: symbol.name);
        expect(drawn.bottom, closeTo(still.bottom, .12), reason: symbol.name);
      }
    }
  });
}

Rect reachOf(WpSymbol symbol, double stroke) => _reach(symbol.parts, stroke);

Rect _reach(List<SymbolPart> parts, [double stroke = 1.82]) => parts
    .where((part) => part.ink != SymbolInk.cut && part.ink != SymbolInk.gap)
    .map((part) {
      final wide = part.ink == SymbolInk.flat ? 0.0 : stroke * part.weight / 2;
      return _bounds(part.path).inflate(wide);
    })
    .reduce((a, b) => a.expandToInclude(b));

Rect _bounds(Path path) => [
  for (final metric in path.computeMetrics())
    for (var i = 0; i <= 40; i++)
      metric.getTangentForOffset(metric.length * i / 40)!.position,
].map((at) => at & Size.zero).reduce((a, b) => a.expandToInclude(b));
