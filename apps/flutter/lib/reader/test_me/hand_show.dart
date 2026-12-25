import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_look.dart';
import 'line_ground.dart';
import 'props.dart';
import 'questions.dart';

class HandShow extends StatefulWidget {
  const HandShow(this.look, this.round, {this.first = 0, super.key});
  final BookLook look;
  final TestRound round;
  final int first;
  @override
  State<HandShow> createState() => _HandShowState();
}

class _HandShowState extends State<HandShow> with TickerProviderStateMixin {
  late int step = widget.first.clamp(0, 1);
  late final enter = AnimationController.unbounded(vsync: this);
  late final rise = AnimationController.unbounded(vsync: this);
  late final flip = AnimationController.unbounded(vsync: this);
  late final wrong = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 620),
  );
  late final row = AnimationController.unbounded(vsync: this);
  late final lit = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  int? held, given;
  Offset pulled = Offset.zero;
  bool played = false, answered = false;

  static final _toss = SpringDescription.withDurationAndBounce(
    duration: const Duration(milliseconds: 680),
    bounce: .22,
  );

  TestQuestion get q => widget.round.questions[step];
  bool get voice => q.kind == TestKind.voice;
  bool get still => MediaQuery.disableAnimationsOf(context);
  int get furthest => widget.look.chapterAt(widget.look.place - .0001);
  int get chapter => row.value.round().clamp(1, furthest);
  int get answer =>
      voice ? q.choices.indexWhere((c) => c.id == q.answer) : q.chapter;

  @override
  void initState() {
    super.initState();
    row.value = (furthest / 2).ceilToDouble();
    enter.spring(1, _toss, still: false);
  }

  @override
  void dispose() {
    for (final c in [enter, rise, flip, wrong, row, lit]) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _play(int i) async {
    if (given != null) return;
    setState(() => given = i);
    Haptics.press();
    if (i != answer) {
      if (voice) {
        if (!still) await wrong.forward();
      } else {
        row.spring(
          answer.toDouble(),
          SpringDescription.withDurationAndBounce(
            duration: const Duration(milliseconds: 900),
            bounce: .1,
          ),
          still: still,
        );
        if (!still) {
          await Future<void>.delayed(const Duration(milliseconds: 950));
        }
      }
      if (!mounted) return;
    }
    Haptics.open();
    setState(() => played = true);
    rise.spring(1, _toss, still: still);
    flip.spring(
      1,
      SpringDescription.withDurationAndBounce(
        duration: const Duration(milliseconds: 820),
        bounce: .12,
      ),
      still: still,
    );
    if (still) {
      lit.value = 1;
    } else {
      await Future<void>.delayed(const Duration(milliseconds: 520));
      if (!mounted) return;
      unawaited(lit.forward());
    }
    Haptics.set();
    setState(() => answered = true);
  }

  void _next() {
    for (final c in [rise, flip, wrong, lit, enter]) {
      c.value = 0;
    }
    enter.spring(1, _toss, still: still);
    setState(() {
      given = held = null;
      played = answered = false;
      pulled = Offset.zero;
      step = (step + 1) % 2;
    });
  }

  Widget _face(String words, int shade, {bool number = false}) {
    final hue = widget.look.hue;
    final color = hue
        .withHue((hue.hue + const [-10.0, 4.0, 16.0][shade % 3]) % 360)
        .withSaturation((hue.saturation * .9 + .08).clamp(0, .5))
        .withLightness(const [.27, .35, .22][shade % 3])
        .toColor();
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(26),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [
            Color.lerp(color, Colors.white, .2)!,
            color,
            Color.lerp(color, Colors.black, .28)!,
          ],
          stops: const [0, .4, 1],
        ),
        border: Border.all(color: const Color(0x2effffff)),
        boxShadow: const [
          BoxShadow(
            color: Color(0x66000000),
            blurRadius: 30,
            offset: Offset(0, 14),
          ),
        ],
      ),
      child: Padding(
        padding: EdgeInsets.all(number ? 22 : 15),
        child: Align(
          alignment: number ? Alignment.center : Alignment.topLeft,
          child: FittedBox(
            fit: BoxFit.scaleDown,
            alignment: number ? Alignment.center : Alignment.topLeft,
            child: Text(
              number ? words : words.replaceFirst(' ', '\n'),
              style: type(
                number ? 132 : 22,
                weight: FontWeight.w700,
                color: Colors.white,
                tracking: number ? -8 : -.6,
                height: 1.05,
                optical: true,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _back() => DecoratedBox(
    decoration: BoxDecoration(
      color: PaperColors.of(context).page,
      borderRadius: BorderRadius.circular(26),
      boxShadow: const [
        BoxShadow(
          color: Color(0x73000000),
          blurRadius: 40,
          offset: Offset(0, 20),
        ),
      ],
    ),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(26, 26, 24, 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (voice)
            Padding(
              padding: const EdgeInsets.only(bottom: 14),
              child: Text(
                q.choices[answer].text,
                style: type(
                  28,
                  weight: FontWeight.w700,
                  color: paperInk,
                  tracking: -.8,
                ),
              ),
            ),
          Expanded(
            child: SingleChildScrollView(
              child: LitPassage(
                q.passage,
                lit: q.lit,
                shown: lit.value,
                size: 20,
              ),
            ),
          ),
          const SizedBox(height: 10),
          Text(
            'Chapter ${q.chapter}',
            style: type(
              15,
              weight: FontWeight.w500,
              color: paperInk.withValues(alpha: .68),
            ),
          ),
        ],
      ),
    ),
  );

  Widget _turning(Widget face, Size size) {
    final t = flip.value;
    final angle = math.pi * t;
    final behind = angle > math.pi / 2;
    return Transform(
      alignment: Alignment.center,
      transform: Matrix4.identity()
        ..setEntry(3, 2, -1 / 1100)
        ..rotateY(angle)
        ..rotateZ(.05 * math.sin(math.pi * t.clamp(0, 1))),
      child: behind
          ? Transform.flip(flipX: true, child: _back())
          : FittedBox(
              fit: BoxFit.fill,
              child: SizedBox(
                width: voice ? 164 : 210,
                height: voice ? 250 : 292,
                child: face,
              ),
            ),
    );
  }

  Widget _card(int i, Size size) {
    final count = q.choices.length;
    final off = i - (count - 1) / 2;
    final mine = held == i, chosen = played && i == answer;
    final away = played && !chosen;
    final drop = given == i && i != answer
        ? Curves.easeIn.transform(wrong.value)
        : 0.0;
    final shake = given == i && i != answer
        ? math.sin(wrong.value * math.pi * 5) * 10 * (1 - wrong.value)
        : 0.0;
    final spread = enter.value.clamp(0.0, 1.3);
    final angle = off * .13 * spread * (chosen ? 1 - rise.value : 1);
    final rest = Offset(
      size.width / 2 + off * 112 * spread,
      size.height * .74 + off.abs() * 12 + 420 * (1 - spread.clamp(0, 1)),
    );
    final centre = Offset(size.width / 2, size.height * .555);
    final at = chosen
        ? Offset.lerp(rest, centre, rise.value)!
        : rest +
              (mine ? pulled : Offset.zero) +
              Offset(
                shake,
                away || drop > 0 ? 520 * (away ? rise.value : drop) : 0,
              );
    final wide = chosen ? 164 + (size.width - 48 - 164) * rise.value : 164.0;
    final high = chosen ? 250 + (size.height * .58 - 250) * rise.value : 250.0;
    final tilt = mine ? pulled.dx / 700 : 0.0;
    return Positioned(
      key: ValueKey(i),
      left: at.dx - wide / 2,
      top: at.dy - high / 2 - (mine ? 14 : 0),
      width: wide,
      height: high,
      child: Transform.rotate(
        angle: mine ? angle * .5 + tilt : angle,
        child: Semantics(
          button: true,
          label: q.choices[i].text,
          excludeSemantics: !chosen,
          onTap: () => unawaited(_play(i)),
          child: GestureDetector(
            onTap: () => unawaited(_play(i)),
            onPanStart: (_) {
              if (given == null) {
                Haptics.selection();
                setState(() => held = i);
              }
            },
            onPanUpdate: (d) => setState(() => pulled += d.delta),
            onPanEnd: (d) {
              final thrown =
                  pulled.dy < -90 || d.velocity.pixelsPerSecond.dy < -700;
              setState(() {
                held = null;
                pulled = Offset.zero;
              });
              if (thrown) unawaited(_play(i));
            },
            child: chosen
                ? _turning(_face(q.choices[i].text, i), size)
                : _face(q.choices[i].text, i),
          ),
        ),
      ),
    );
  }

  Widget _chapters(Size size) => Positioned.fill(
    top: size.height * .4,
    child: Semantics(
      slider: true,
      label: 'Chapter',
      value: 'Chapter $chapter',
      increasedValue: 'Chapter ${math.min(chapter + 1, furthest)}',
      decreasedValue: 'Chapter ${math.max(chapter - 1, 1)}',
      onIncrease: () => row.value = math.min(chapter + 1, furthest) * 1.0,
      onDecrease: () => row.value = math.max(chapter - 1, 1) * 1.0,
      onTap: () => unawaited(_play(chapter)),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => unawaited(_play(chapter)),
        onHorizontalDragUpdate: (d) {
          if (given != null) return;
          final was = chapter;
          row.value = (row.value - d.delta.dx / 82).clamp(.6, furthest + .4);
          if (was != chapter) Haptics.selection();
        },
        onHorizontalDragEnd: (d) {
          if (given != null) return;
          final far = row.value - d.velocity.pixelsPerSecond.dx / 900;
          row.spring(
            far.round().clamp(1, furthest).toDouble(),
            UiSpring.slide,
            still: still,
          );
        },
      ),
    ),
  );

  List<Widget> _deck(Size size) {
    final near = <int>[
      for (var n = row.value.floor() - 3; n <= row.value + 4; n++)
        if (n >= 1 && n <= furthest) n,
    ]..sort((a, b) => (b - row.value).abs().compareTo((a - row.value).abs()));
    return [
      for (final n in near)
        () {
          final off = n - row.value;
          final side = off.clamp(-1.0, 1.0);
          final chosen = played && n == answer;
          final away = played && !chosen ? rise.value : 0.0;
          final x =
              size.width / 2 +
              side * 128 +
              (off - side) * 46 +
              off.sign * 260 * away;
          final centre = Offset(size.width / 2, size.height * .555);
          final rest = Offset(x, size.height * .66 + 420 * (1 - enter.value));
          final at = chosen ? Offset.lerp(rest, centre, rise.value)! : rest;
          final wide = chosen
              ? 210 + (size.width - 48 - 210) * rise.value
              : 210.0;
          final high = chosen
              ? 292 + (size.height * .58 - 292) * rise.value
              : 292.0;
          return Positioned(
            key: ValueKey('c$n'),
            left: at.dx - wide / 2,
            top: at.dy - high / 2,
            width: wide,
            height: high,
            child: IgnorePointer(
              child: ExcludeSemantics(
                excluding: !chosen,
                child: Transform(
                  alignment: Alignment.center,
                  transform: Matrix4.identity()
                    ..setEntry(3, 2, -1 / 700)
                    ..rotateY(-side * .95)
                    ..scaleByDouble(
                      1 - side.abs() * .12,
                      1 - side.abs() * .12,
                      1,
                      1,
                    ),
                  child: chosen
                      ? _turning(_face('$n', n, number: true), size)
                      : _face('$n', n, number: true),
                ),
              ),
            ),
          );
        }(),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final top = MediaQuery.paddingOf(context).top;
    return ListenableBuilder(
      listenable: Listenable.merge([enter, rise, flip, wrong, row, lit]),
      builder: (context, _) {
        final t = rise.value;
        final right = given == answer;
        final order = voice
            ? ([for (var i = 0; i < q.choices.length; i++) i]..sort((a, b) {
                int over(int i) => played && i == answer
                    ? 2
                    : held == i
                    ? 1
                    : 0;
                return over(a).compareTo(over(b));
              }))
            : const <int>[];
        return Stack(
          fit: StackFit.expand,
          children: [
            LivingGround(widget.look),
            Positioned(
              left: 28,
              right: 28,
              top: 128,
              child: Opacity(
                opacity: (enter.value * (1 - t * 2.4)).clamp(0, 1),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      q.ask,
                      style: type(
                        20,
                        weight: FontWeight.w600,
                        color: Tones.of(context).ink.withValues(alpha: .8),
                        tracking: -.45,
                      ),
                    ),
                    const SizedBox(height: 12),
                    Text(
                      q.line,
                      style: type(
                        q.line.length > 60 ? 30 : 38,
                        book: true,
                        color: Tones.of(context).ink,
                        height: 1.14,
                        tracking: -.6,
                        optical: true,
                      ),
                    ),
                  ],
                ),
              ),
            ),
            if (voice)
              for (final i in order) _card(i, size)
            else ...[..._deck(size), if (!played) _chapters(size)],
            if (played)
              Positioned(
                left: 28,
                right: 28,
                top: 120,
                child: Opacity(
                  opacity: (t * 3 - 1.8).clamp(0, 1),
                  child: Verdict(
                    right: right,
                    also: right
                        ? ''
                        : voice
                        ? 'You said ${q.choices[given!].text}.'
                        : 'You said Chapter $given.',
                  ),
                ),
              ),
            Positioned(left: 20, top: top + 6, child: StageClose(() {})),
            if (answered)
              Positioned(
                left: 0,
                right: 0,
                bottom: 44,
                child: Center(child: StageButton('Next', _next, strong: true)),
              ),
          ],
        );
      },
    );
  }
}
