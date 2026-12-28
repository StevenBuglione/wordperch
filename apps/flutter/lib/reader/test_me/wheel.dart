import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/test_me.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/couch/keeper.dart';
import '../../ui/couch/press.dart';
import '../../ui/hand_speed.dart';
import '../../ui/haptics.dart';
import '../../ui/heard_focus.dart';
import '../../ui/test_me/flight.dart';
import '../../ui/test_me/stamp.dart';
import '../i18n/language.dart';
import 'plan.dart';
import 'run.dart';
import 'words.dart';

class WheelAnswer extends StatefulWidget {
  const WheelAnswer(
    this.run,
    this.turn,
    this.plan,
    this.wheel, {
    required this.enter,
    required this.gone,
    super.key,
  });
  final TestRun run;
  final TestTurn turn;
  final LinePlan plan;
  final AnimationController wheel;
  final Animation<double> enter, gone;

  @override
  State<WheelAnswer> createState() => _WheelAnswerState();
}

class _WheelAnswerState extends State<WheelAnswer> {
  final _node = FocusNode(debugLabel: 'Chapter');
  final _numerals = <int, TextStamp>{};
  (double, Color, double)? _drawn;
  int _aim = 0;

  List<NamedChapter> get chapters => widget.run.round.chapters;
  AnimationController get wheel => widget.wheel;
  int get _last => chapters.length - 1;
  int get _here => wheel.value.round().clamp(0, _last);
  bool get _open => widget.turn.given == null;

  @override
  void initState() {
    super.initState();
    _aim = _here;
    FocusKeeper.want(_node);
  }

  @override
  void dispose() {
    FocusKeeper.forget(_node);
    _node.dispose();
    _forget();
    super.dispose();
  }

  void _choose() {
    if (!_open) return;
    Haptics.press();
    widget.run.answer(TestAnswer.place(chapters[_here].number));
  }

  void _turn(int by) {
    if (!_open) return;
    final next = (_aim + by).clamp(0, _last);
    if (next == _aim) return;
    _aim = next;
    Haptics.selection();
    wheel.spring(
      next.toDouble(),
      UiSpring.slide,
      still: MediaQuery.disableAnimationsOf(context),
    );
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (OkKey.keys.contains(key)) {
      if (event is KeyDownEvent) _choose();
      return KeyEventResult.handled;
    }
    final by = switch (key) {
      LogicalKeyboardKey.arrowLeft => -1,
      LogicalKeyboardKey.arrowRight => 1,
      _ => 0,
    };
    if (by == 0) return KeyEventResult.ignored;
    if (event is! KeyUpEvent) _turn(by);
    return KeyEventResult.handled;
  }

  void _drag(DragUpdateDetails drag) {
    if (!_open) return;
    final was = _here;
    wheel.value = (wheel.value - drag.delta.dx / _pitch * 3.2).clamp(
      -.4,
      _last + .4,
    );
    _aim = _here;
    if (_here != was) Haptics.selection();
  }

  void _let(DragEndDetails drag) {
    if (!_open) return;
    final far = wheel.value - drag.velocity.pixelsPerSecond.dx / 900;
    _aim = far.round().clamp(0, _last);
    wheel.spring(
      _aim.toDouble(),
      UiSpring.slide,
      still: MediaQuery.disableAnimationsOf(context),
    );
  }

  double get _number {
    final long = '${chapters.last.number}'.length;
    final room = widget.plan.answers;
    final wide = widget.plan.sizes.number * (long > 2 ? .68 : 1);
    final whole = widget.plan.wide ? room.width / 2.4 : double.infinity;
    return math.min(wide, whole).clamp(80.0, room.height * .62);
  }

  double get _pitch => _number * (widget.plan.wide ? .92 : .85);

  @override
  Widget build(BuildContext context) {
    final plan = widget.plan, words = TestWords(context.words);
    final tall = plan.size.width <= plan.size.height;
    final area = tall
        ? Rect.fromLTRB(
            0,
            plan.answers.top,
            plan.size.width,
            plan.answers.bottom,
          )
        : plan.answers;
    String named(int index) => words.chapter(chapters[index])!;
    return Positioned.fromRect(
      rect: area,
      child: ListenableBuilder(
        listenable: Listenable.merge([wheel, widget.enter, widget.gone]),
        builder: (context, _) => Semantics(
          slider: true,
          enabled: _open,
          value: named(_here),
          increasedValue: named((_here + 1).clamp(0, _last)),
          decreasedValue: named((_here - 1).clamp(0, _last)),
          onIncrease: () => _turn(1),
          onDecrease: () => _turn(-1),
          onTap: _choose,

          child: HeardFocus(
            child: Focus(
              focusNode: _node,
              autofocus: true,
              onKeyEvent: _key,
              child: HandDetector(
                behavior: HitTestBehavior.opaque,
                onTap: _choose,
                onHorizontalDragUpdate: _drag,
                onHorizontalDragEnd: _let,
                child: _numbers(context, area.size, words),
              ),
            ),
          ),
        ),
      ),
    );
  }

  double _faint(double off) {
    if (off < 1) return .2 + .8 * (1 - off) * (1 - off);
    return widget.plan.wide ? .2 * (1 - (off - 1) / .5) : .2;
  }

  ({int index, double middle, double alpha, double scale}) _at(
    int index,
    double shown,
  ) {
    final off = index - wheel.value;
    final near = (1 - off.abs()).clamp(0.0, 1.0);
    return (
      index: index,
      middle: off * _pitch,
      alpha: (_faint(off.abs()) * shown).clamp(0.0, 1.0),
      scale: .62 + .38 * near + .4 * widget.gone.value,
    );
  }

  Widget _numbers(BuildContext context, Size size, TestWords words) {
    final ink = Tones.of(context).ink;
    _draw(_number, ink, MediaQuery.devicePixelRatioOf(context));
    final here = widget.enter.value.clamp(0.0, 1.0);
    final away = widget.gone.value;
    final couch = televisionOf(context);
    final from = (wheel.value.floor() - 1).clamp(0, _last);
    final to = (wheel.value.ceil() + 1).clamp(0, _last);
    final how = couch ? context.words.testMeTurn : context.words.testMeSlide;
    final dial = Stack(
      fit: StackFit.expand,
      children: [
        CustomPaint(
          painter: _Numerals([
            for (var i = from; i <= to; i++) _at(i, here * (1 - away)),
          ], _numeral),
        ),
        Positioned(
          left: size.width * .1,
          right: size.width * .1,
          top: _number * 1.12,
          child: Opacity(
            opacity: here * (1 - away),
            child: Text(
              words.titled(chapters[_here]) ?? how,
              maxLines: 3,
              textScaler: LinePlan.headingScale(context),
              overflow: TextOverflow.ellipsis,
              textAlign: TextAlign.center,
              style: type(
                widget.plan.sizes.also,
                weight: FontWeight.w600,
                color: ink.withValues(alpha: .84),
                tracking: -.3,
              ),
            ),
          ),
        ),
      ],
    );
    if (widget.plan.wide) return dial;
    return ShaderMask(
      blendMode: BlendMode.dstIn,
      shaderCallback: (area) => const LinearGradient(
        colors: [
          Color(0x00000000),
          Color(0xff000000),
          Color(0xff000000),
          Color(0x00000000),
        ],
        stops: [0, .07, .93, 1],
      ).createShader(area),
      child: dial,
    );
  }

  void _draw(double size, Color ink, double ratio) {
    if (_drawn != (size, ink, ratio)) _forget();
    _drawn = (size, ink, ratio);
    _numerals.removeWhere((index, numeral) {
      final far = (index - wheel.value).abs() > 4;
      if (far) numeral.dispose();
      return far;
    });
  }

  void _forget() {
    for (final numeral in _numerals.values) {
      numeral.dispose();
    }
    _numerals.clear();
  }

  TextStamp _numeral(int index) => _numerals.putIfAbsent(index, () {
    final (size, ink, ratio) = _drawn!;
    final words = TextPainter(
      text: TextSpan(
        text: '${chapters[index].number}',
        style: LineFlight.nameStyle(
          size,
          ink,
        ).copyWith(letterSpacing: size * -.015, height: 1),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    final stamp = TextStamp(words, ratio);
    words.dispose();
    return stamp;
  });
}

class _Numerals extends CustomPainter {
  _Numerals(this.shown, this.numeral);
  final List<({int index, double middle, double alpha, double scale})> shown;
  final TextStamp Function(int index) numeral;

  @override
  void paint(Canvas canvas, Size size) {
    for (final (:index, :middle, :alpha, :scale) in shown) {
      final stamp = numeral(index);
      stamp.paint(
        canvas,
        Offset(
          size.width / 2 + middle - stamp.size.width * scale / 2,
          stamp.size.height * (1 - scale) / 2,
        ),
        scale: scale,
        alpha: alpha,
      );
    }
  }

  @override
  bool shouldRepaint(_Numerals old) => true;
}
