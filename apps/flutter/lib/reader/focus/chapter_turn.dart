import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../domain/book_line.dart';
import '../../domain/focus_turn.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import '../reading_time.dart';
import 'book_line_view.dart';
import 'sweep_button.dart';
import 'turn_stage.dart';

class ChapterTurn extends StatefulWidget {
  const ChapterTurn(
    this.r, {
    required this.ink,
    required this.child,
    this.far = false,
    super.key,
  });
  final ReadingSession r;
  final bool far;
  final Color ink;
  final Widget child;

  @override
  State<ChapterTurn> createState() => _ChapterTurnState();
}

class _ChapterTurnState extends State<ChapterTurn>
    with TickerProviderStateMixin, WidgetsBindingObserver {
  late final arrive = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2050),
  );
  late final sweep = AnimationController(
    vsync: this,
    duration: FocusTurn.patience,
  );
  late final hold = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 420),
  );
  late final depart = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 820),
  );
  late final word = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 260),
    value: 1,
  );
  FocusTurn? turn;
  BookLine? line;
  bool held = false, leaving = false;
  double pull = 0;

  TurnStage get stage => widget.r.turns;
  bool get still => MediaQuery.disableAnimationsOf(context);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    stage.addListener(changed);
    sweep.addStatusListener((status) {
      if (status == AnimationStatus.completed && !held) unawaited(go());
    });
  }

  @override
  void didUpdateWidget(ChapterTurn old) {
    super.didUpdateWidget(old);
    if (old.r != widget.r) {
      old.r.turns
        ..removeListener(changed)
        ..go = null
        ..hold = null;
      stage.addListener(changed);
      changed();
    }
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    stage
      ..removeListener(changed)
      ..go = null
      ..hold = null;
    arrive.dispose();
    sweep.dispose();
    hold.dispose();
    depart.dispose();
    word.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) wait();
  }

  void changed() {
    final next = stage.turn;
    if (next == turn) {
      if (widget.far && mounted) setState(() {});
      return;
    }
    setState(() {
      turn = next;
      line = next == null ? null : BookLine(next.lengths);
      held = false;
      leaving = false;
    });
    stage
      ..go = next == null ? null : proceed
      ..hold = next == null ? null : wait;
    sweep.value = 0;
    hold.value = 0;
    depart.value = 0;
    if (next == null) {
      arrive.value = 0;
      word.duration = motion(context, 260);
      unawaited(word.forward(from: 0));
      return;
    }
    unawaited(present(next));
  }

  Future<void> present(FocusTurn next) async {
    arrive.duration = still
        ? const Duration(milliseconds: 220)
        : const Duration(milliseconds: 2050);
    final calm =
        next.waits ||
        next.ending ||
        !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    await arrive.forward(from: 0).orCancel.catchError((Object _) {});
    if (!mounted || turn != next || leaving) return;
    if (calm || held) {
      wait(quiet: true);
    } else {
      unawaited(sweep.forward());
    }
  }

  void proceed() {
    Haptics.set();
    unawaited(go());
  }

  void wait({bool quiet = false}) {
    if (turn == null || leaving || held) return;
    if (!quiet) Haptics.press();
    setState(() => held = true);
    stage.wait();
    sweep.stop();
    unawaited(sweep.animateTo(1, duration: motion(context, 380), curve: curve));
    hold.duration = motion(context, 420);
    unawaited(hold.forward());
  }

  Future<void> go() async {
    final acts = stage.acts, now = turn;
    if (now == null || acts == null || leaving) return;
    if (now.ending) return choose(TurnChoice.proceed);
    setState(() => leaving = true);
    sweep.stop();
    unawaited(sweep.animateTo(1, duration: motion(context, 160), curve: curve));
    stage.darken(dark: true);
    depart.duration = motion(context, 820);
    final exit = depart.forward().orCancel.catchError((Object _) {});
    final ready = await acts.advance();
    if (!mounted || turn != now) return;
    if (!ready) {
      setState(() => leaving = false);
      stage.darken(dark: false);
      await depart.reverse();
      if (mounted) wait(quiet: true);
      return;
    }
    await exit;
    if (mounted && turn == now) acts.begin();
  }

  void choose(TurnChoice choice) {
    if (leaving) return;
    stage.acts?.leave(choice);
  }

  double part(double from, double to, [Curve shape = Curves.easeOutCubic]) =>
      Interval(from, to, curve: shape).transform(arrive.value);

  double exit(double from, double to, [Curve shape = Curves.easeInCubic]) =>
      Interval(from, to, curve: shape).transform(depart.value);

  Widget settle(double arrived, double left, Widget child, {double rise = 16}) {
    final shown = arrived * (1 - left);
    if (shown <= 0) return Opacity(opacity: 0, child: child);
    final haze = still || widget.far ? 0.0 : (1 - arrived) * 9 + left * 7;
    final moved = Transform.translate(
      offset: Offset(0, still ? 0 : (1 - arrived) * rise),
      child: Transform.scale(
        scale: still ? 1 : 1 + left * .05,
        child: Opacity(opacity: shown, child: child),
      ),
    );
    return ImageFiltered(
      enabled: haze > .05,
      imageFilter: ui.ImageFilter.blur(
        sigmaX: haze,
        sigmaY: haze,
        tileMode: TileMode.decal,
      ),
      child: moved,
    );
  }

  @override
  Widget build(BuildContext context) {
    final turn = this.turn;
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedBuilder(
          animation: Listenable.merge([arrive, word]),
          child: widget.child,
          builder: (context, child) {
            final gone = turn == null
                ? 0.0
                : part(.08, .30, Curves.easeInOutCubic);
            final shown = turn == null ? curve.transform(word.value) : 1 - gone;
            return IgnorePointer(
              ignoring: turn != null,
              child: ExcludeSemantics(
                excluding: turn != null,
                child: Opacity(
                  opacity: shown,
                  child: Transform.scale(
                    scale: still
                        ? 1
                        : turn == null
                        ? .97 + .03 * shown
                        : 1 - .05 * gone,
                    child: child,
                  ),
                ),
              ),
            );
          },
        ),
        if (turn != null)
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTap: wait,
            onVerticalDragStart: (_) => pull = 0,
            onVerticalDragUpdate: (e) => pull += e.delta.dy,
            onVerticalDragEnd: (_) {
              if (pull < -48) {
                proceed();
              } else if (pull > 48) {
                held ? choose(TurnChoice.stay) : wait();
              }
            },
            child: AnimatedBuilder(
              animation: Listenable.merge([arrive, hold, depart]),
              builder: (context, _) => _scene(context, turn),
            ),
          ),
      ],
    );
  }

  Widget _scene(BuildContext context, FocusTurn turn) => LayoutBuilder(
    builder: (context, box) {
      final short = box.maxHeight < 510;
      final side = box.maxWidth < 660 ? 24.0 : 48.0;
      final width = math.min(box.maxWidth - 2 * side, 420.0);
      final open = Curves.easeInOutCubic.transform(hold.value);
      final lift = short ? 0.0 : 68.0 * open;
      final controls = short ? 8.0 : 16.0;
      final lineRest = controls + SweepButton.height + lift + 34;
      final wide =
          part(.12, .56, const Cubic(.5, 0, .1, 1)) *
          (1 - exit(.08, 1, const Cubic(.6, 0, .15, 1)));
      final rising = part(.12, .56, const Cubic(.5, 0, .1, 1));
      final falling = exit(.08, 1, const Cubic(.6, 0, .15, 1));
      final climb = rising * (1 - falling);
      final entering = depart.value > 0 && !turn.ending;
      final lineSide = 22 + (side - 22) * climb;
      return Stack(
        children: [
          Positioned(
            left: side,
            right: side,
            top: short ? 20 : 72,
            bottom: lineRest + 40,
            child: Align(
              alignment: Alignment(0, short ? 0 : .12),
              child: _title(turn, short: short),
            ),
          ),
          Positioned(
            left: lineSide,
            right: lineSide,
            bottom: 1 + (lineRest - 1) * climb,
            height: 12,
            child: RepaintBoundary(
              child: CustomPaint(
                painter: BookLinePainter(
                  line!,
                  section: entering ? turn.section : _finished(turn),
                  read: entering ? 0 : 1,
                  wide: still && !entering ? 1 : wide,
                  ink: widget.ink,
                  coming: turn.ending ? -1 : turn.section,
                  next: part(.62, .92) * (1 - falling),
                ),
              ),
            ),
          ),
          Positioned(
            left: (box.maxWidth - width) / 2,
            width: width,
            bottom: controls,
            child: _controls(turn, width, lift, open, short: short),
          ),
        ],
      );
    },
  );

  int _finished(FocusTurn turn) =>
      turn.ending ? turn.section : math.max(turn.section - 1, 0);

  Widget _title(FocusTurn turn, {required bool short}) {
    final words = turn.title.trim().split(RegExp(r'\s+'));
    final longest = words.fold(0, (n, word) => math.max(n, word.length));
    final size = short
        ? 34.0
        : turn.title.length > 46 || longest > 13
        ? 34.0
        : turn.title.length > 26
        ? 40.0
        : 48.0;
    final quiet = widget.ink.withValues(alpha: .66);
    final minutes = turn.minutes;
    final label = turn.label;
    final heading = [
      ?label,
      turn.title,
      if (minutes != null) spelledTime(context.words, minutes),
    ].join(', ');
    return Semantics(
      header: true,
      liveRegion: true,
      label: heading,
      excludeSemantics: true,
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.5,
        child: FittedBox(
          fit: BoxFit.scaleDown,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 372),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (label != null) ...[
                  settle(
                    part(.40, .62),
                    exit(0, .40),
                    text(
                      label,
                      17,
                      weight: FontWeight.w600,
                      tracking: -.2,
                      color: quiet,
                      lines: 1,
                    ),
                  ),
                  gap(10),
                ],
                Wrap(
                  alignment: WrapAlignment.center,
                  spacing: size * .24,
                  children: [
                    for (final (i, word) in words.indexed)
                      settle(
                        part(
                          math.min(.46 + i * .045, .64),
                          math.min(.72 + i * .045, .92),
                        ),
                        exit(.04, .48),
                        rise: 22,
                        text(
                          word,
                          size,
                          book: true,
                          weight: FontWeight.w500,
                          tracking: -.6,
                          height: 1.1,
                          color: widget.ink,
                          lines: 1,
                        ),
                      ),
                  ],
                ),
                if (minutes != null) ...[
                  gap(14),
                  settle(
                    part(.66, .90),
                    exit(0, .36),
                    text(
                      spelledTime(context.words, minutes),
                      17,
                      tracking: -.2,
                      color: quiet,
                      lines: 1,
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  bool _pointed(TurnChoice choice) => !widget.far || stage.pointed == choice;

  Widget _option(Widget child, {required bool lit}) => lit
      ? DecoratedBox(
          decoration: const ShapeDecoration(
            shape: StadiumBorder(),
            color: Colors.white,
          ),
          child: child,
        )
      : GlassSurface(overArtwork: true, child: child);

  Widget _controls(
    FocusTurn turn,
    double width,
    double lift,
    double open, {
    required bool short,
  }) {
    final w = context.words;
    final shown = part(.62, .90) * (1 - exit(0, .30));
    final ready = arrive.value > .8 && !leaving;
    const circle = SweepButton.height;
    final extra = circle * (1 - open), space = 10 * (1 - open);
    final options = [
      if (turn.canLookBack) (w.readerChapterLookBack, TurnChoice.review),
      (w.commonDone, TurnChoice.close),
    ];
    final asked = turn.ending || turn.waits;
    final row = SizedBox(
      width: width,
      height: circle,
      child: Row(
        children: [
          Expanded(
            child: SweepButton(
              turn.ending ? w.focusTurnFinish : w.readerChapterContinue,
              sweep: _pointed(TurnChoice.proceed)
                  ? sweep
                  : const AlwaysStoppedAnimation(0),
              glyph: !turn.ending,
              run: proceed,
            ),
          ),
          if (open < 1 && !asked)
            Padding(
              padding: EdgeInsetsDirectional.only(start: space),
              child: SizedBox(
                width: extra,
                height: circle,
                child: FadedGlass(
                  1 - 2 * open,
                  child: OverflowBox(
                    minWidth: circle,
                    maxWidth: circle,
                    child: Press(
                      w.focusTurnWait,
                      wait,
                      GlassSurface(
                        overArtwork: true,
                        child: SizedBox.square(
                          dimension: circle,
                          child: Center(
                            child: CustomPaint(
                              size: const Size(17, 19),
                              painter: HoldGlyph(widget.ink),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
    return IgnorePointer(
      ignoring: !ready,
      child: ExcludeSemantics(
        excluding: !ready,
        child: FadedGlass(
          shown,
          child: Transform.translate(
            offset: Offset(0, still ? 0 : (1 - shown) * 26),
            child: SizedBox(
              height: circle + lift,
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  if (open > 0 && !short)
                    Positioned(
                      left: 0,
                      right: 0,
                      bottom: 0,
                      height: 54,
                      child: IgnorePointer(
                        ignoring: open < .8,
                        child: FadedGlass(
                          (open - .35) / .65,
                          child: Row(
                            spacing: 10,
                            children: [
                              for (final (label, choice) in options)
                                Expanded(
                                  child: Press(
                                    label,
                                    () => choose(choice),
                                    _option(
                                      lit: widget.far && _pointed(choice),
                                      SizedBox(
                                        height: 54,
                                        child: Center(
                                          child: text(
                                            label,
                                            17,
                                            weight: FontWeight.w600,
                                            tracking: -.25,
                                            lines: 1,
                                            color:
                                                widget.far && _pointed(choice)
                                                ? Colors.black
                                                : widget.ink,
                                          ),
                                        ),
                                      ),
                                    ),
                                    grow: false,
                                  ),
                                ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  Positioned(left: 0, right: 0, bottom: lift, child: row),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
