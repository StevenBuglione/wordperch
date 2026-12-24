import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/page_numbers.dart';
import '../domain/scrub_line.dart';
import '../kit.dart';
import '../ui/faded_glass.dart';
import '../ui/haptics.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class PageScrubber extends StatefulWidget {
  const PageScrubber(this.r, {super.key});
  final ReadingSession r;

  @override
  State<PageScrubber> createState() => _PageScrubberState();
}

class _PageScrubberState extends State<PageScrubber>
    with TickerProviderStateMixin {
  static const _length = 280.0, _reach = 44.0, _edge = 15.0;
  static final _spring = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 320),
    bounce: .12,
  );
  late final _open = AnimationController.unbounded(vsync: this);
  late final _grip = AnimationController.unbounded(vsync: this);
  double _held = 0;
  int? _page, _going;
  Timer? _rest;

  ReadingSession get r => widget.r;

  @override
  void initState() {
    super.initState();
    r.numbered.asked.addListener(_ask);
  }

  @override
  void didUpdateWidget(PageScrubber old) {
    super.didUpdateWidget(old);
    if (old.r == widget.r) return;
    old.r.numbered.asked.removeListener(_ask);
    r.numbered.asked.addListener(_ask);
  }

  void _ask() {
    _grow(1);
    _rest?.cancel();
    _rest = Timer(const Duration(milliseconds: 2400), () {
      if (_page == null) _grow(0);
    });
  }

  void _run(AnimationController motion, double to) {
    if (MediaQuery.disableAnimationsOf(context)) {
      motion.value = to;
    } else {
      unawaited(
        motion.animateWith(
          SpringSimulation(_spring, motion.value, to, motion.velocity),
        ),
      );
    }
  }

  void _grow(double to) => _run(_open, to);

  ScrubLine _line(PageNumbers numbers, double length) => ScrubLine(
    length: length,
    pages: numbers.total,
    chapters: [
      for (var i = 0; i < numbers.lengths.length; i++) numbers.firstOf(i),
    ],
  );

  void _take(ScrubLine line, double at) {
    final here = line.centerOf(_going ?? r.numbered.number ?? 1);
    _rest?.cancel();
    Haptics.press();
    _grip.value = here;
    _held = (at - here).abs() <= 28 ? at - here : 0;
    setState(() => _page = _going ?? r.numbered.number);
    _grow(1);
    if (_held == 0 && at != here) _move(line, at, eased: true);
  }

  void _move(ScrubLine line, double at, {bool eased = false}) {
    final before = _page;
    if (before == null) return;
    final center = (at - _held).clamp(
      line.grip / 2,
      line.length - line.grip / 2,
    );
    final next = line.pageAt(center);
    if (eased) {
      _run(_grip, center);
    } else {
      _grip.value = center;
    }
    if (next == before) return;
    if (next == 1 || next == line.pages) {
      Haptics.limit();
    } else if (line.chapterOf(next) != line.chapterOf(before)) {
      Haptics.selection();
    }
    setState(() => _page = next);
  }

  Future<void> _leave({required bool chosen}) async {
    final page = _page;
    if (page == null) return;
    final go = chosen && page != r.numbered.number;
    setState(() {
      _page = null;
      _going = go ? page : null;
    });
    _grow(0);
    if (!go) return;
    try {
      await r.numbered.open(page);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => _going = null);
    }
  }

  void _step(int by) {
    final pages = r.numbered, number = pages.number;
    if (number == null) return;
    unawaited(
      pages.open(number + by).catchError((Object e) {
        if (mounted) toast(context, humanError(e));
      }),
    );
  }

  @override
  void dispose() {
    _rest?.cancel();
    r.numbered.asked.removeListener(_ask);
    _open.dispose();
    _grip.dispose();
    super.dispose();
  }

  String _chapterTitle(ReaderStrings words, int section) {
    final href = r.edition.chapters[section];
    final facts = r.sections.where((s) => s['href'] == href).firstOrNull;
    final title = (facts?['title'] as String?)?.trim() ?? '';
    if (title.isNotEmpty) return title;
    final number = r.chapter(href);
    return number == null ? '' : words.libraryChapter(number);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.numbered,
    builder: (context, _) {
      final numbers = r.numbered.numbers, number = r.numbered.number;
      if (numbers == null || number == null || numbers.total < 2) {
        return const SizedBox.shrink();
      }
      return LayoutBuilder(
        builder: (context, box) {
          final length = math.min(_length, box.maxHeight * .5);
          final line = _line(numbers, length);
          final top = (box.maxHeight - length) / 2;
          return Stack(
            fit: StackFit.expand,
            children: [
              if (_page case final page?)
                _label(context, numbers, line, top, page, box.maxWidth),
              Positioned(
                right: 0,
                width: _reach,
                top: top - 22,
                height: length + 44,
                child: _touch(context, numbers, line, number),
              ),
            ],
          );
        },
      );
    },
  );

  Widget _touch(
    BuildContext context,
    PageNumbers numbers,
    ScrubLine line,
    int number,
  ) {
    final words = context.words, ink = Tones.of(context).ink;
    String spoken(int page) =>
        words.readerPagePlace(page.clamp(1, numbers.total), numbers.shownTotal);
    return Semantics(
      container: true,
      slider: true,
      label: words.readerPageScrubber,
      value: spoken(number),
      increasedValue: spoken(number + 1),
      decreasedValue: spoken(number - 1),
      onIncrease: () => _step(1),
      onDecrease: () => _step(-1),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        excludeFromSemantics: true,
        onVerticalDragDown: (e) => _take(line, e.localPosition.dy - 22),
        onVerticalDragUpdate: (e) => _move(line, e.localPosition.dy - 22),
        onVerticalDragEnd: (_) => unawaited(_leave(chosen: true)),
        onVerticalDragCancel: () => unawaited(_leave(chosen: false)),
        child: BesideGlass(
          CustomPaint(
            painter: _ScrubPaint(
              line,
              line.ticks(),
              ink: ink,
              open: _open,
              grip: _grip,
              rest: _page == null ? line.centerOf(_going ?? number) : null,
              edge: _edge,
              inset: 22,
            ),
            child: const SizedBox.expand(),
          ),
        ),
      ),
    );
  }

  Widget _label(
    BuildContext context,
    PageNumbers numbers,
    ScrubLine line,
    double top,
    int page,
    double width,
  ) {
    final words = context.words, tone = Tones.of(context);
    final title = _chapterTitle(words, numbers.at(page).section);
    return AnimatedBuilder(
      animation: _grip,
      builder: (context, child) => Positioned(
        right: _reach,
        width: math.min(230, width - _reach - 40),
        top: top + _grip.value - 40,
        height: 80,
        child: child!,
      ),
      child: ExcludeSemantics(
        child: IgnorePointer(
          child: Align(
            alignment: Alignment.centerRight,
            child: GlassSurface(
              radius: 18,
              heavy: true,
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 14,
                  vertical: 8,
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    if (title.isNotEmpty)
                      text(
                        title,
                        15,
                        weight: FontWeight.w600,
                        color: tone.ink,
                        lines: 1,
                      ),
                    text(
                      words.readerPageNumber(page),
                      13,
                      color: GlassSurface.quiet(context, tone.phoneHint),
                      lines: 1,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _ScrubPaint extends CustomPainter {
  _ScrubPaint(
    this.line,
    this.ticks, {
    required this.ink,
    required this.open,
    required this.grip,
    required this.rest,
    required this.edge,
    required this.inset,
  }) : super(repaint: Listenable.merge([open, grip]));
  final ScrubLine line;
  final List<double> ticks;
  final Color ink;
  final Animation<double> open, grip;
  final double? rest;
  final double edge, inset;

  @override
  void paint(Canvas canvas, Size size) {
    final grown = open.value;
    final center = Offset(size.width - edge - 3 * grown, inset);
    final width = 5 + 7 * grown, held = rest ?? grip.value;
    final tall = line.grip + 10 * grown, wide = 6.5 + 9.5 * grown;
    RRect bar(double from, double to, double across) => RRect.fromRectAndRadius(
      Rect.fromLTRB(
        center.dx - across / 2,
        center.dy + from,
        center.dx + across / 2,
        center.dy + to,
      ),
      Radius.circular(across / 2),
    );
    final paint = Paint();
    canvas.drawRRect(
      bar(0, line.length, width),
      paint..color = ink.withValues(alpha: .1 + .06 * grown.clamp(0, 1)),
    );
    for (final at in ticks) {
      final away = (at - held).abs() - tall / 2;
      if (away < 1.5) continue;
      final near = (1 - away / 42).clamp(0.0, 1.0);
      final alpha = .1 + .34 * near + .24 * (1 - near) * grown.clamp(0, 1);
      canvas.drawRect(
        Rect.fromCenter(
          center: center + Offset(0, at),
          width: width,
          height: 1.5,
        ),
        paint..color = ink.withValues(alpha: alpha),
      );
    }
    canvas.drawRRect(
      bar(held - tall / 2, held + tall / 2, wide),
      paint..color = ink.withValues(alpha: .86),
    );
  }

  @override
  bool shouldRepaint(_ScrubPaint old) =>
      old.rest != rest ||
      old.ink != ink ||
      old.line.pages != line.pages ||
      old.line.length != line.length ||
      old.ticks.length != ticks.length;
}
