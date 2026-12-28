import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'bar_clear.dart';
import 'page_measure.dart';
import 'phone_tour.dart';

const threeButtons = 48.0;

class StripClear {
  StripClear(this.tour, this.strip);
  final PhoneTour tour;
  final Rect strip;

  static const upright = Size(412, 915), sideways = Size(915, 412);
  static const tablet = Size(1280, 800), tabletUpright = Size(800, 1280);

  static FakeViewPadding edges(Size screen) => screen == sideways
      ? const FakeViewPadding(top: 24, right: threeButtons)
      : const FakeViewPadding(top: 24, bottom: threeButtons);

  static Rect stripOf(Size screen) => screen == sideways
      ? Rect.fromLTWH(screen.width - threeButtons, 0, threeButtons, 412)
      : Rect.fromLTWH(
          0,
          screen.height - threeButtons,
          screen.width,
          threeButtons,
        );

  bool get _beside => strip.height > strip.width;

  List<String> get fixed => _under((found) => found.scrolls == null);

  List<String> get resting =>
      _under((found) => !_beside || found.scrolls != Axis.horizontal);

  List<String> _under(bool Function(Reachable found) counts) => [
    for (final found in BarClear(tour).beneath(strip, drags: true))
      if (counts(found) && _hides(found)) '${found.name} ${found.place}',
  ];

  bool _hides(Reachable found) {
    if (!_beside) return true;
    final drawn = <Rect>[];
    void look(Element element) {
      if (element.renderObject
          case RenderParagraph() || RenderImage() || RenderCustomPaint()
          when element is RenderObjectElement) {
        if (placeOf(element) case final place?) drawn.add(place);
      }
      element.visitChildren(look);
    }

    look(found.element);
    return (drawn.isEmpty ? [found.place] : drawn).any((place) {
      final shared = place.intersect(strip);
      return shared.width > 1 && shared.height > 1;
    });
  }

  Future<List<String>> check() async {
    final wrong = [for (final found in fixed) '$found at rest'];
    await BarClear(tour).toTheEnd();
    return [...wrong, for (final found in resting) '$found at the end'];
  }

  static Future<List<String>> after(PhoneTour tour, Size screen) async {
    BarClear(tour).toTheStart();
    await tour.becomes(screen, edges(screen));
    return StripClear(tour, stripOf(screen)).check();
  }
}
