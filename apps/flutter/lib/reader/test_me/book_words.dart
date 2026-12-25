import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/live/motion.dart';
import '../../reader/live/orb.dart';
import '../../reader/voice/live.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_painter.dart';
import '../../ui/test_me/book_pose.dart';
import '../../ui/wp_glyph.dart';
import 'props.dart';
import 'questions.dart';
import 'stage.dart';

class BookWords extends StatefulWidget {
  const BookWords(this.stage, this.question, this.done, {super.key});
  final BookStage stage;
  final TestQuestion question;
  final SceneDone done;
  @override
  State<BookWords> createState() => _BookWordsState();
}

class _BookWordsState extends State<BookWords> with TickerProviderStateMixin {
  late final enter = AnimationController.unbounded(vsync: this);
  late final turn = AnimationController.unbounded(vsync: this);
  late final lit = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );
  final orb = LiveMotion((
    first: const Color(0xff2f6bff),
    second: const Color(0xff6fd3ff),
  ));
  late final Ticker ticker = createTicker(_tick);
  final typed = TextEditingController();
  final focus = FocusNode();
  Duration last = Duration.zero;
  int heard = 0;
  bool listening = false, turned = false, typing = false;

  BookStage get stage => widget.stage;
  late final words = widget.question.said.split(' ');

  @override
  void initState() {
    super.initState();
    orb.still = stage.still;
    enter.spring(1, BookStage.camera, still: stage.still);
    unawaited(ticker.start());
  }

  @override
  void dispose() {
    ticker.dispose();
    for (final c in [enter, turn, lit]) {
      c.dispose();
    }
    typed.dispose();
    focus.dispose();
    orb.dispose();
    super.dispose();
  }

  void _tick(Duration now) {
    final seconds = (now - last).inMicroseconds / 1e6;
    last = now;
    final t = now.inMilliseconds / 1000;
    final voice = listening && heard < words.length
        ? .42 + .3 * math.sin(t * 9) + .2 * math.sin(t * 23 + 1)
        : 0.0;
    orb.advance(
      seconds.clamp(0, .05),
      LivePhase.listening,
      input: voice.clamp(0, 1),
      output: 0,
    );
  }

  Future<void> _listen() async {
    if (turned) return;
    if (listening) return _answer();
    Haptics.open();
    setState(() => listening = true);
    await Future<void>.delayed(const Duration(milliseconds: 420));
    while (mounted && !turned && heard < words.length) {
      setState(() => heard++);
      final stop = words[heard - 1].endsWith('.');
      await Future<void>.delayed(
        Duration(milliseconds: stop ? 460 : 130 + words[heard - 1].length * 22),
      );
    }
    await Future<void>.delayed(const Duration(milliseconds: 650));
    if (mounted) await _answer();
  }

  Future<void> _answer() async {
    if (turned) return;
    FocusScope.of(context).unfocus();
    Haptics.open();
    setState(() => turned = true);
    turn.spring(
      1,
      SpringDescription.withDurationAndBounce(
        duration: const Duration(milliseconds: 1050),
      ),
      still: stage.still,
    );
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 780));
      if (!mounted) return;
      unawaited(lit.forward());
    } else {
      lit.value = 1;
    }
    Haptics.set();
    widget.done(right: widget.question.points.every((p) => p.covered));
  }

  BoxDecoration _sheet(PaperColors paper) => BoxDecoration(
    gradient: LinearGradient(
      colors: [
        Color.lerp(paper.shade, Colors.black, .3)!,
        paper.shade,
        paper.page,
        paper.page,
      ],
      stops: const [0, .05, .24, 1],
    ),
    borderRadius: const BorderRadius.horizontal(right: Radius.circular(7)),
  );

  Widget _asked(BuildContext context) {
    final q = widget.question;
    final grown = MediaQuery.textScalerOf(context).scale(17) > 23;
    return Padding(
      padding: const EdgeInsets.fromLTRB(34, 34, 26, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Semantics(
                    header: true,
                    child: Text(
                      q.ask,
                      style: type(
                        grown ? 26 : 34,
                        weight: FontWeight.w700,
                        color: paperInk,
                        tracking: -1.1,
                        height: 1.1,
                        optical: true,
                      ),
                    ),
                  ),
                  const SizedBox(height: 24),
                  if (typing)
                    EditableText(
                      controller: typed,
                      focusNode: focus,
                      autofocus: true,
                      maxLines: null,
                      style: type(22, color: paperInk, height: 1.34),
                      cursorColor: Tones.paper.accent,
                      backgroundCursorColor: paperInk,
                    )
                  else
                    Text.rich(
                      TextSpan(
                        children: [
                          for (var i = 0; i < heard; i++)
                            TextSpan(
                              text: '${words[i]} ',
                              style: TextStyle(
                                color: paperInk.withValues(
                                  alpha: i > heard - 2 && !turned ? .55 : 1,
                                ),
                              ),
                            ),
                        ],
                      ),
                      style: type(22, height: 1.34, tracking: -.4),
                    ),
                ],
              ),
            ),
          ),
          if (!turned)
            Padding(
              padding: EdgeInsets.only(bottom: typing ? 24 : 26, top: 10),
              child: Center(
                child: typing
                    ? StageButton('Done', () => unawaited(_answer()))
                    : Column(
                        children: [
                          Press(
                            listening ? 'Stop' : 'Say it in your own words',
                            () => unawaited(_listen()),
                            ToneScope(
                              Tones.paper,
                              child: SizedBox.square(
                                dimension: 104,
                                child: LiveOrb(orb, size: 104),
                              ),
                            ),
                          ),
                          const SizedBox(height: 14),
                          Text(
                            listening
                                ? 'Listening'
                                : 'Say it in your own words',
                            style: type(
                              17,
                              weight: FontWeight.w600,
                              color: paperInk,
                              tracking: -.3,
                            ),
                          ),
                          Press(
                            'Type instead',
                            () => setState(() => typing = true),
                            feel: true,
                            Padding(
                              padding: const EdgeInsets.all(12),
                              child: Text(
                                'Type instead',
                                style: type(
                                  15,
                                  color: paperInk.withValues(alpha: .7),
                                  tracking: -.2,
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _told(BuildContext context) {
    final q = widget.question;
    final said = q.points.where((p) => p.covered).toList();
    final left = q.points.where((p) => !p.covered).toList();
    Widget row(String words, {required bool covered}) => Padding(
      padding: const EdgeInsets.only(top: 9),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: const EdgeInsets.only(top: 1),
            child: SizedBox.square(
              dimension: 20,
              child: covered
                  ? const WpGlyph(Icons.check, size: 19, color: paperInk)
                  : Center(
                      child: Container(
                        width: 9,
                        height: 9,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: Border.all(color: paperInk, width: 1.6),
                        ),
                      ),
                    ),
            ),
          ),
          const SizedBox(width: 11),
          Expanded(
            child: Text(
              words,
              style: type(
                17,
                weight: covered ? FontWeight.w400 : FontWeight.w600,
                color: paperInk,
                tracking: -.3,
                height: 1.24,
              ),
            ),
          ),
        ],
      ),
    );
    Widget head(String words) => Padding(
      padding: const EdgeInsets.only(top: 20),
      child: Text(
        words,
        style: type(
          15,
          weight: FontWeight.w600,
          color: paperInk.withValues(alpha: .66),
          tracking: -.2,
        ),
      ),
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(34, 34, 26, 0),
      child: SingleChildScrollView(
        padding: const EdgeInsets.only(bottom: 150),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              liveRegion: true,
              child: Text(
                left.isEmpty
                    ? 'You said it all'
                    : left.length == 1
                    ? 'Nearly all of it'
                    : 'There’s more to it',
                style: type(
                  34,
                  weight: FontWeight.w700,
                  color: paperInk,
                  tracking: -1.1,
                  height: 1.1,
                  optical: true,
                ),
              ),
            ),
            const SizedBox(height: 18),
            LitPassage(
              q.passage,
              lit: [for (final p in said) p.lit],
              shown: lit.value,
              size: 19,
            ),
            if (said.isNotEmpty) head('You said'),
            for (final p in said) row(p.text, covered: true),
            if (left.isNotEmpty) head('Also in the passage'),
            for (final p in left) row(p.text, covered: false),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final paper = PaperColors.of(context);
    return ListenableBuilder(
      listenable: Listenable.merge([stage, enter, turn, lit]),
      builder: (context, _) {
        final pose = stage.pose;
        final corners = stage.poses.pageCorners(pose);
        final there = stage.poses.firstPage(stage.goal);
        final t = turn.value.clamp(0.0, 1.0);
        final angle = 3.02 * t;
        final open = ((-pose.hinge - 1.5) / 1.2).clamp(0.0, 1.0);
        Widget sheet(Widget child, {double shade = 0}) => DecoratedBox(
          decoration: _sheet(paper),
          child: Stack(
            fit: StackFit.expand,
            children: [
              child,
              if (shade > 0)
                IgnorePointer(
                  child: ColoredBox(
                    color: Colors.black.withValues(alpha: shade),
                  ),
                ),
            ],
          ),
        );
        return Stack(
          fit: StackFit.expand,
          children: [
            BookLayer(stage, BookPart.behind),
            if (open > 0 && BookSpace.faces(corners))
              Positioned(
                left: 0,
                top: 0,
                width: there.width,
                height: there.height,
                child: Transform(
                  transform: BookSpace.onto(there.size, corners),
                  child: Opacity(
                    opacity: open,
                    child: Stack(
                      fit: StackFit.expand,
                      clipBehavior: Clip.none,
                      children: [
                        if (turned)
                          sheet(
                            _told(context),
                            shade: .32 * (1 - Curves.easeOut.transform(t)),
                          ),
                        if (t < .98)
                          Transform(
                            alignment: Alignment.centerLeft,
                            transform: Matrix4.identity()
                              ..setEntry(3, 2, -1 / 1500)
                              ..rotateY(angle),
                            child: angle < math.pi / 2
                                ? sheet(
                                    _asked(context),
                                    shade: .18 * math.sin(angle),
                                  )
                                : DecoratedBox(
                                    decoration: BoxDecoration(
                                      color: paper.shade,
                                    ),
                                  ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            BookLayer(stage, BookPart.front),
          ],
        );
      },
    );
  }
}
