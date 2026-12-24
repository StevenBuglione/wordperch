import 'dart:ui';

import 'menu_drop.dart';
import 'menu_rise.dart';

typedef SubmenuPose = ({RRect glass, double presence, double words});

abstract final class SubmenuStep {
  static const lifts = 4.0, shrinks = .03, dims = .5;
  static const _appears = .2, _wordsFrom = .05, _wordsOver = .4;
  static const _thins = 100.0, _gone = 240.0;
  static const _fades = 20.0, _faded = 185.0;

  static SubmenuPose grown(
    double step, {
    required Rect row,
    required double round,
    required Rect whole,
  }) {
    final area = Rect.lerp(row, whole, step)!;
    return (
      glass: RRect.fromRectAndRadius(
        area,
        Radius.circular(
          lerpDouble(
            round,
            MenuDrop.corner,
            step,
          )!.clamp(0.0, area.shortestSide / 2),
        ),
      ),
      presence: (step / _appears).clamp(0.0, 1.0),
      words: ((step - _wordsFrom) / _wordsOver).clamp(0.0, 1.0),
    );
  }

  static SubmenuPose leaving(
    double ms, {
    required Rect button,
    required Rect whole,
    bool held = false,
  }) {
    final pose = (held ? MenuRise.closes : MenuDrop.closes).pose(
      ms,
      button: button,
      menu: whole,
      joined: false,
    );
    return (
      glass: pose.body,
      presence: held
          ? pose.glass
          : ((_gone - ms) / (_gone - _thins)).clamp(0.0, 1.0),
      words: held
          ? pose.words.strength
          : ((_faded - ms) / (_faded - _fades)).clamp(0.0, 1.0),
    );
  }

  static Rect back(Rect menu, double step, Offset held) {
    final size = menu.size * (1 - shrinks * step);
    return Rect.fromCenter(
      center:
          menu.center +
          Offset(
            held.dx * (menu.width - size.width) / 2,
            held.dy * (menu.height - size.height) / 2,
          ),
      width: size.width,
      height: size.height,
    );
  }
}
