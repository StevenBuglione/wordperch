import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/test_me/book_look.dart';
import '../../ui/test_me/book_pose.dart';
import 'book_end.dart';
import 'book_order.dart';
import 'book_place.dart';
import 'book_plain.dart';
import 'book_voice.dart';
import 'book_words.dart';
import 'line_ground.dart';
import 'props.dart';
import 'questions.dart';
import 'stage.dart';

class BookShow extends StatefulWidget {
  const BookShow(this.look, this.round, {this.first = 0, super.key});
  final BookLook look;
  final TestRound round;
  final int first;
  @override
  State<BookShow> createState() => _BookShowState();
}

class _BookShowState extends State<BookShow> with TickerProviderStateMixin {
  late final stage = BookStage(widget.look, widget.round, this);
  late int step = widget.first;
  bool answered = false, ready = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final size = MediaQuery.sizeOf(context);
    stage.still = MediaQuery.disableAnimationsOf(context);
    if (size == stage.size) return;
    stage.size = size;
    if (ready) {
      stage.place(_pose);
    } else {
      ready = true;
      _arrive();
    }
  }

  void _arrive() {
    final goal = _pose;
    stage.place(goal.moved(Offset(0, stage.size.height * .5)));
    stage.go(goal);
  }

  BookPose get _pose => switch (step) {
    != 3 when _large => stage.poses.front().moved(Offset(0, stage.size.height)),
    1 => stage.poses.edge(),
    2 => stage.poses.lyingUnder(lyingTop(context, widget.round.questions[2])),
    3 => stage.poses.open(),
    4 => stage.poses.small(),
    _ => stage.poses.front(),
  };

  @override
  void dispose() {
    stage.dispose();
    super.dispose();
  }

  void _done({required bool right}) => setState(() => answered = true);

  Future<void> _next() async {
    setState(() {
      step = step + 1;
      answered = false;
    });
    stage.part(const []);
    stage.go(_pose);
  }

  bool get _large => MediaQuery.textScalerOf(context).scale(20) > 24;

  Widget _scene() {
    if (step == 4) return BookEnd(stage, key: const ValueKey(4));
    final q = widget.round.questions[step];
    if (_large && step < 3) {
      return BookPlain(
        stage,
        q,
        widget.round.order,
        _done,
        key: ValueKey(step),
      );
    }
    return switch (step) {
      1 => BookPlace(stage, q, _done, key: ValueKey(step)),
      2 => BookOrder(stage, q, widget.round.order, _done, key: ValueKey(step)),
      3 => BookWords(stage, q, _done, key: ValueKey(step)),
      _ => BookVoice(stage, q, _done, key: ValueKey(step)),
    };
  }

  @override
  Widget build(BuildContext context) {
    final top = MediaQuery.paddingOf(context).top;
    return Stack(
      fit: StackFit.expand,
      children: [
        LivingGround(widget.look, dim: .1),
        _scene(),
        Positioned(left: 20, top: top + 6, child: StageClose(() {})),
        Positioned(
          left: 80,
          right: 80,
          top: top + 6,
          height: 44,
          child: Center(
            child: step == 4
                ? null
                : Text(
                    '${step + 1} of ${widget.round.questions.length}',
                    style: type(
                      15,
                      weight: FontWeight.w600,
                      color: Tones.of(context).ink.withValues(alpha: .7),
                      tracking: -.2,
                    ),
                  ),
          ),
        ),
        if (answered)
          Positioned(
            left: 0,
            right: 0,
            bottom: 44,
            child: Center(
              child: StageButton(
                'Next',
                () => unawaited(_next()),
                strong: true,
              ),
            ),
          ),
      ],
    );
  }
}
