import 'dart:math' as math;
import 'dart:ui';

class DropPose {
  const DropPose({
    required this.body,
    required this.tip,
    required this.melt,
    required this.frost,
    required this.words,
    required this.icon,
    this.glass = 1,
  });
  final RRect body;
  final RRect? tip;
  final double melt, frost, glass;
  final DropFace words, icon;

  DropPose get emptied => DropPose(
    body: body,
    tip: null,
    melt: 0,
    frost: frost,
    glass: glass,
    words: words.unseen,
    icon: icon.unseen,
  );

  Rect get reach => switch (tip) {
    final tip? => body.outerRect.expandToInclude(tip.outerRect),
    null => body.outerRect,
  };
}

class DropFace {
  const DropFace(
    this.middle, {
    required this.scale,
    required this.strength,
    required this.blur,
    required this.bend,
  });
  final Offset middle;
  final double scale, strength, blur, bend;

  DropFace get unseen =>
      DropFace(middle, scale: scale, strength: 0, blur: blur, bend: bend);
}

typedef DropLay = ({
  double size,
  double form,
  double aside,
  double below,
  double round,
});
typedef DropTip = ({double toBody, double aside, double below, double size});
typedef DropInk = ({double grown, double strength, double blur});

abstract interface class MenuWay {
  Duration get time;
  bool writesAt(double now);
  DropPose pose(
    double when, {
    required Rect button,
    required Rect menu,
    required bool joined,
  });
}

(T, T, double) stepsAround<T>(Map<int, T> steps, double at) {
  int? before;
  for (final MapEntry(key: stop, value: here) in steps.entries) {
    if (stop >= at) {
      if (before == null) return (here, here, 0);
      return (steps[before] as T, here, (at - before) / (stop - before));
    }
    before = stop;
  }
  final last = steps[before] as T;
  return (last, last, 0);
}

double stepAt<T>(Map<int, T> steps, double at, double Function(T) read) {
  final (from, to, share) = stepsAround(steps, at);
  return read(from) + (read(to) - read(from)) * share;
}

class MenuDrop implements MenuWay {
  const MenuDrop({
    required this.lays,
    required this.tips,
    required this.words,
    required this.icons,
    required this.melts,
    required this.bends,
    required this.frosts,
    required this.towardMenu,
    required this.time,
  });
  final Map<int, DropLay> lays;
  final Map<int, DropTip> tips;
  final Map<int, DropInk> words, icons;
  final Map<int, double> melts, bends, frosts;
  final bool towardMenu;
  @override
  final Duration time;

  static const corner = 31.0;
  static const keeps = 33.0, turns = 40.0, dips = 3.93;
  static const ahead = 17.0;

  static const opens = MenuDrop(
    time: Duration(milliseconds: 480),
    towardMenu: true,
    lays: {
      0: (size: 0, form: 0, aside: 0, below: 0, round: 1),
      17: (size: -.044, form: 0, aside: 2, below: 2, round: 1),
      33: (size: -.049, form: 0, aside: 22, below: 26, round: 1),
      50: (size: .159, form: .2, aside: 16, below: 28, round: 1),
      67: (size: .355, form: .2, aside: 12, below: 31, round: 1),
      83: (size: .539, form: .2, aside: 9, below: 35, round: 1),
      100: (size: .648, form: .49, aside: 7, below: 37.5, round: 1),
      117: (size: .741, form: .68, aside: 5, below: 37, round: 1),
      133: (size: .83, form: .74, aside: 4, below: 34, round: 1),
      150: (size: .891, form: .82, aside: 3, below: 30, round: 1),
      167: (size: .936, form: .94, aside: 2, below: 25, round: .88),
      183: (size: .979, form: .96, aside: 1, below: 19, round: .73),
      200: (size: 1.002, form: 1, aside: 0, below: 14, round: .59),
      217: (size: 1.02, form: 1, aside: 0, below: 9.4, round: .485),
      233: (size: 1.028, form: 1, aside: -1, below: 6, round: .38),
      250: (size: 1.032, form: 1, aside: -1, below: 3, round: .295),
      267: (size: 1.031, form: 1, aside: -1, below: 1, round: .21),
      283: (size: 1.029, form: 1, aside: -1, below: 0, round: .16),
      300: (size: 1.026, form: 1, aside: -1, below: -1, round: .11),
      317: (size: 1.023, form: 1, aside: -1, below: -1.5, round: .065),
      350: (size: 1.015, form: 1, aside: 0, below: -1.5, round: .03),
      400: (size: 1.009, form: 1, aside: 0, below: -1, round: .01),
      480: (size: 1, form: 1, aside: 0, below: 0, round: 0),
    },
    tips: {
      0: (toBody: 0, aside: 0, below: 0, size: 0),
      17: (toBody: .1, aside: 0, below: 0, size: .1),
      33: (toBody: .25, aside: 0, below: 0, size: .136),
      50: (toBody: .4, aside: 0, below: 0, size: .08),
      67: (toBody: .42, aside: 0, below: 0, size: .07),
      200: (toBody: .5, aside: 0, below: 0, size: .05),
      201: (toBody: .5, aside: 0, below: 0, size: 0),
    },
    words: {
      0: (grown: .2, strength: 0, blur: 8),
      50: (grown: .2, strength: 0, blur: 8),
      67: (grown: .2, strength: .25, blur: 7.5),
      83: (grown: .2, strength: .4, blur: 7),
      100: (grown: .19, strength: .5, blur: 6),
      117: (grown: .18, strength: .6, blur: 5),
      133: (grown: .175, strength: .65, blur: 3.3),
      150: (grown: .17, strength: .7, blur: 2.3),
      167: (grown: .16, strength: .8, blur: 1.7),
      183: (grown: .14, strength: .9, blur: 1.1),
      200: (grown: .11, strength: 1, blur: .8),
      217: (grown: .08, strength: 1, blur: .5),
      233: (grown: .065, strength: 1, blur: .25),
      250: (grown: .05, strength: 1, blur: 0),
      300: (grown: .025, strength: 1, blur: 0),
      367: (grown: 0, strength: 1, blur: 0),
    },
    icons: {
      0: (grown: 0, strength: 1, blur: 0),
      17: (grown: -.1, strength: .85, blur: 1),
      33: (grown: -.1, strength: .3, blur: 3),
      50: (grown: -.1, strength: 0, blur: 4),
    },
    melts: {0: 0, 17: 20, 33: 50},
    bends: {0: 0, 17: .3, 50: 1, 167: 1, 250: 0},
    frosts: {0: 1, 50: .5, 200: .5, 233: .8, 300: 1},
  );

  static const closes = MenuDrop(
    time: Duration(milliseconds: 500),
    towardMenu: false,
    lays: {
      0: (size: 1, form: 1, aside: 0, below: 0, round: 0),
      17: (size: .975, form: .97, aside: 0, below: 16, round: .125),
      33: (size: .917, form: .9, aside: 1, below: 32, round: .29),
      50: (size: .837, form: .81, aside: 2, below: 39, round: .42),
      67: (size: .752, form: .72, aside: 3, below: 44, round: .54),
      83: (size: .648, form: .61, aside: 5, below: 43, round: .617),
      100: (size: .551, form: .505, aside: 6.4, below: 39, round: .69),
      117: (size: .446, form: .444, aside: 8, below: 34.5, round: .705),
      133: (size: .354, form: .366, aside: 8.7, below: 29, round: .73),
      150: (size: .264, form: .29, aside: 9.8, below: 24.4, round: .75),
      167: (size: .182, form: .28, aside: 10.7, below: 21.5, round: .85),
      183: (size: .114, form: .24, aside: 11.5, below: 19, round: 1),
      200: (size: .042, form: .2, aside: 13, below: 20, round: 1),
      217: (size: -.038, form: .1, aside: 16.4, below: 23.7, round: 1),
      233: (size: -.135, form: 0, aside: 21.5, below: 30, round: 1),
      250: (size: -.185, form: 0, aside: 22, below: 32, round: 1),
      267: (size: -.22, form: 0, aside: 20, below: 28, round: 1),
      283: (size: -.255, form: 0, aside: 18, below: 20, round: 1),
    },
    tips: {
      0: (toBody: .4, aside: 0, below: 0, size: 0),
      66: (toBody: .44, aside: 0, below: 0, size: 0),
      67: (toBody: .44, aside: 0, below: 0, size: .08),
      83: (toBody: .41, aside: 0, below: 0, size: .05),
      100: (toBody: .39, aside: 0, below: 0, size: .05),
      117: (toBody: .34, aside: 2, below: -4, size: .05),
      133: (toBody: .2, aside: 4, below: -13.5, size: .06),
      150: (toBody: .08, aside: 5.2, below: -15, size: .095),
      167: (toBody: 0, aside: 5.7, below: -13.2, size: .14),
      183: (toBody: 0, aside: 3.3, below: -16, size: .27),
      200: (toBody: 0, aside: 2.4, below: -16.8, size: .37),
      217: (toBody: 0, aside: 1.7, below: -15.5, size: .53),
      233: (toBody: 0, aside: 1.3, below: -13.5, size: .69),
      250: (toBody: 0, aside: 1, below: -10, size: .84),
      267: (toBody: 0, aside: .9, below: -9, size: .91),
      283: (toBody: 0, aside: .8, below: -8.6, size: .95),
      300: (toBody: 0, aside: .5, below: -7.9, size: .98),
      317: (toBody: 0, aside: .1, below: -7, size: 1),
      333: (toBody: 0, aside: 0, below: -6, size: 1),
      367: (toBody: 0, aside: 0, below: -4.3, size: 1),
      417: (toBody: 0, aside: 0, below: -2.2, size: 1),
      500: (toBody: 0, aside: 0, below: 0, size: 1),
    },
    words: {
      0: (grown: 0, strength: 1, blur: 0),
      17: (grown: .05, strength: .8, blur: .6),
      33: (grown: .13, strength: .45, blur: 1.6),
      50: (grown: .17, strength: .28, blur: 2.6),
      67: (grown: .19, strength: .15, blur: 3.6),
      83: (grown: .2, strength: .07, blur: 5),
      100: (grown: .2, strength: 0, blur: 6),
    },
    icons: {
      0: (grown: 0, strength: 0, blur: 3),
      117: (grown: 0, strength: 0, blur: 3),
      133: (grown: 0, strength: .35, blur: 3),
      150: (grown: 0, strength: .5, blur: 2.5),
      167: (grown: 0, strength: .65, blur: 2),
      183: (grown: 0, strength: .75, blur: 1.5),
      200: (grown: 0, strength: .85, blur: 1),
      217: (grown: 0, strength: .95, blur: .4),
      233: (grown: 0, strength: 1, blur: 0),
    },
    melts: {0: 50, 217: 50, 233: 44, 250: 34, 267: 18, 283: 0},
    bends: {0: 0, 17: 0, 67: 1},
    frosts: {0: 1, 17: .7, 33: .1, 133: .15, 183: .5, 233: 1},
  );

  static double _share(double now, double from, double to, double usual) =>
      (to - from).abs() < 1 ? usual : (now - from) / (to - from);

  double _when(double shown) =>
      (towardMenu ? shown : 1 - shown).clamp(0.0, 1.0) * time.inMilliseconds;

  bool writes(double shown) => writesAt(_when(shown));

  @override
  bool writesAt(double now) {
    return [
      now,
      now + ahead,
    ].any((when) => stepAt(words, when, (step) => step.strength) > 0);
  }

  DropPose at(
    double shown, {
    required Rect button,
    required Rect menu,
    required bool joined,
  }) => pose(_when(shown), button: button, menu: menu, joined: joined);

  @override
  DropPose pose(
    double when, {
    required Rect button,
    required Rect menu,
    required bool joined,
  }) {
    double lay(double Function(DropLay) read) => stepAt(lays, when, read);
    double tip(double Function(DropTip) read) => stepAt(tips, when, read);
    final bend = stepAt(bends, when, (step) => step);
    DropFace face(Map<int, DropInk> steps, Offset middle, double bend) =>
        DropFace(
          middle,
          scale: 1 + stepAt(steps, when, (step) => step.grown),
          strength: stepAt(steps, when, (step) => step.strength),
          blur: stepAt(steps, when, (step) => step.blur),
          bend: bend,
        );
    final travel = menu.center - button.center;
    final aside = (travel.dx / turns).clamp(-1.0, 1.0);
    final below = (travel.dy / turns).clamp(-1.0, 1.0);
    final least = math.sqrt(button.width * button.height);
    final most = math.sqrt(menu.width * menu.height);
    final grown = lay((step) => step.size);
    final mean = math.max(
      0.0,
      grown < 0 ? least * (1 + grown * dips) : least + (most - least) * grown,
    );
    final form = lay((step) => step.form);
    final kept = towardMenu ? math.max(0.0, 1 - when / keeps) : 0.0;
    final stretch = math.exp(
      (math.log(menu.width / menu.height) * form +
              math.log(button.width / button.height) * kept) /
          2,
    );
    final wide = mean * stretch, high = mean / stretch;
    final body = Rect.fromCenter(
      center:
          button.center +
          Offset(
            travel.dx * _share(wide, button.width, menu.width, grown) +
                aside * lay((step) => step.aside),
            travel.dy * _share(high, button.height, menu.height, grown) +
                below * lay((step) => step.below),
          ),
      width: wide,
      height: high,
    );
    final half = body.shortestSide / 2;
    final rest = math.min(corner, half);
    final round = lay((step) => step.round);
    final size = tip((step) => step.size);
    final point =
        button.center +
        (body.center - button.center) * tip((step) => step.toBody) +
        Offset(
          aside * tip((step) => step.aside),
          below * tip((step) => step.below),
        );
    final pointed = joined && size > 0
        ? Rect.fromCenter(
            center: point,
            width: button.width * size,
            height: button.height * size,
          )
        : null;
    return DropPose(
      body: RRect.fromRectAndRadius(
        body,
        Radius.circular(rest + (half - rest) * round),
      ),
      tip: pointed == null
          ? null
          : RRect.fromRectAndRadius(
              pointed,
              Radius.circular(pointed.shortestSide / 2),
            ),
      melt: pointed == null ? 0 : stepAt(melts, when, (step) => step),
      frost: stepAt(frosts, when, (step) => step),
      words: face(words, body.center, bend),
      icon: face(icons, point, towardMenu ? bend : 0),
    );
  }
}
