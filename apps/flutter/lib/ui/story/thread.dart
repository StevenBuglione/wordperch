import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'look.dart';

enum DotKind { moment, stayed, again }

typedef ThreadDot = ({int chapter, double at, DotKind kind, String label});

class StoryThread extends StatelessWidget {
  const StoryThread({
    required this.book,
    required this.dots,
    this.from,
    this.at,
    this.choose,
    this.numbers = false,
    super.key,
  });
  final StoryBook book;
  final List<ThreadDot> dots;
  final int? from;
  final int? at;
  final ValueChanged<int>? choose;
  final bool numbers;

  int get first => from ?? book.since;

  int _nearest(double along) {
    var best = 0, gap = 9.0;
    for (final (i, dot) in dots.indexed) {
      final d = (book.along(first, book.place, dot.chapter, dot.at) - along)
          .abs();
      if (d < gap) (best, gap) = (i, d);
    }
    return best;
  }

  void _slide(double x, double width) {
    if (choose == null || dots.isEmpty) return;
    final next = _nearest(((x - _edge) / (width - _edge * 2)).clamp(0, 1));
    if (next == at) return;
    Haptics.selection();
    choose!(next);
  }

  (int, String)? _spoken(int next) =>
      choose == null || next < 0 || next >= dots.length
      ? null
      : (next, dots[next].label);

  static const _edge = 9.0;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final now = at == null || dots.isEmpty
        ? null
        : dots[at!.clamp(0, dots.length - 1)];
    final target = now == null
        ? 1.0
        : book.along(first, book.place, now.chapter, now.at);
    final after = _spoken((at ?? dots.length) + 1);
    final before = _spoken((at ?? dots.length) - 1);
    return Semantics(
      container: true,
      slider: choose != null,
      label: look.words.chapters(first, book.place),
      value: now == null ? look.words.here : now.label,
      increasedValue: after?.$2,
      decreasedValue: before?.$2,
      onIncrease: after == null ? null : () => choose!(after.$1),
      onDecrease: before == null ? null : () => choose!(before.$1),
      child: LayoutBuilder(
        builder: (context, box) => GestureDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragUpdate: choose == null
              ? null
              : (d) => _slide(d.localPosition.dx, box.maxWidth),
          onTapUp: choose == null || !numbers
              ? null
              : (d) => _slide(d.localPosition.dx, box.maxWidth),
          child: TweenAnimationBuilder<double>(
            tween: Tween(end: target),
            duration: motion(context, 320),
            curve: curve,
            builder: (context, place, _) => CustomPaint(
              size: Size(box.maxWidth, numbers ? 58 : 44),
              painter: _Thread(
                book: book,
                from: first,
                dots: dots,
                at: at,
                place: place,
                look: look,
                numbers: numbers,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Thread extends CustomPainter {
  _Thread({
    required this.book,
    required this.from,
    required this.dots,
    required this.at,
    required this.place,
    required this.look,
    required this.numbers,
  });
  final StoryBook book;
  final int from;
  final List<ThreadDot> dots;
  final int? at;
  final double place;
  final StoryLook look;
  final bool numbers;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.saveLayer(Offset.zero & size, Paint());
    const edge = StoryThread._edge;
    final y = numbers ? 22.0 : size.height / 2;
    final wide = size.width - edge * 2;
    double x(int chapter, double at) =>
        edge + wide * book.along(from, book.place, chapter, at);
    final here = x(book.place, book.within);
    final many = book.place - from > 26;
    var lastLabel = -40.0;
    for (var c = from; c <= book.place; c++) {
      final a = x(c, 0), b = x(c, 1) - (many || c == book.place ? 0 : 3);
      void piece(double start, double end, Color color) {
        if (end - start < .5) return;
        canvas.drawRRect(
          RRect.fromLTRBR(start, y - 2, end, y + 2, const Radius.circular(2)),
          Paint()..color = color,
        );
      }

      piece(a, math.min(b, here), look.quiet.withValues(alpha: .5));
      piece(math.max(a, here), b, look.faint.withValues(alpha: .13));
      final middle = (a + b) / 2;
      if (numbers && middle - lastLabel >= 21) {
        _number(canvas, '$c', Offset(middle, y + 23), c);
        lastLabel = middle;
      }
    }
    final spots = _spread([for (final d in dots) x(d.chapter, d.at)], here);
    for (final (i, dot) in dots.indexed) {
      _dot(canvas, Offset(spots[i], y), dot.kind, i == at);
    }
    canvas
      ..drawCircle(Offset(here, y), 8, _clear)
      ..drawCircle(Offset(here, y), 5.5, Paint()..color = look.here);
    if (at != null && at! < spots.length) {
      final drift = spots[at!] - x(dots[at!].chapter, dots[at!].at);
      _ring(canvas, Offset(edge + wide * place + drift, y));
    }
    canvas.restore();
  }

  static final _clear = Paint()..blendMode = BlendMode.clear;

  static List<double> _spread(List<double> from, double here) {
    final order = [for (var i = 0; i < from.length; i++) i]
      ..sort((a, b) => from[a].compareTo(from[b]));
    final spots = [...from];
    var most = here;
    for (final i in order.reversed) {
      spots[i] = math.min(spots[i], most - 14);
      most = spots[i];
    }
    var least = 0.0;
    for (final i in order) {
      spots[i] = math.max(spots[i], least);
      least = spots[i] + 12;
    }
    return spots;
  }

  void _dot(Canvas canvas, Offset at, DotKind kind, bool now) {
    final color = switch (kind) {
      DotKind.moment => look.ink,
      DotKind.stayed => look.yes,
      DotKind.again => look.no,
    };
    canvas.drawCircle(at, 6.5, _clear);
    if (kind == DotKind.again) {
      canvas.drawCircle(
        at,
        4.5,
        Paint()
          ..color = color
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.4,
      );
    } else {
      canvas.drawCircle(at, now ? 5 : 4.5, Paint()..color = color);
    }
  }

  void _ring(Canvas canvas, Offset at) => canvas.drawCircle(
    at,
    11,
    Paint()
      ..color = look.ink
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2,
  );

  void _number(Canvas canvas, String words, Offset at, int chapter) {
    final now = this.at != null && dots[this.at!].chapter == chapter;
    final text = TextPainter(
      text: TextSpan(
        text: words,
        style: type(
          12,
          weight: now ? FontWeight.w700 : FontWeight.w500,
          color: now ? look.ink : look.quiet,
          height: 1,
        ),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    text.paint(canvas, at - Offset(text.width / 2, text.height / 2));
    text.dispose();
  }

  @override
  bool shouldRepaint(_Thread old) =>
      old.place != place ||
      old.at != at ||
      old.look != look ||
      old.dots != dots ||
      old.book != book;
}

class SeenBars extends StatelessWidget {
  const SeenBars(this.seen, this.book, {super.key});
  final List<double> seen;
  final StoryBook book;

  @override
  Widget build(BuildContext context) => CustomPaint(
    size: const Size(double.infinity, 34),
    painter: _Bars(seen, book.place, StoryLook.of(context)),
  );
}

class _Bars extends CustomPainter {
  _Bars(this.seen, this.place, this.look);
  final List<double> seen;
  final int place;
  final StoryLook look;

  @override
  void paint(Canvas canvas, Size size) {
    final slots = place + 1;
    final step = size.width / slots;
    final wide = math.min(step * .55, 9.0);
    final most = seen.fold(1.0, math.max);
    for (var i = 0; i < place; i++) {
      final much = i < seen.length ? seen[i] / most : 0.0;
      final tall = much <= 0 ? 3.0 : 6 + (size.height - 6) * much;
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(
            step * i + (step - wide) / 2,
            size.height - tall,
            wide,
            tall,
          ),
          Radius.circular(wide / 2),
        ),
        Paint()
          ..color = much <= 0 ? look.faint : look.ink.withValues(alpha: .8),
      );
    }
    canvas.drawCircle(
      Offset(size.width - step / 2, size.height - 4),
      4,
      Paint()..color = look.here,
    );
  }

  @override
  bool shouldRepaint(_Bars old) => old.seen != seen || old.look != look;
}
