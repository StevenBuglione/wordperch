import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../domain/person_name.dart';
import '../../../kit.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/symbol_view.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';

typedef PauseChapter = ({
  int? number,
  String? name,
  String? time,
  bool here,
  bool read,
});

typedef PausePerson = ({String name, String quote, String? earlier});

class PauseStrip extends StatelessWidget {
  const PauseStrip({
    required this.width,
    required this.from,
    required this.count,
    required this.card,
    super.key,
  });
  final double width;
  final int from, count;
  final Widget Function(BuildContext context, int at) card;

  static const tall = 228.0, space = 28.0;
  static const _screen = 1920.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final step = width + space;
      final most = math.max(0.0, count * step - space - box.maxWidth);
      return TweenAnimationBuilder<double>(
        tween: Tween(end: math.min(from * step, most)),
        duration: motion(context, 320),
        curve: Curves.easeOutCubic,
        builder: (context, gone, _) {
          final first = ((gone - _screen) / step).floor().clamp(0, count);
          final last = ((gone + _screen) / step).ceil().clamp(0, count);
          return Stack(
            clipBehavior: Clip.none,
            children: [
              for (var i = first; i < last; i++)
                Positioned(
                  key: ValueKey(i),
                  left: i * step - gone,
                  top: 0,
                  width: width,
                  height: tall,
                  child: card(context, i),
                ),
            ],
          );
        },
      );
    },
  );
}

class PauseChapterCard extends StatelessWidget {
  const PauseChapterCard(this.chapter, {required this.lit, super.key});
  final PauseChapter chapter;
  final bool lit;

  static const width = 404.0;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final number = chapter.number;
    final notes = [
      if (chapter.here) words.couchChapterNow,
      ?chapter.time,
    ].join(' · ');
    return PausePane(
      lit: lit,
      padding: const EdgeInsets.fromLTRB(30, 16, 28, 26),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: MediaQuery.withNoTextScaling(
                  child: text(
                    number == null ? '' : '$number',
                    66,
                    weight: FontWeight.w700,
                    tracking: -2,
                    height: 1.15,
                  ),
                ),
              ),
              if (chapter.read)
                WpGlyph(Icons.check, size: 34, color: Tones.of(context).ink),
            ],
          ),
          const Spacer(),
          FittedWords(
            chapter.name ??
                (number == null
                    ? words.libraryBookChapters
                    : words.libraryChapter(number)),
            29,
            weight: FontWeight.w600,
            height: 1.25,
            lines: 1,
            book: false,
          ),
          gap(4),
          text(notes, 24, color: white.withValues(alpha: .84), lines: 1),
        ],
      ),
    );
  }
}

class PausePane extends StatelessWidget {
  const PausePane({
    required this.lit,
    required this.padding,
    required this.child,
    super.key,
  });
  final bool lit;
  final EdgeInsets padding;
  final Widget child;

  static const _corner = 30.0, _grows = 16.0;

  @override
  Widget build(BuildContext context) => Standing(
    lit,
    child: LayoutBuilder(
      builder: (context, box) => Lifted(
        radius: _corner,
        by: math.min(1.06, 1 + _grows / box.maxWidth),
        tilt: .5,
        child: CouchGlass(
          radius: _corner,
          child: AnimatedContainer(
            duration: motion(context, 180),
            padding: padding,
            decoration: BoxDecoration(
              color: Colors.white.withValues(alpha: lit ? .22 : 0),
              borderRadius: BorderRadius.circular(_corner),
            ),
            child: child,
          ),
        ),
      ),
    ),
  );
}

class PausePersonCard extends StatelessWidget {
  const PausePersonCard(this.person, {required this.lit, super.key});
  final PausePerson person;
  final bool lit;

  static const width = 720.0;

  @override
  Widget build(BuildContext context) => PausePane(
    lit: lit,
    padding: const EdgeInsets.fromLTRB(32, 28, 32, 20),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 28,
      children: [
        _Initial(person.name),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                crossAxisAlignment: CrossAxisAlignment.baseline,
                textBaseline: TextBaseline.alphabetic,
                spacing: 16,
                children: [
                  Flexible(
                    child: text(
                      person.name,
                      34,
                      weight: FontWeight.w600,
                      tracking: -.5,
                      lines: 1,
                    ),
                  ),
                  if (person.earlier case final earlier?)
                    text(
                      earlier,
                      25,
                      color: white.withValues(alpha: .84),
                      lines: 1,
                    ),
                ],
              ),
              gap(6),
              Flexible(
                child: FittedWords(person.quote, 28, height: 1.24, lines: 3),
              ),
            ],
          ),
        ),
      ],
    ),
  );
}

class _Initial extends StatelessWidget {
  const _Initial(this.name);
  final String name;

  @override
  Widget build(BuildContext context) => Container(
    width: 104,
    height: 104,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: Colors.white.withValues(alpha: .16),
      border: Border.all(color: Colors.white.withValues(alpha: .2), width: 1.5),
    ),
    child: text(PersonName.initial(name), 42, weight: FontWeight.w600),
  );
}

class PauseToolCard extends StatelessWidget {
  const PauseToolCard(
    this.name, {
    required this.lit,
    this.icon,
    this.symbol,
    super.key,
  });
  final String name;
  final IconData? icon;
  final WpSymbol? symbol;
  final bool lit;

  static const width = 222.0;

  @override
  Widget build(BuildContext context) => PausePane(
    lit: lit,
    padding: const EdgeInsets.fromLTRB(24, 26, 16, 22),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (symbol case final own?)
          SymbolView(own, size: 44, color: Tones.of(context).ink)
        else
          WpGlyph(icon, size: 44, color: Tones.of(context).ink),
        gap(12),
        Expanded(
          child: Align(
            alignment: Alignment.bottomLeft,
            child: FittedWords(
              name,
              26,
              height: 1.16,
              lines: 3,
              book: false,
              weight: FontWeight.w600,
            ),
          ),
        ),
      ],
    ),
  );
}

class FittedWords extends StatelessWidget {
  const FittedWords(
    this.words,
    this.size, {
    required this.height,
    required this.lines,
    this.book = true,
    this.weight,
    super.key,
  });
  final String words;
  final double size, height;
  final int lines;
  final bool book;
  final FontWeight? weight;

  static const _least = 24.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final scaler = MediaQuery.textScalerOf(context);
      var points = scaler.scale(size);
      while (points > _least) {
        final painter = TextPainter(
          text: TextSpan(
            text: words,
            style: type(points, book: book, height: height, weight: weight),
          ),
          textDirection: TextDirection.ltr,
          maxLines: lines,
        )..layout(maxWidth: box.maxWidth);
        final fits =
            !painter.didExceedMaxLines && painter.height <= box.maxHeight;
        painter.dispose();
        if (fits) break;
        points -= 1;
      }
      return MediaQuery.withNoTextScaling(
        child: text(
          words,
          points,
          book: book,
          height: height,
          weight: weight,
          lines: lines,
        ),
      );
    },
  );
}
