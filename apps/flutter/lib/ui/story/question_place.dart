import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'look.dart';
import 'question_page.dart';

class PlaceBody extends QuestionBody {
  const PlaceBody(super.at, {super.key});

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), book = at.widget.book;
    final mine = at.placedAt, gap = (mine ?? 0) - q.chapter;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          '“${q.lit}”',
          style: type(
            q.lit.length > 90
                ? 27
                : q.lit.length > 50
                ? 29
                : 34,
            book: true,
            optical: true,
            color: look.ink,
            height: 1.2,
            tracking: -.6,
          ),
        ),
        const SizedBox(height: 30),
        SizedBox(
          height: 26,
          child: Text(
            mine == null
                ? look.words.dragHere
                : settled && gap != 0
                ? look.words.far(gap.abs(), later: gap < 0)
                : _name(look, mine),
            textAlign: TextAlign.center,
            style: type(
              17,
              weight: FontWeight.w600,
              color: mine == null ? look.quiet : look.ink,
              tracking: -.25,
            ),
          ),
        ),
        const SizedBox(height: 8),
        _Shelf(
          book: book,
          mine: mine,
          answer: settled ? q.chapter : null,
          choose: settled ? null : (chapter) => at.put(['$chapter']),
        ),
      ],
    );
  }

  String _name(StoryLook look, int chapter) {
    final names = at.widget.book.names;
    final name = chapter <= names.length ? names[chapter - 1] : '';
    final words = look.words.chapter(chapter);
    return name.isEmpty ? words : '$words, $name';
  }
}

class _Shelf extends StatelessWidget {
  const _Shelf({
    required this.book,
    required this.mine,
    required this.answer,
    required this.choose,
  });
  final StoryBook book;
  final int? mine, answer;
  final ValueChanged<int>? choose;

  void _slide(double x, double width) {
    final (next, _) = book.placeAt(1, book.place, x / width);
    if (next == mine) return;
    Haptics.selection();
    choose?.call(next);
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final now = mine ?? (book.place + 1) ~/ 2;
    void step(int by) => choose?.call((now + by).clamp(1, book.place));
    return Semantics(
      slider: true,
      value: mine == null ? look.words.dragHere : look.words.chapter(mine!),
      increasedValue: choose == null
          ? null
          : look.words.chapter(math.min(now + 1, book.place)),
      decreasedValue: choose == null
          ? null
          : look.words.chapter(math.max(now - 1, 1)),
      onIncrease: choose == null ? null : () => step(1),
      onDecrease: choose == null ? null : () => step(-1),
      child: LayoutBuilder(
        builder: (context, box) => GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: choose == null
              ? null
              : (d) => _slide(d.localPosition.dx, box.maxWidth),
          onHorizontalDragUpdate: choose == null
              ? null
              : (d) => _slide(d.localPosition.dx, box.maxWidth),
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: answer == null ? 0 : 1),
            duration: motion(context, 420),
            curve: curve,
            builder: (context, told, _) => CustomPaint(
              size: Size(box.maxWidth, 112),
              painter: _Pages(book, mine, answer, told, look),
            ),
          ),
        ),
      ),
    );
  }
}

class _Pages extends CustomPainter {
  _Pages(this.book, this.mine, this.answer, this.told, this.look);
  final StoryBook book;
  final int? mine, answer;
  final double told;
  final StoryLook look;

  @override
  void paint(Canvas canvas, Size size) {
    final gap = book.place > 30 ? 1.5 : 3.0;
    var last = -40.0;
    for (var c = 1; c <= book.place; c++) {
      final a = book.along(1, book.place, c, 0) * size.width;
      final b = book.along(1, book.place, c, 1) * size.width - gap;
      final isMine = c == mine, isAnswer = c == answer;
      final lift = isAnswer
          ? 16 * told
          : isMine
          ? 16.0 * (answer == null ? 1 : 1 - told * .5)
          : 0.0;
      final color = isAnswer
          ? Color.lerp(look.faint, look.yes, told)!
          : isMine
          ? answer == null
                ? look.ink
                : Color.lerp(look.ink, look.no, told)!
          : look.faint;
      canvas.drawRRect(
        RRect.fromLTRBR(
          a,
          18 - lift,
          b,
          78,
          Radius.circular(math.min(5, (b - a) / 2)),
        ),
        Paint()..color = color,
      );
      final strong = isMine || isAnswer;
      if (strong || a - last >= 34 && !_near(c)) {
        _number(canvas, '$c', Offset((a + b) / 2, 96), strong ? color : null);
        last = a;
      }
    }
  }

  bool _near(int c) =>
      [mine, answer].whereType<int>().any(
        (strong) => strong != c && (strong - c).abs() < 3,
      ) &&
      book.place > 12;

  void _number(Canvas canvas, String words, Offset at, Color? color) {
    final text = TextPainter(
      text: TextSpan(
        text: words,
        style: type(
          13,
          weight: color == null ? FontWeight.w500 : FontWeight.w700,
          color: color ?? look.quiet,
          height: 1,
        ),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    text.paint(canvas, at - Offset(text.width / 2, text.height / 2));
    text.dispose();
  }

  @override
  bool shouldRepaint(_Pages old) =>
      old.mine != mine ||
      old.answer != answer ||
      old.told != told ||
      old.look != look;
}
