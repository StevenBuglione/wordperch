import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/spring.dart';
import '../../haptics.dart';
import 'copy.dart';
import 'look.dart';
import 'springs.dart';

class ChapterSlider extends StatefulWidget {
  const ChapterSlider({
    required this.first,
    required this.last,
    required this.chapter,
    required this.turn,
    required this.look,
    required this.copy,
    super.key,
  });
  final int first, last, chapter;
  final ValueChanged<int> turn;
  final NotebookLook look;
  final NotebookCopy copy;

  @override
  State<ChapterSlider> createState() => _ChapterSliderState();
}

class _ChapterSliderState extends State<ChapterSlider>
    with SingleTickerProviderStateMixin {
  late final clock = SpringClock(this);
  late final Spring place = clock.add(_share(widget.chapter), pace: 20);
  late final Spring held = clock.add(0, pace: 18);
  bool dragging = false, focused = false;
  double wide = 1;

  double _share(int chapter) =>
      (chapter - widget.first) / (widget.last - widget.first);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    clock.still = MediaQuery.disableAnimationsOf(context);
  }

  @override
  void didUpdateWidget(ChapterSlider old) {
    super.didUpdateWidget(old);
    if (dragging) return;
    place.goal = _share(widget.chapter);
    clock.wake();
  }

  @override
  void dispose() {
    clock.dispose();
    super.dispose();
  }

  void _go(int chapter) {
    final next = chapter.clamp(widget.first, widget.last);
    if (next == widget.chapter) return;
    Haptics.selection();
    widget.turn(next);
  }

  void _follow(double x) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    const inset = _SliderPainter.thumb;
    final along = ((x - inset) / (wide - inset * 2)).clamp(0.0, 1.0);
    final share = rtl ? 1 - along : along;
    place.rest(share);
    clock.wake();
    _go(widget.first + (share * (widget.last - widget.first)).round());
  }

  void _hold({required bool on}) {
    dragging = on;
    held.goal = on ? 1 : 0;
    if (!on) place.goal = _share(widget.chapter);
    clock.wake();
  }

  KeyEventResult _key(FocusNode node, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final ahead = rtl ? -1 : 1;
    final next = switch (event.logicalKey) {
      LogicalKeyboardKey.arrowRight => widget.chapter + ahead,
      LogicalKeyboardKey.arrowLeft => widget.chapter - ahead,
      LogicalKeyboardKey.home => widget.first,
      LogicalKeyboardKey.end => widget.last,
      _ => null,
    };
    if (next == null) return KeyEventResult.ignored;
    _go(next);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final look = widget.look, copy = widget.copy;
    final large = MediaQuery.textScalerOf(context).scale(15) > 23;
    final style = look.strong.copyWith(
      fontSize: 15,
      fontFeatures: const [FontFeature.tabularFigures()],
    );
    final label = ExcludeSemantics(
      child: Stack(
        children: [
          Visibility.maintain(
            visible: false,
            child: Text(copy.chapter(widget.last), style: style, maxLines: 1),
          ),
          Text(copy.chapter(widget.chapter), style: style, maxLines: 1),
        ],
      ),
    );
    final up = (widget.chapter + 1).clamp(widget.first, widget.last);
    final down = (widget.chapter - 1).clamp(widget.first, widget.last);
    final track = Semantics(
      slider: true,
      label: copy.chapterSlider,
      value: copy.chapter(widget.chapter),
      increasedValue: copy.chapter(up),
      decreasedValue: copy.chapter(down),
      onIncrease: () => _go(widget.chapter + 1),
      onDecrease: () => _go(widget.chapter - 1),
      child: Focus(
        onKeyEvent: _key,
        onFocusChange: (on) => setState(() => focused = on),
        child: LayoutBuilder(
          builder: (context, box) {
            wide = box.maxWidth;
            return GestureDetector(
              behavior: HitTestBehavior.opaque,
              excludeFromSemantics: true,
              onTapDown: (e) => _hold(on: true),
              onTapUp: (e) {
                _follow(e.localPosition.dx);
                _hold(on: false);
              },
              onTapCancel: () {
                if (!dragging) _hold(on: false);
              },
              onHorizontalDragStart: (e) {
                _hold(on: true);
                _follow(e.localPosition.dx);
              },
              onHorizontalDragUpdate: (e) => _follow(e.localPosition.dx),
              onHorizontalDragEnd: (_) => _hold(on: false),
              onHorizontalDragCancel: () => _hold(on: false),
              child: RepaintBoundary(
                child: CustomPaint(
                  size: Size(box.maxWidth, 48),
                  painter: _SliderPainter(
                    place,
                    held,
                    look,
                    clock,
                    focused: focused,
                    rtl: Directionality.of(context) == TextDirection.rtl,
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
    if (large) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [label, track],
      );
    }
    return Row(
      children: [
        label,
        const SizedBox(width: 12),
        Expanded(child: track),
      ],
    );
  }
}

class _SliderPainter extends CustomPainter {
  _SliderPainter(
    this.place,
    this.held,
    this.look,
    SpringClock clock, {
    required this.focused,
    required this.rtl,
  }) : super(repaint: clock);
  final Spring place, held;
  final NotebookLook look;
  final bool focused, rtl;

  static const thumb = 14.0;

  @override
  void paint(Canvas canvas, Size size) {
    if (rtl) {
      canvas
        ..translate(size.width, 0)
        ..scale(-1, 1);
    }
    final middle = size.height / 2;
    final at = thumb + (size.width - thumb * 2) * place.value;
    final rail = RRect.fromLTRBR(
      0,
      middle - 3,
      size.width,
      middle + 3,
      const Radius.circular(3),
    );
    canvas
      ..drawRRect(rail, Paint()..color = look.ink.withValues(alpha: .15))
      ..drawRRect(
        RRect.fromLTRBR(
          0,
          middle - 3,
          at,
          middle + 3,
          const Radius.circular(3),
        ),
        Paint()
          ..shader = LinearGradient(
            colors: [look.second, look.hot],
          ).createShader(Rect.fromLTRB(0, 0, at < 1 ? 1 : at, size.height)),
      );
    final center = Offset(at, middle);
    final radius = thumb + 1.5 * held.value;
    canvas
      ..drawCircle(
        center,
        radius + 15,
        Paint()
          ..shader = RadialGradient(
            colors: [
              look.hot.withValues(alpha: .55 + .25 * held.value),
              look.hot.withValues(alpha: 0),
            ],
            stops: const [.45, 1],
          ).createShader(Rect.fromCircle(center: center, radius: radius + 15)),
      )
      ..drawCircle(
        center.translate(0, 1.5),
        radius + .8,
        Paint()..color = const Color(0x2e000000),
      )
      ..drawCircle(center, radius, Paint()..color = Colors.white);
    if (!focused) return;
    canvas.drawCircle(
      center,
      radius + 4,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..color = look.ink,
    );
  }

  @override
  bool shouldRepaint(_SliderPainter old) =>
      old.look != look || old.focused != focused || old.rtl != rtl;
}
