import 'dart:math' as math;
import 'dart:ui';

import 'package:flutter/foundation.dart';

import '../../reader/perch/opening.dart';
import '../../reader/perch/pace.dart';
import '../../reader/perch/shapes.dart';
import '../../reader/perch/stage.dart';

final Path facingShape = drawnPath(
  'M280 601C325 503 429 462 487 406C532 360 540 306 576 280'
  'C614 254 672 258 700 292C722 322 713 366 696 408'
  'C690 424 689 438 689 452C689 526 641 583 549 615'
  'C540 618 537 621 533 635C524 671 520 708 516 749'
  'C510 708 507 671 498 635C494 623 489 620 477 620'
  'L422 620C531 576 611 526 616 425C582 505 509 529 442 540'
  'C381 549 325 568 280 601Z'
  'M599 324C599 306 625 306 625 324C625 343 599 343 599 324Z'
  'M655 324C655 306 681 306 681 324C681 343 655 343 655 324Z'
  'M628 340C635 334 645 334 652 340C650 352 645 361 640 367'
  'C635 361 630 352 628 340Z',
)..fillType = PathFillType.evenOdd;

@immutable
class BirdLook {
  const BirdLook({
    this.pose = const Pose(),
    this.turn = 0,
    this.facing = 0,
    this.lean = 0,
    this.asleep = 0,
    this.blink = 0,
    this.breath = 0,
    this.hop = 0,
    this.letter = 0,
    this.letterSwing = 0,
  });
  final Pose pose;
  final double turn, facing, lean, asleep, blink, breath, hop;
  final double letter, letterSwing;
}

extension HomeBird on Stage {
  void paintBird(BirdLook look) {
    final pose = look.pose;
    if (pose.shown <= 0) return;
    double solid(double scale) => scale.abs() < .06 ? .06 : scale;
    final hop = look.hop + math.sin(look.facing * math.pi) * 16;
    onLogo(() {
      canvas
        ..translate(pose.x, pose.y)
        ..translate(516, 749 - hop)
        ..rotate(pose.turn);
      lean(pose.lean);
      canvas
        ..scale(
          solid(pose.wide) * (1 + .03 * look.asleep),
          pose.tall * (1 + look.breath) * (1 - .045 * look.asleep),
        )
        ..rotate(look.lean * .075 + look.asleep * .045);
      canvas
        ..scale(solid(math.cos(look.turn * math.pi)), 1)
        ..translate(-516, -749);
      look.facing > .5 ? _front(look) : _profile(look);
    });
  }

  Paint _ink(double shown) =>
      birdPaint..color = Color.fromRGBO(0, 0, 0, within(shown));

  void _profile(BirdLook look) {
    final pose = look.pose;
    final winged = pose.wings > 0;
    if (winged) _wing(pose, near: false);
    canvas.drawPath(birdShape, _ink(pose.shown));
    if (winged) _wing(pose, near: true);
    final shut = math.max(look.blink, look.asleep);
    if (shut > .02) _lid(const Offset(661, 320), 34, shut, pose.shown);
    if (look.asleep > .3) {
      _sleepingEye(const Offset(661, 326), look.asleep * pose.shown);
    }
    if (look.letter > 0) _held(look);
  }

  void _front(BirdLook look) {
    canvas.drawPath(facingShape, _ink(look.pose.shown));
    if (look.blink > .02) {
      for (final x in const [612.0, 668.0]) {
        _lid(Offset(x, 325), 28, look.blink, look.pose.shown);
      }
    }
  }

  void _lid(Offset eye, double wide, double shut, double shown) =>
      canvas.drawOval(
        Rect.fromCenter(
          center: eye - Offset(0, 19 * (1 - shut)),
          width: wide,
          height: (wide + 4) * shut,
        ),
        Paint()..color = palette.lid.withValues(alpha: within(shown)),
      );

  void _sleepingEye(Offset at, double shown) => canvas.drawPath(
    Path()
      ..moveTo(at.dx - 17, at.dy - 5)
      ..quadraticBezierTo(at.dx, at.dy + 13, at.dx + 17, at.dy - 5),
    Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 6.5
      ..strokeCap = StrokeCap.round
      ..color = (palette.dark ? const Color(0xff2a2d3d) : palette.ground)
          .withValues(alpha: within(shown)),
  );

  void _wing(Pose pose, {required bool near}) {
    final beat = pose.beat * (near ? 1 : .86), open = pose.wings;
    final tall = (beat > 0 ? beat : beat * .62) * mix(.3, 1, open);
    final alpha = pose.shown * smooth(within(open * 2.4));
    canvas.save();
    if (!near) canvas.translate(52, -14);
    canvas
      ..translate(612, 482)
      ..rotate((1 - open) * -.5)
      ..scale(mix(.35, 1, open), tall == 0 ? .02 : tall)
      ..translate(-612, -482)
      ..drawPath(
        wingShape,
        near
            ? (Paint()
                ..color = Color.fromRGBO(0, 0, 0, within(alpha))
                ..shader = Gradient.linear(
                  const Offset(300, 120),
                  const Offset(640, 520),
                  palette.wing,
                ))
            : (Paint()..color = palette.farWing.withValues(alpha: alpha)),
      )
      ..restore();
  }

  void _held(BirdLook look) {
    canvas
      ..save()
      ..translate(757, 320)
      ..rotate(.13 + look.letterSwing)
      ..scale(look.letter);
    paintEnvelope(
      canvas,
      const Rect.fromLTWH(-34, -4, 176, 118),
      dark: palette.dark,
      shown: look.pose.shown,
    );
    canvas.restore();
  }
}

void paintEnvelope(
  Canvas canvas,
  Rect at, {
  required bool dark,
  double shown = 1,
  double open = 0,
}) {
  final unit = at.width / 176;
  final face = RRect.fromRectAndRadius(at, Radius.circular(9 * unit));
  Color tone(Color color) => color.withValues(alpha: color.a * within(shown));
  final fold = Paint()
    ..style = PaintingStyle.stroke
    ..strokeWidth = 3.4 * unit
    ..strokeJoin = StrokeJoin.round
    ..color = tone(const Color(0xffc9ab7a));
  canvas
    ..drawRRect(
      face.shift(Offset(0, 5 * unit)),
      Paint()
        ..color = tone(Color.fromRGBO(20, 12, 0, dark ? .5 : .22))
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, 8 * unit),
    )
    ..drawRRect(
      face,
      Paint()
        ..shader = Gradient.linear(at.topLeft, at.bottomRight, [
          tone(const Color(0xfffffaf0)),
          tone(const Color(0xfff3e4c8)),
        ]),
    )
    ..drawRRect(
      face,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2.4 * unit
        ..color = tone(const Color(0xffd9c096)),
    );
  final middle = Offset(at.center.dx, at.top + at.height * .58);
  canvas.drawPath(
    Path()
      ..moveTo(at.left + 5 * unit, at.bottom - 4 * unit)
      ..lineTo(middle.dx - 24 * unit, middle.dy - 8 * unit)
      ..moveTo(at.right - 5 * unit, at.bottom - 4 * unit)
      ..lineTo(middle.dx + 24 * unit, middle.dy - 8 * unit),
    fold,
  );
  if (open < .5) paintFlap(canvas, at, open, dark: dark, shown: shown);
}

void paintFlap(
  Canvas canvas,
  Rect at,
  double open, {
  required bool dark,
  double shown = 1,
}) {
  final unit = at.width / 176;
  Color tone(Color color) => color.withValues(alpha: color.a * within(shown));
  final top = at.top + 4 * unit;
  final middle = Offset(at.center.dx, at.top + at.height * .58);
  final tip = Offset(middle.dx, mix(middle.dy, at.top - at.height * .5, open));
  final flap = Path()
    ..moveTo(at.left + 4 * unit, top)
    ..lineTo(tip.dx, tip.dy)
    ..lineTo(at.right - 4 * unit, top);
  if (open > 0) {
    canvas.drawPath(
      flap,
      Paint()
        ..color = tone(
          Color.lerp(const Color(0xfff8ecd6), const Color(0xffe2cda4), open)!,
        ),
    );
  }
  canvas.drawPath(
    flap,
    Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3.4 * unit
      ..strokeJoin = StrokeJoin.round
      ..color = tone(const Color(0xffc9ab7a)),
  );
  final seal = tip - Offset(0, 2 * unit * (1 - open));
  canvas.drawCircle(
    seal,
    17 * unit,
    Paint()
      ..shader = Gradient.radial(seal - Offset(5 * unit, 6 * unit), 24 * unit, [
        tone(const Color(0xffffdf8a)),
        tone(const Color(0xffd08a2c)),
      ]),
  );
}
