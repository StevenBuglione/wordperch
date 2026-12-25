import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';

typedef PauseChapter = ({
  int? number,
  String? name,
  String? time,
  bool here,
  bool read,
});

typedef PausePerson = ({String name, String line, String? quote});

class PauseStrip extends StatelessWidget {
  const PauseStrip({
    required this.width,
    required this.from,
    required this.children,
    super.key,
  });
  final double width;
  final int from;
  final List<Widget> children;

  static const tall = 226.0, _space = 28.0;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(end: from.toDouble()),
    duration: motion(context, 320),
    curve: Curves.easeOutCubic,
    builder: (context, at, child) => Transform.translate(
      offset: Offset(-at * (width + _space), 0),
      child: child,
    ),
    child: SizedBox(
      height: tall,
      child: OverflowBox(
        maxWidth: double.infinity,
        alignment: Alignment.centerLeft,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: _space,
          children: [
            for (final one in children)
              SizedBox(width: width, height: tall, child: one),
          ],
        ),
      ),
    ),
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
    return _Pane(
      lit: lit,
      padding: const EdgeInsets.fromLTRB(30, 16, 28, 26),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: text(
                  number == null ? '' : '$number',
                  66,
                  weight: FontWeight.w700,
                  tracking: -2,
                  height: 1.15,
                ),
              ),
              if (chapter.read)
                WpGlyph(Icons.check, size: 34, color: Tones.of(context).ink),
            ],
          ),
          const Spacer(),
          text(
            chapter.name ??
                (number == null
                    ? words.libraryBookChapters
                    : words.libraryChapter(number)),
            29,
            weight: FontWeight.w600,
            tracking: -.3,
            lines: 1,
          ),
          gap(4),
          text(notes, 24, color: white.withValues(alpha: .84), lines: 1),
        ],
      ),
    );
  }
}

class _Pane extends StatelessWidget {
  const _Pane({required this.lit, required this.padding, required this.child});
  final bool lit;
  final EdgeInsets padding;
  final Widget child;

  static const _corner = 30.0;

  @override
  Widget build(BuildContext context) => Standing(
    lit,
    child: Lifted(
      radius: _corner,
      by: 1.06,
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
  );
}

class PausePersonCard extends StatelessWidget {
  const PausePersonCard(this.person, {required this.lit, super.key});
  final PausePerson person;
  final bool lit;

  static const width = 620.0;

  @override
  Widget build(BuildContext context) => _Pane(
    lit: lit,
    padding: const EdgeInsets.fromLTRB(32, 0, 36, 0),
    child: Row(
      spacing: 30,
      children: [
        _Initial(person.name),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              gap(36),
              text(
                person.name,
                34,
                weight: FontWeight.w600,
                tracking: -.5,
                lines: 1,
              ),
              gap(2),
              text(
                person.line,
                24,
                color: white.withValues(alpha: .84),
                lines: 1,
              ),
              if (person.quote case final quote?) ...[
                gap(10),
                text(quote, 28, book: true, height: 1.24, lines: 2),
              ],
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
    width: 120,
    height: 120,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      shape: BoxShape.circle,
      color: Colors.white.withValues(alpha: .16),
      border: Border.all(color: Colors.white.withValues(alpha: .2), width: 1.5),
    ),
    child: text(name.characters.first, 46, weight: FontWeight.w600),
  );
}
