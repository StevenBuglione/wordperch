import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_painter.dart';
import '../../ui/test_me/book_pose.dart';
import '../../ui/wp_glyph.dart';
import 'props.dart';
import 'reading.dart';
import 'stage.dart';

class BookEnd extends StatefulWidget {
  const BookEnd(this.stage, {super.key});
  final BookStage stage;
  @override
  State<BookEnd> createState() => _BookEndState();
}

class _BookEndState extends State<BookEnd> with TickerProviderStateMixin {
  late final enter = AnimationController.unbounded(vsync: this);
  late final leave = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1000),
  );
  BookStage get stage => widget.stage;

  @override
  void initState() {
    super.initState();
    unawaited(_come());
  }

  Future<void> _come() async {
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 420));
    }
    if (!mounted) return;
    enter.spring(
      1,
      SpringDescription.withDurationAndBounce(
        duration: const Duration(milliseconds: 700),
        bounce: .2,
      ),
      still: stage.still,
    );
  }

  @override
  void dispose() {
    enter.dispose();
    leave.dispose();
    super.dispose();
  }

  Future<void> _read() async {
    Haptics.open();
    stage.go(
      stage.poses.open(
        at: -.03,
        wide: stage.size.height * 1.08 / stage.look.tall / stage.size.width,
        light: Tones.of(context) == Tones.paper ? 1 : .12,
      ),
      feel: BookStage.page,
    );
    if (stage.still) {
      leave.value = 1;
    } else {
      await leave.forward();
    }
  }

  @override
  Widget build(BuildContext context) {
    final size = stage.size, again = stage.round.again;
    final ink = Tones.of(context).ink;
    final large = MediaQuery.textScalerOf(context).scale(20) > 24;
    return ListenableBuilder(
      listenable: Listenable.merge([stage, enter, leave]),
      builder: (context, _) {
        final e = enter.value, gone = leave.value;
        final pose = stage.pose;
        final cut = stage.poses.cut(pose);
        final wide = pose.scale;
        final away = (1 - gone * 6).clamp(0.0, 1.0);
        final shut = (1 + pose.hinge * 3).clamp(0.0, 1.0);
        final opened = ((-pose.hinge - .5) / .7).clamp(0.0, 1.0);
        final corners = stage.poses.pageCorners(pose);
        final foot = cut + wide * stage.look.tall * .985;
        return Stack(
          fit: StackFit.expand,
          children: [
            BookLayer(stage, BookPart.behind),
            if (gone < .5)
              ClipRect(
                clipper: _Above(cut + 3),
                child: Stack(
                  children: [
                    for (final (i, spot) in again.indexed)
                      Positioned(
                        left:
                            size.width / 2 -
                            wide * .5 +
                            wide * .1 +
                            i *
                                (wide * .8 - 58) /
                                math.max(1, again.length - 1) *
                                (again.length > 1 ? 1 : 0),
                        top: cut - 40 * e.clamp(0, 1.3) + (1 - away) * 40,
                        width: 58,
                        height: 90,
                        child: Transform.rotate(
                          angle: i.isEven ? -.03 : .035,
                          alignment: Alignment.bottomCenter,
                          child: PaperTab(
                            stage.look,
                            shade: i + 1,
                            child: Padding(
                              padding: const EdgeInsets.only(top: 9),
                              child: MediaQuery.withNoTextScaling(
                                child: Text(
                                  '${spot.chapter}',
                                  style: type(
                                    19,
                                    weight: FontWeight.w700,
                                    color: paperInk,
                                    tracking: -.6,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            if (shut > 0)
              Positioned(
                left: size.width / 2 + wide * .24,
                top: foot - 30,
                child: Opacity(
                  opacity: shut,
                  child: CustomPaint(
                    size: Size(15, 30 + 22 * e.clamp(0, 1.2) * shut),
                    painter: const _Ribbon(),
                  ),
                ),
              ),
            if (gone > 0 && opened > 0 && BookSpace.faces(corners))
              Transform(
                transform: BookSpace.onto(size, corners),
                child: ColoredBox(
                  color: ReadingAgain.ground(context).withValues(alpha: opened),
                ),
              ),
            if (gone > 0 && opened > 0 && BookSpace.faces(corners))
              Transform(
                transform: BookSpace.onto(size, corners)
                  ..multiply(
                    Matrix4.inverted(
                      BookSpace.onto(size, stage.poses.pageCorners(stage.goal)),
                    ),
                  ),
                child: Opacity(
                  opacity: opened,
                  child: ReadingAgain(stage.round),
                ),
              ),
            BookLayer(stage, BookPart.front),
            Positioned(
              left: 28,
              right: 28,
              top: large ? 112 : size.height * .625,
              bottom: 0,
              child: IgnorePointer(
                ignoring: gone > 0,
                child: Opacity(
                  opacity: (e * away).clamp(0, 1),
                  child: Transform.translate(
                    offset: Offset(0, 24 * (1 - e)),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Expanded(
                          child: SingleChildScrollView(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.stretch,
                              children: [
                                Semantics(
                                  header: true,
                                  child: Text(
                                    'Worth another look',
                                    style: type(
                                      28,
                                      weight: FontWeight.w700,
                                      color: ink,
                                      tracking: -.8,
                                      height: 1.12,
                                      optical: true,
                                    ),
                                  ),
                                ),
                                const SizedBox(height: 6),
                                for (final spot in again)
                                  Press(
                                    '${spot.text}, Chapter ${spot.chapter}',
                                    () {},
                                    feel: true,
                                    radius: 12,
                                    Padding(
                                      padding: const EdgeInsets.symmetric(
                                        vertical: 11,
                                      ),
                                      child: Row(
                                        children: [
                                          Expanded(
                                            child: Text(
                                              large
                                                  ? '${spot.text}\nChapter ${spot.chapter}'
                                                  : spot.text,
                                              style: type(
                                                17,
                                                color: ink,
                                                tracking: -.3,
                                                height: 1.2,
                                              ),
                                            ),
                                          ),
                                          const SizedBox(width: 10),
                                          if (!large)
                                            Text(
                                              'Chapter ${spot.chapter}',
                                              style: type(
                                                15,
                                                color: ink.withValues(
                                                  alpha: .66,
                                                ),
                                                tracking: -.2,
                                              ),
                                            ),
                                          WpGlyph(
                                            Icons.chevron_right,
                                            size: 16,
                                            color: ink.withValues(alpha: .5),
                                          ),
                                        ],
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ),
                        Padding(
                          padding: const EdgeInsets.only(bottom: 44, top: 10),
                          child: Center(
                            child: StageButton(
                              'Keep reading',
                              () => unawaited(_read()),
                              strong: true,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _Ribbon extends CustomPainter {
  const _Ribbon();
  @override
  void paint(Canvas canvas, Size size) => canvas.drawPath(
    Path()
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height)
      ..lineTo(size.width / 2, size.height - 7)
      ..lineTo(0, size.height)
      ..close(),
    Paint()..color = gold,
  );
  @override
  bool shouldRepaint(_Ribbon old) => false;
}

class _Above extends CustomClipper<Rect> {
  const _Above(this.line);
  final double line;
  @override
  Rect getClip(Size size) => Rect.fromLTRB(-40, -400, size.width + 40, line);
  @override
  bool shouldReclip(_Above old) => old.line != line;
}
