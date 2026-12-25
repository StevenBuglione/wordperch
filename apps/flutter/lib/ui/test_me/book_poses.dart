import 'dart:math' as math;
import 'dart:ui';

import 'book_look.dart';
import 'book_pose.dart';

class BookPoses {
  BookPoses(this.look, this.size);
  final BookLook look;
  final Size size;

  double get _top => -look.tall / 2;

  BookPose front({double at = .575, double wide = .85}) => BookPose(
    centre: Offset(size.width / 2, size.height * at),
    scale: size.width * wide,
    focus: (x: 0, y: _top, z: look.deep / 2),
    pitch: .3,
    lens: 1500,
  );

  BookPose edge({double at = .6}) {
    final read = look.place.clamp(.12, 1.0);
    final scale = size.width * .8 / (read * look.deep);
    final middle = look.deep / 2 - read * look.deep / 2;
    return BookPose(
      centre: Offset(size.width * .5, size.height * at),
      scale: scale,
      focus: (x: .5, y: _top, z: middle),
      yaw: -math.pi / 2,
      pitch: 190 / scale + .05,
      lens: 1900,
      dusk: .62,
      falls: .62,
    );
  }

  BookPose lyingUnder(double top) {
    const past = 12.0;
    const board = BookLook.board + BookLook.over;
    final foot = size.height + past;
    final share = board / look.deep;
    final pages = (top + foot * share) / (1 + share);
    final deep = foot - pages;
    return lying(from: pages + deep * .03, to: foot - deep * .03);
  }

  BookPose lying({required double from, required double to}) {
    final scale = (to - from) / (look.deep * .94);
    return BookPose(
      centre: Offset(size.width / 2, (from + to) / 2),
      scale: scale,
      focus: (x: .5, y: _top * .55, z: 0),
      yaw: -math.pi / 2,
      roll: math.pi / 2,
      lens: 2600,
      falls: .1,
    );
  }

  List<Offset> pageCorners(BookPose pose) {
    final space = BookSpace(pose), z = look.deep / 2;
    return [
      space.at(-.5, _top, z),
      space.at(.5, _top, z),
      space.at(.5, -_top, z),
      space.at(-.5, -_top, z),
    ];
  }

  Rect firstPage(BookPose pose) {
    final space = BookSpace(pose), z = look.deep / 2;
    final a = space.at(-.5, _top, z), b = space.at(.5, -_top, z);
    return Rect.fromPoints(a, b);
  }

  BookPose open({double at = .135, double wide = .985, double light = 1}) =>
      BookPose(
        centre: Offset(size.width * .5, size.height * at),
        scale: size.width * wide,
        focus: (x: 0, y: _top, z: look.deep / 2),
        hinge: -2.86,
        light: light,
        lens: 1500,
      );

  BookPose cutAt(BookPose pose, double line, {double? wide}) {
    final near = BookPose(
      centre: pose.centre,
      scale: wide ?? pose.scale,
      focus: pose.focus,
      yaw: pose.yaw,
      pitch: pose.pitch,
      roll: pose.roll,
      lens: pose.lens,
      dusk: pose.dusk,
      falls: pose.falls,
    );
    return near.moved(Offset(0, line - cut(near)));
  }

  BookPose small({double at = .235}) => BookPose(
    centre: Offset(size.width / 2, size.height * at),
    scale: size.width * .46,
    focus: (x: 0, y: _top, z: look.deep / 2),
    pitch: .2,
    lens: 1500,
  );

  double lyingLine(BookPose pose, double u) =>
      BookSpace(pose).at(.5, pose.focus.y, look.deep / 2 - u * look.deep).dy;

  double cut(BookPose pose) => BookSpace(pose).at(.5, _top, look.deep / 2).dy;

  double across(BookPose pose, double u) =>
      BookSpace(pose).at(.5, _top, look.deep / 2 - u * look.deep).dx;

  double through(BookPose pose, double dx) {
    final a = across(pose, 0), b = across(pose, 1);
    return ((dx - a) / (b - a)).clamp(0.0, 1.0);
  }
}
