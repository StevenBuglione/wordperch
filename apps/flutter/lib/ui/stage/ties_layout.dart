import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/quotation.dart';
import '../../domain/ties.dart';
import 'look.dart';
import 'passage.dart';

typedef TieSeat = ({Rect box, double size, Color color});
typedef TiePhrase = ({
  String of,
  String words,
  Rect box,
  TextStyle style,
  bool title,
});

class TiesLayout {
  TiesLayout({
    required this.size,
    required this.scene,
    required List<TieNode> nodes,
    required List<TieLink> links,
    required String? open,
    required String? title,
    required bool ring,
    required this.look,
    required this.scaler,
    required bool phone,
    String language = 'en',
  }) {
    final head = scene.head;
    if (head == null) return;
    final named = {for (final node in nodes) node.id: node};
    final left = StageLook.margin;
    final wide = size.width - left * 2;
    var top = 0.0;
    if (title != null) {
      final style = phone ? look.title(null, 27) : look.spoken(27);
      final tall = _tall(title, style, wide);
      phrases.add((
        of: '',
        words: title,
        box: Rect.fromLTWH(left, 0, wide, tall),
        style: style,
        title: true,
      ));
      top = tall + 24;
    }
    final foot = _rest(named, wide);
    final room = math.max(0.0, foot - top);
    final many = scene.beside.length;
    final leader = named[head]!;
    final quote = open == head ? leader.line : '';
    final quoted = quotedIn(language, quote);
    final inner = left + indent;
    final least = 17 / math.max(1, scaler.scale(17) / 17);
    var ease = 1.0;
    late double first, between, whole, own, said;
    late List<double> tells, others, tolds;
    final bright = many - scene.past.length;
    double other(int i) => scene.past.contains(scene.beside[i])
        ? 28
        : many == 1
        ? 56
        : const [0.0, 46.0, 40.0, 33.0, 28.0][math.min(bright, 4)];
    double told(int i) => scene.past.contains(scene.beside[i])
        ? 18
        : many == 1
        ? 32
        : const [0.0, 28.0, 24.0, 21.0, 19.0][math.min(bright, 4)];
    final beside = [for (final id in scene.beside) named[id]!];
    String tie(int i) =>
        tieLabel(links, ring && i > 0 ? beside[i - 1].id : head, beside[i].id);
    final led = ring ? wide - indent : wide;
    double wordsAt(double size) =>
        quote.isEmpty ? 0 : _tall(quoted, look.spoken(size), wide) + 26;
    for (; ease > .42; ease -= .06) {
      first =
          (many == 0
              ? 60
              : many == 1
              ? 56
              : many == 2
              ? 50
              : 42) *
          ease;
      others = [for (var i = 0; i < many; i++) other(i) * ease];
      tolds = [for (var i = 0; i < many; i++) math.max(least, told(i) * ease)];
      own =
          _name(leader.name, first, led).height +
          (leader.detail.isEmpty
              ? 0
              : _tall(leader.detail, look.detail(), led) + 6);
      said = wordsAt(quoteSize(quote.length) * ease);
      tells = [
        for (var i = 0; i < many; i++)
          tie(i).isEmpty
              ? 0
              : _tall(tie(i), look.spoken(tolds[i]), wide - indent),
      ];
      whole = own + said;
      for (var i = 0; i < many; i++) {
        whole +=
            _name(beside[i].name, others[i], wide - indent).height + tells[i];
      }
      between = many == 0
          ? 0
          : (room - whole) / (many == 1 ? 3.0 : many * 1.3 + .7);
      if (between >= (many == 0 ? -1 : 20) && whole <= room) break;
    }
    between = between.clamp(12.0, many == 1 ? 104.0 : 92.0);
    final telling = tells.where((tell) => tell > 0).length;
    if (many > 1 && whole + between * many + 4 * telling > room) {
      between = math.max(2, (room - whole - 4 * telling) / many);
    }
    final near = many == 1 ? between : 4.0;
    final taken = whole + between * many + near * telling;
    var y = top + math.max(0, room - taken) * (many == 0 ? .36 : .42);
    y = _place(leader, first, Offset(ring ? inner : left, y), led, look.first);
    if (leader.detail.isNotEmpty) {
      final tall = _tall(leader.detail, look.detail(), led);
      phrases.add((
        of: head,
        words: leader.detail,
        box: Rect.fromLTWH(ring ? inner : left, y + 6, led, tall),
        style: look.detail(),
        title: false,
      ));
      y += 6 + tall;
    }
    starts = y + 14;
    if (quote.isNotEmpty) {
      final style = look.spoken(quoteSize(quote.length) * ease);
      final set = balanced(wide, (wide) => _tall(quoted, style, wide));
      phrases.add((
        of: head,
        words: quoted,
        box: Rect.fromLTWH(left, y + 26, set + 1, said - 26),
        style: style,
        title: false,
      ));
    }
    for (var i = 0; i < many; i++) {
      y += between;
      final words = tie(i);
      if (words.isNotEmpty) {
        final past = scene.past.contains(beside[i].id);
        final style = look.spoken(tolds[i], past ? look.quiet : look.ink);
        final set = balanced(
          wide - indent,
          (wide) => _tall(words, style, wide),
        );
        phrases.add((
          of: beside[i].id,
          words: words,
          box: Rect.fromLTWH(inner, y, set + 1, tells[i]),
          style: style,
          title: false,
        ));
        y += tells[i] + near;
      }
      y = _place(
        beside[i],
        others[i],
        Offset(inner, y),
        wide - indent,
        scene.past.contains(beside[i].id)
            ? Color.lerp(look.quiet, look.ink, .45)!
            : look.ink,
      );
    }
  }

  static const indent = 42.0;
  final Size size;
  final TieScene scene;
  final StageLook look;
  final TextScaler scaler;
  final seats = <String, TieSeat>{};
  final phrases = <TiePhrase>[];
  double starts = 0, rests = 0;

  TextPainter _set(String words, TextStyle style, double wide) => TextPainter(
    text: TextSpan(text: words, style: style),
    textDirection: TextDirection.ltr,
    textScaler: scaler,
  )..layout(maxWidth: wide);

  double _tall(String words, TextStyle style, double wide) {
    final painter = _set(words, style, wide);
    final tall = painter.height;
    painter.dispose();
    return tall;
  }

  Size _name(String name, double size, double wide) {
    final painter = _set(name, look.title(null, size), double.infinity);
    final own = painter.size;
    painter.dispose();
    final fit = math.min(1, wide / own.width);
    return own * fit.toDouble();
  }

  double _place(
    TieNode node,
    double size,
    Offset at,
    double wide,
    Color color,
  ) {
    final full = _name(node.name, size, double.infinity);
    final own = _name(node.name, size, wide);
    seats[node.id] = (
      box: at & own,
      size: size * own.width / math.max(1, full.width),
      color: color,
    );
    return at.dy + own.height;
  }

  double _rest(Map<String, TieNode> named, double wide) {
    if (scene.resting.isEmpty) return rests = size.height - 6;
    const row = 44.0, gap = 22.0;
    var text = 21.0;
    late List<({String id, Size size, double x, int line})> set;
    while (true) {
      set = [];
      var x = 0.0, line = 0;
      for (final id in scene.resting) {
        final own = _name(named[id]!.name, text, wide);
        if (x > 0 && x + own.width > wide) {
          x = 0;
          line++;
        }
        set.add((id: id, size: own, x: x, line: line));
        x += own.width + gap;
      }
      if (line < 3 || text <= 15) break;
      text -= 1.5;
    }
    final lines = set.last.line + 1;
    rests = size.height - lines * row;
    for (final each in set) {
      final own = each.size;
      final full = _name(named[each.id]!.name, text, double.infinity);
      seats[each.id] = (
        box:
            Offset(
              StageLook.margin + each.x,
              rests + each.line * row + (row - own.height) / 2,
            ) &
            own,
        size: text * own.width / math.max(1, full.width),
        color: look.quiet,
      );
    }
    return rests - 22;
  }
}
