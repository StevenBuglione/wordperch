import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:wordperch_playground/ui/system_ink.dart';

import 'phone_tour.dart';

class ButtonInk {
  ButtonInk(this.tour);
  final PhoneTour tour;

  static const _icon = 20.0, _reads = 3.0;

  static SystemUiOverlayStyle? get _style => SystemChrome.latestStyle;

  static bool get hasBand =>
      _style?.systemNavigationBarContrastEnforced != false ||
      _style?.systemNavigationBarColor?.a != 0;

  static Brightness? get color => _style?.systemNavigationBarIconBrightness;

  Future<List<double>> behind() async {
    final edges = tour.tester.view.viewPadding;
    final spots = SystemInk.buttonSpots(
      tour.tester.view.physicalSize,
      EdgeInsets.only(right: edges.right, bottom: edges.bottom),
    );
    final picture = await tour.pixels();
    double mean(Rect area) {
      var total = 0.0, count = 0;
      for (var y = area.top.ceil(); y < area.bottom.floor(); y++) {
        for (var x = area.left.ceil(); x < area.right.floor(); x++) {
          final at = (y * picture.width + x) * 4;
          final [red, green, blue] = picture.bytes.sublist(at, at + 3);
          total += Color.fromARGB(255, red, green, blue).computeLuminance();
          count++;
        }
      }
      return total / count;
    }

    return [
      for (final spot in spots)
        mean(Rect.fromCircle(center: spot, radius: _icon / 2)),
    ];
  }

  static int readable(List<double> behind, Brightness? color) => behind
      .where(
        (one) =>
            (color == Brightness.light
                ? 1.05 / (one + .05)
                : (one + .05) / .05) >=
            _reads,
      )
      .length;

  Future<String?> wrong() async {
    await tour.loadPictures();
    await tour.settle(4);
    if (hasBand) return 'Android paints a band behind its buttons';
    final lights = await behind();
    final mine = readable(lights, color);
    final other = readable(
      lights,
      color == Brightness.light ? Brightness.dark : Brightness.light,
    );
    if (mine >= other) return null;
    return '${color?.name} buttons on '
        '${[for (final one in lights) one.toStringAsFixed(2)]}';
  }
}
