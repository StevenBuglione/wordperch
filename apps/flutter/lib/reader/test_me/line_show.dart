import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_look.dart';
import 'line_flight.dart';
import 'line_ground.dart';
import 'props.dart';
import 'questions.dart';

class LineShow extends StatefulWidget {
  const LineShow(this.look, this.round, {this.first = 0, super.key});
  final BookLook look;
  final TestRound round;
  final int first;
  @override
  State<LineShow> createState() => _LineShowState();
}

class _LineShowState extends State<LineShow> with TickerProviderStateMixin {
  late int step = widget.first.clamp(0, 1);
  late final enter = AnimationController.unbounded(vsync: this);
  late final fly = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1250),
  );
  late final around = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  late final wheel = AnimationController.unbounded(vsync: this, value: 12);
  late final gone = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 420),
  );
  int? over, given;
  bool answered = false;
  LineFlight? flight;

  TestQuestion get q => widget.round.questions[step];
  bool get still => MediaQuery.disableAnimationsOf(context);
  int get furthest => widget.look.chapterAt(widget.look.place - .0001);
  int get chapter => wheel.value.round().clamp(1, furthest);

  @override
  void initState() {
    super.initState();
    wheel.value = (furthest / 2).ceilToDouble();
    enter.spring(1, UiSpring.unfold, still: false);
  }

  @override
  void dispose() {
    for (final c in [enter, fly, around, wheel, gone]) {
      c.dispose();
    }
    flight?.dispose();
    super.dispose();
  }

  double _namesTop(Size size) =>
      size.height * .9 - q.choices.length * _row - 24;
  double get _row => 68.0 * MediaQuery.textScalerOf(context).scale(1);

  void _hover(Offset at, Size size) {
    if (given != null) return;
    final i = ((at.dy - _namesTop(size)) / _row).floor();
    final next = i < 0 || i >= q.choices.length ? null : i;
    if (next == over) return;
    if (next != null) Haptics.selection();
    setState(() => over = next);
  }

  Future<void> _reveal(int choice, {required bool right}) async {
    final size = MediaQuery.sizeOf(context);
    final scaler = MediaQuery.textScalerOf(context);
    final index = q.choices.indexWhere((c) => c.id == q.answer);
    setState(() {
      given = choice;
      over = null;
      flight = LineFlight(
        line: q.line,
        passage: q.passage,
        lit: q.lit.first,
        width: size.width - 56,
        largeAt: const Offset(28, 168),
        smallAt: const Offset(28, 236),
        scaler: scaler,
        ink: Tones.of(context).ink,
        speaker: q.kind == TestKind.voice ? q.choices[index].text : null,
        speakerAt: Offset(28, _namesTop(size) + index * _row + 10),
        speakerSize: 44,
      );
    });
    Haptics.press();
    if (still) {
      gone.value = fly.value = around.value = 1;
    } else {
      await gone.forward();
      if (!mounted) return;
      if (!right) {
        await Future<void>.delayed(const Duration(milliseconds: 260));
        if (!mounted) return;
      }
      unawaited(fly.forward());
      await Future<void>.delayed(const Duration(milliseconds: 640));
      if (!mounted) return;
      Haptics.set();
      await around.forward();
    }
    if (mounted) setState(() => answered = true);
  }

  Future<void> _place() async {
    if (given != null) return;
    final chosen = chapter, right = chosen == q.chapter;
    if (!right) {
      setState(() => given = chosen);
      Haptics.press();
      wheel.spring(
        q.chapter.toDouble(),
        SpringDescription.withDurationAndBounce(
          duration: const Duration(milliseconds: 900),
          bounce: .1,
        ),
        still: still,
      );
      await Future<void>.delayed(const Duration(milliseconds: 1000));
      if (!mounted) return;
    }
    await _reveal(chosen, right: right);
  }

  void _next() {
    for (final c in [fly, around, gone]) {
      c.value = 0;
    }
    enter.value = 0;
    enter.spring(1, UiSpring.unfold, still: still);
    setState(() {
      flight?.dispose();
      flight = null;
      given = null;
      answered = false;
      step = (step + 1) % 2;
    });
  }

  Widget _names(Size size, Color ink) {
    final right = q.choices.indexWhere((c) => c.id == q.answer);
    return Positioned(
      left: 0,
      right: 0,
      top: _namesTop(size),
      height: _row * q.choices.length,
      child: Listener(
        onPointerDown: (d) => _hover(d.position, size),
        onPointerMove: (d) => _hover(d.position, size),
        onPointerUp: (_) {
          if (over case final i? when given == null) {
            unawaited(_reveal(i, right: i == right));
          }
        },
        behavior: HitTestBehavior.opaque,
        child: Column(
          children: [
            for (final (i, c) in q.choices.indexed)
              Semantics(
                button: true,
                label: c.text,
                excludeSemantics: true,
                onTap: () => unawaited(_reveal(i, right: i == right)),
                child: SizedBox(
                  height: _row,
                  width: double.infinity,
                  child: _name(c.text, i, right, ink),
                ),
              ),
          ],
        ),
      ),
    );
  }

  Widget _name(String name, int i, int right, Color ink) {
    final lit = over == i;
    final shy = over != null && !lit;
    final leaving = given != null;
    final alpha = leaving
        ? (i == right
              ? (fly.value > .12 ? 0.0 : .5 + .5 * gone.value)
              : i == given
              ? 1 - gone.value
              : .5 * (1 - gone.value))
        : lit
        ? 1.0
        : shy
        ? .28
        : .62;
    return Padding(
      padding: const EdgeInsets.only(left: 28, right: 28, top: 10),
      child: AnimatedScale(
        scale: lit ? 1.09 : 1,
        alignment: Alignment.centerLeft,
        duration: motion(context, 260),
        curve: curve,
        child: AnimatedOpacity(
          opacity: alpha.clamp(0, 1),
          duration: leaving ? Duration.zero : motion(context, 180),
          child: Align(
            alignment: Alignment.topLeft,
            child: FittedBox(
              fit: BoxFit.scaleDown,
              alignment: Alignment.topLeft,
              child: Text(
                name,
                maxLines: 1,
                style: type(
                  44,
                  weight: FontWeight.w700,
                  color: ink,
                  tracking: -1.4,
                  height: 1.1,
                  optical: true,
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _wheel(Size size, Color ink) {
    const pitch = 236.0;
    return Positioned(
      left: 0,
      right: 0,
      top: size.height * .43,
      bottom: 0,
      child: Semantics(
        slider: true,
        label: 'Chapter',
        value: 'Chapter $chapter',
        increasedValue: 'Chapter ${math.min(chapter + 1, furthest)}',
        decreasedValue: 'Chapter ${math.max(chapter - 1, 1)}',
        onIncrease: () => wheel.value = math.min(chapter + 1, furthest) * 1.0,
        onDecrease: () => wheel.value = math.max(chapter - 1, 1) * 1.0,
        onTap: () => unawaited(_place()),
        excludeSemantics: true,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => unawaited(_place()),
          onHorizontalDragUpdate: (d) {
            if (given != null) return;
            final was = chapter;
            final next = wheel.value - d.delta.dx / 74;
            wheel.value = next.clamp(.6, furthest + .4);
            if (chapter != was) Haptics.selection();
          },
          onHorizontalDragEnd: (d) {
            if (given != null) return;
            final far = wheel.value - d.velocity.pixelsPerSecond.dx / 900;
            wheel.spring(
              far.round().clamp(1, furthest).toDouble(),
              UiSpring.slide,
              still: still,
            );
          },
          child: ListenableBuilder(
            listenable: Listenable.merge([wheel, gone]),
            builder: (context, _) => Stack(
              clipBehavior: Clip.none,
              children: [
                for (var n = wheel.value.floor() - 1; n <= wheel.value + 2; n++)
                  if (n >= 1 && n <= furthest)
                    () {
                      final off = n - wheel.value;
                      final near = (1 - off.abs()).clamp(0.0, 1.0);
                      return Positioned(
                        left: size.width / 2 + off * pitch - 200,
                        width: 400,
                        top: 30,
                        child: Opacity(
                          opacity:
                              ((.14 + .86 * near * near) *
                                      (1 - gone.value) *
                                      enter.value)
                                  .clamp(0, 1),
                          child: Transform.scale(
                            scale: .62 + .38 * near + .5 * gone.value,
                            child: Text(
                              '$n',
                              textAlign: TextAlign.center,
                              textScaler: TextScaler.noScaling,
                              style: type(
                                256,
                                weight: FontWeight.w700,
                                color: ink,
                                tracking: -18,
                                height: 1,
                                optical: true,
                              ),
                            ),
                          ),
                        ),
                      );
                    }(),
                Positioned(
                  left: 40,
                  right: 40,
                  top: 292,
                  child: Opacity(
                    opacity: (enter.value * (1 - gone.value)).clamp(0, 1),
                    child: Text(
                      widget.round.name(chapter).isEmpty
                          ? 'Slide to the chapter, then tap it'
                          : widget.round.name(chapter),
                      textAlign: TextAlign.center,
                      style: type(
                        17,
                        weight: FontWeight.w600,
                        color: ink.withValues(alpha: .8),
                        tracking: -.3,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final top = MediaQuery.paddingOf(context).top;
    final ink = Tones.of(context).ink;
    return ListenableBuilder(
      listenable: Listenable.merge([enter, gone, fly]),
      builder: (context, _) {
        final e = enter.value.clamp(0.0, 1.0);
        final right = q.kind == TestKind.voice
            ? given != null && q.choices[given!].id == q.answer
            : given == q.chapter;
        final said = switch (q.kind) {
          _ when given == null || right => '',
          TestKind.voice => 'You said ${q.choices[given!].text}.',
          _ => 'You said Chapter $given.',
        };
        return Stack(
          fit: StackFit.expand,
          children: [
            LivingGround(widget.look),
            if (q.kind == TestKind.voice)
              _names(size, ink)
            else
              _wheel(size, ink),
            Positioned(
              left: 28,
              right: 28,
              top: 126,
              child: Opacity(
                opacity: e * (1 - gone.value) * .8,
                child: Text(
                  q.ask,
                  style: type(
                    20,
                    weight: FontWeight.w600,
                    color: ink,
                    tracking: -.45,
                  ),
                ),
              ),
            ),
            if (flight == null)
              Positioned(
                left: 28,
                right: 28,
                top: 168,
                child: Opacity(
                  opacity: e,
                  child: Transform.translate(
                    offset: Offset(0, 26 * (1 - enter.value)),
                    child: Text(
                      q.line,
                      style: type(
                        LineFlight.largeSize(q.line),
                        book: true,
                        color: ink,
                        height: 1.1,
                        tracking: -1,
                        optical: true,
                      ),
                    ),
                  ),
                ),
              )
            else ...[
              Positioned.fill(
                child: Semantics(
                  label: q.passage,
                  child: IgnorePointer(
                    child: CustomPaint(
                      painter: FlightPainter(flight!, fly, around),
                    ),
                  ),
                ),
              ),
              Positioned(
                left: 28,
                right: 28,
                top: 122,
                child: Opacity(
                  opacity: ((fly.value - .55) * 3).clamp(0, 1),
                  child: Verdict(right: right, also: said),
                ),
              ),
            ],
            Positioned(left: 20, top: top + 6, child: StageClose(() {})),
            if (answered) ...[
              Positioned(
                left: 28,
                top: 236 + flight!.height + 18,
                child: Text(
                  'Chapter ${q.chapter}',
                  style: type(
                    15,
                    weight: FontWeight.w500,
                    color: ink.withValues(alpha: .7),
                    tracking: -.2,
                  ),
                ),
              ),
              Positioned(
                left: 0,
                right: 0,
                bottom: 44,
                child: Center(child: StageButton('Next', _next, strong: true)),
              ),
            ],
          ],
        );
      },
    );
  }
}
