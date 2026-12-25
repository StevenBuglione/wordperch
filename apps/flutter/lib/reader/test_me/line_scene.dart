import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/catch_up/runs_on.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/flight.dart';
import '../i18n/language.dart';
import 'names.dart';
import 'plan.dart';
import 'run.dart';
import 'verdict.dart';
import 'wheel.dart';
import 'words.dart';

class LineScene extends StatefulWidget {
  const LineScene(this.run, this.reading, {super.key});
  final TestRun run;
  final ScrollController reading;

  @override
  State<LineScene> createState() => _LineSceneState();
}

class _LineSceneState extends State<LineScene> with TickerProviderStateMixin {
  late final enter = AnimationController.unbounded(vsync: this);
  late final gone = _timed(420);
  late final fly = _timed(1250);
  late final around = _timed(1100);
  late final wheel = AnimationController.unbounded(
    vsync: this,
    value: ((widget.run.round.chapters.length - 1) / 2).roundToDouble(),
  );
  late final TestTurn turn = widget.run.turn;
  TestQuestion get question => turn.question;
  LinePlan? plan;
  LineFlight? flight;
  Rect passage = Rect.zero;
  double scrolled = 0, verdictTop = 0;
  bool _began = false;
  Size? _size;

  TestRun get run => widget.run;
  bool get still => MediaQuery.disableAnimationsOf(context);

  AnimationController _timed(int ms) => AnimationController(
    vsync: this,
    duration: Duration(milliseconds: ms),
  );

  @override
  void initState() {
    super.initState();
    run.addListener(_changed);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!_began) {
      _began = true;
      enter.spring(1, UiSpring.unfold, still: still);
    }
    _measure();
  }

  @override
  void dispose() {
    run.removeListener(_changed);
    for (final part in [enter, gone, fly, around, wheel]) {
      part.dispose();
    }
    flight?.dispose();
    super.dispose();
  }

  void _measure() {
    final words = TestWords(context.words);
    final size = MediaQuery.sizeOf(context);
    plan = LinePlan.of(
      context,
      size: size,
      ask: words.ask(question),
      line: words.line(question),
      names: question.kind == TestKind.voice ? question.choices.length : 0,
    );
    if (flight != null && size != _size) _lift();
    _size = size;
  }

  void _changed() {
    if (!mounted || turn.given == null || flight != null) return;
    unawaited(_reveal());
  }

  void _lift() {
    final plan = this.plan!, words = TestWords(context.words);
    final told = plan.told(
      words.verdict(turn),
      words.said(turn),
      question.from.words,
    );
    verdictTop = told.top;
    passage = told.passage;
    final right = question.kind == TestKind.voice
        ? question.choice(question.answer.first).text
        : null;
    final index = question.choices.indexWhere(
      (one) => one.id == question.answer.firstOrNull,
    );
    final nameSize = right == null ? 0.0 : plan.nameSize(right);
    LineFlight build(double scrolled) {
      final origin = passage.topLeft - Offset(0, scrolled);
      return LineFlight(
        passage: question.from.words,
        lit: question.lit,
        ink: Tones.of(context).ink,
        width: passage.width,
        scaler: plan.scaler,
        direction: Directionality.of(context),
        smallSize: plan.sizes.passage,
        ratio: MediaQuery.devicePixelRatioOf(context),
        line: words.line(question),
        lineSize: plan.lineSize,
        lineWidth: plan.lineArea.width,
        lineAt: plan.lineArea.topLeft - origin,
        name: right,
        nameSize: nameSize,
        nameAt: right == null
            ? Offset.zero
            : plan.nameAt(index, nameSize) - origin,
      );
    }

    flight?.dispose();
    var found = build(0);
    scrolled = _scrollFor(found);
    if (scrolled > 0) {
      found.dispose();
      found = build(scrolled);
    }
    flight = found;
  }

  double _scrollFor(LineFlight flight) {
    final spare = plan!.scaler.scale(plan!.sizes.passage) * 2.6;
    final hidden = flight.litBottom + spare - passage.height;
    return hidden <= 0 ? 0 : hidden.clamp(0, flight.litTop);
  }

  Future<void> _reveal() async {
    final pause = still ? Duration.zero : const Duration(milliseconds: 900);
    if (question.kind == TestKind.place && !turn.right) {
      final at = run.round.chapters.indexWhere(
        (one) => one.number == question.from.chapter,
      );
      wheel.spring(
        at.toDouble(),
        SpringDescription.withDurationAndBounce(duration: pause, bounce: .1),
        still: still,
      );
      await Future<void>.delayed(pause);
      if (!mounted) return;
    }
    setState(_lift);
    Haptics.press();
    if (still) {
      gone.value = fly.value = around.value = 1;
    } else {
      await gone.forward();
      if (!mounted) return;
      unawaited(fly.forward());
      await Future<void>.delayed(const Duration(milliseconds: 640));
      if (!mounted) return;
      Haptics.set();
      await around.forward();
    }
    if (mounted) run.settle(turn);
  }

  @override
  Widget build(BuildContext context) {
    final plan = this.plan!, words = TestWords(context.words);
    final ink = Tones.of(context).ink;
    return ListenableBuilder(
      listenable: Listenable.merge([enter, gone, fly]),
      builder: (context, _) {
        final here = enter.value.clamp(0.0, 1.0);
        return Stack(
          fit: StackFit.expand,
          children: [
            if (gone.value < 1 || question.kind == TestKind.voice)
              if (!turn.settled) _answers(plan),
            if (gone.value < 1)
              Positioned.fromRect(
                rect: plan.askArea,
                child: Opacity(
                  opacity: here * (1 - gone.value) * .84,
                  child: Semantics(
                    header: true,
                    child: Text(
                      words.ask(question),
                      textScaler: LinePlan.headingScale(context),
                      style: plan.askStyle(ink),
                    ),
                  ),
                ),
              ),
            if (flight == null)
              Positioned(
                left: plan.lineArea.left,
                top: plan.lineArea.top,
                width: plan.lineArea.width,
                child: Opacity(
                  opacity: here,
                  child: Transform.translate(
                    offset: Offset(0, 26 * (1 - enter.value)),
                    child: Text(
                      words.line(question),
                      style: LineFlight.large(plan.lineSize, ink),
                    ),
                  ),
                ),
              )
            else
              ..._answered(context, words),
          ],
        );
      },
    );
  }

  Widget _answers(LinePlan plan) => question.kind == TestKind.voice
      ? NamesAnswer(
          run,
          turn,
          plan,
          gone: gone.value,
          lifted: fly.value > .12,
          key: const ValueKey('names'),
        )
      : WheelAnswer(
          run,
          turn,
          plan,
          wheel,
          enter: enter,
          gone: gone,
          key: const ValueKey('wheel'),
        );

  List<Widget> _answered(BuildContext context, TestWords words) {
    final flight = this.flight!, plan = this.plan!;
    return [
      if (turn.settled)
        Positioned.fromRect(
          rect: passage,
          child: RunsOn(
            child: SingleChildScrollView(
              controller: widget.reading,
              child: _settled(context, flight, words),
            ),
          ),
        )
      else
        Positioned.fill(
          child: IgnorePointer(
            child: ExcludeSemantics(
              child: CustomPaint(
                painter: FlightPainter(
                  flight,
                  fly: fly,
                  around: around,
                  origin: passage.topLeft - Offset(0, scrolled),
                  window: passage,
                ),
              ),
            ),
          ),
        ),
      Positioned(
        left: plan.askArea.left,
        top: verdictTop,
        width: passage.width,
        child: Opacity(
          opacity: ((fly.value - .55) * 3).clamp(0, 1),
          child: Verdict(
            words.verdict(turn),
            also: words.said(turn),
            title: plan.verdictStyle(Tones.of(context).ink),
            note: plan.alsoStyle(Tones.of(context).ink),
          ),
        ),
      ),
    ];
  }

  Widget _settled(BuildContext context, LineFlight flight, TestWords words) {
    if (widget.reading.hasClients == false && scrolled > 0) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (widget.reading.hasClients) widget.reading.jumpTo(scrolled);
      });
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          label: flight.passage,
          child: CustomPaint(
            size: Size(flight.width, flight.height),
            painter: FlightPainter(flight),
          ),
        ),
        if (words.where(run.round, question.from) case final where?)
          Padding(
            padding: EdgeInsets.only(top: plan!.sizes.passage * .9),
            child: Text(where, style: whereStyle(context, plan!.sizes)),
          ),
      ],
    );
  }
}
