import 'dart:math' as math;
import 'dart:ui';

import 'menu_drop.dart';

typedef RiseLay = ({double toMenu, double wide, double tall});
typedef RiseInk = ({double scale, double strength, double blur});

class MenuRise implements MenuWay {
  const MenuRise({
    required this.lays,
    required this.words,
    required this.frosts,
    required this.glasses,
    required this.time,
  });
  final Map<int, RiseLay> lays;
  final Map<int, RiseInk> words;
  final Map<int, double> frosts, glasses;
  @override
  final Duration time;

  static const rounds = .3;

  static const opens = MenuRise(
    time: Duration(milliseconds: 340),
    lays: {
      0: (toMenu: .16, wide: .22, tall: .33),
      9: (toMenu: .244, wide: .308, tall: .41),
      17: (toMenu: .315, wide: .375, tall: .442),
      25: (toMenu: .392, wide: .431, tall: .495),
      35: (toMenu: .482, wide: .503, tall: .563),
      45: (toMenu: .567, wide: .575, tall: .618),
      55: (toMenu: .642, wide: .642, tall: .684),
      65: (toMenu: .704, wide: .704, tall: .741),
      75: (toMenu: .759, wide: .749, tall: .778),
      85: (toMenu: .812, wide: .803, tall: .82),
      95: (toMenu: .856, wide: .848, tall: .86),
      105: (toMenu: .893, wide: .886, tall: .893),
      115: (toMenu: .925, wide: .915, tall: .92),
      125: (toMenu: .948, wide: .942, tall: .944),
      135: (toMenu: .966, wide: .966, tall: .966),
      155: (toMenu: .993, wide: .993, tall: .993),
      175: (toMenu: 1.008, wide: 1.009, tall: 1.009),
      200: (toMenu: 1.014, wide: 1.014, tall: 1.014),
      215: (toMenu: 1.017, wide: 1.016, tall: 1.016),
      250: (toMenu: 1.013, wide: 1.013, tall: 1.013),
      285: (toMenu: 1.009, wide: 1.009, tall: 1.009),
      310: (toMenu: 1.004, wide: 1.004, tall: 1.004),
      340: (toMenu: 1, wide: 1, tall: 1),
    },
    words: {
      0: (scale: .38, strength: 0, blur: 2.4),
      20: (scale: .47, strength: 0, blur: 2.4),
      35: (scale: .55, strength: .2, blur: 2.2),
      45: (scale: .615, strength: .32, blur: 1.9),
      55: (scale: .675, strength: .42, blur: 1.5),
      70: (scale: .755, strength: .57, blur: 1),
      83: (scale: .82, strength: .68, blur: .6),
      97: (scale: .87, strength: .8, blur: .3),
      110: (scale: .915, strength: .92, blur: 0),
      125: (scale: .95, strength: 1, blur: 0),
      140: (scale: .975, strength: 1, blur: 0),
      155: (scale: .993, strength: 1, blur: 0),
      175: (scale: 1.009, strength: 1, blur: 0),
      200: (scale: 1.014, strength: 1, blur: 0),
      215: (scale: 1.016, strength: 1, blur: 0),
      250: (scale: 1.013, strength: 1, blur: 0),
      285: (scale: 1.009, strength: 1, blur: 0),
      310: (scale: 1.004, strength: 1, blur: 0),
      340: (scale: 1, strength: 1, blur: 0),
    },
    frosts: {0: .05, 25: .1, 75: .25, 115: .5, 135: .7, 155: .9, 175: 1},
    glasses: {
      0: 0,
      9: .15,
      25: .35,
      55: .55,
      75: .68,
      95: .82,
      115: .92,
      135: 1,
    },
  );

  static const closes = MenuRise(
    time: Duration(milliseconds: 500),
    lays: {
      0: (toMenu: 1, wide: 1, tall: 1),
      3: (toMenu: .976, wide: .975, tall: .978),
      6: (toMenu: .95, wide: .945, tall: .95),
      9: (toMenu: .925, wide: .912, tall: .92),
      13: (toMenu: .892, wide: .885, tall: .895),
      16: (toMenu: .865, wide: .857, tall: .87),
      20: (toMenu: .827, wide: .823, tall: .84),
      23: (toMenu: .799, wide: .795, tall: .815),
      26: (toMenu: .768, wide: .765, tall: .79),
      33: (toMenu: .704, wide: .705, tall: .735),
      40: (toMenu: .64, wide: .65, tall: .683),
      46: (toMenu: .586, wide: .595, tall: .63),
      52: (toMenu: .534, wide: .54, tall: .58),
      59: (toMenu: .483, wide: .495, tall: .54),
      66: (toMenu: .437, wide: .45, tall: .505),
      73: (toMenu: .39, wide: .41, tall: .48),
      80: (toMenu: .345, wide: .37, tall: .45),
    },
    words: {
      0: (scale: 1, strength: 1, blur: 0),
      6: (scale: .955, strength: 1, blur: 0),
      13: (scale: .9, strength: .92, blur: 0),
      18: (scale: .86, strength: .75, blur: .3),
      25: (scale: .805, strength: .65, blur: .7),
      33: (scale: .73, strength: .5, blur: 1.3),
      43: (scale: .655, strength: .3, blur: 2),
      62: (scale: .52, strength: 0, blur: 2.4),
      80: (scale: .42, strength: 0, blur: 2.4),
    },
    frosts: {0: 1, 13: .6, 26: .35, 40: .2, 60: .1},
    glasses: {0: 1, 13: .95, 26: .8, 40: .6, 52: .45, 66: .3, 80: 0},
  );

  @override
  bool writesAt(double now) => [
    now,
    now + MenuDrop.ahead,
  ].any((when) => stepAt(words, when, (step) => step.strength) > 0);

  @override
  DropPose pose(
    double when, {
    required Rect button,
    required Rect menu,
    required bool joined,
  }) {
    double lay(double Function(RiseLay) read) => stepAt(lays, when, read);
    double ink(double Function(RiseInk) read) => stepAt(words, when, read);
    final middle = Offset.lerp(
      button.center,
      menu.center,
      lay((step) => step.toMenu),
    )!;
    final body = Rect.fromCenter(
      center: middle,
      width: menu.width * lay((step) => step.wide),
      height: menu.height * lay((step) => step.tall),
    );
    final scale = ink((step) => step.scale);
    return DropPose(
      body: RRect.fromRectAndRadius(
        body,
        Radius.circular(
          math.min(
            MenuDrop.corner,
            math.min(
              body.shortestSide / 2,
              math.max(body.shortestSide * rounds, MenuDrop.corner * scale),
            ),
          ),
        ),
      ),
      tip: null,
      melt: 0,
      frost: stepAt(frosts, when, (step) => step),
      glass: stepAt(glasses, when, (step) => step),
      words: DropFace(
        Offset(body.left + menu.width * scale / 2, middle.dy),
        scale: scale,
        strength: ink((step) => step.strength),
        blur: ink((step) => step.blur),
        bend: 0,
      ),
      icon: DropFace(middle, scale: 1, strength: 0, blur: 0, bend: 0),
    );
  }
}
