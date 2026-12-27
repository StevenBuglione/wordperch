import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/top_veil.dart';
import 'package:wordperch_playground/ui/clear_top.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'page_measure.dart';

const faintest = 1.35;
const _bar = 130.0, _standing = .9, _page = 200.0;

double contrast(Color a, Color b) {
  final (one, two) = (a.computeLuminance() + .05, b.computeLuminance() + .05);
  return one > two ? one / two : two / one;
}

double lettersThrough(double covered, {required bool light}) {
  final page = light ? Tones.paper.canvas : Tones.phoneDark.canvas;
  final ink = light ? Colors.black : Colors.white;
  return contrast(Color.lerp(ink, page, covered)!, page);
}

double _seen(Element element) {
  var opacity = 1.0;
  element.visitAncestorElements((above) {
    if (above is RenderObjectElement) {
      opacity *= switch (above.renderObject) {
        final RenderOpacity fading => fading.opacity,
        final RenderAnimatedOpacity fading => fading.opacity.value,
        _ => 1,
      };
    }
    return opacity > 0;
  });
  return opacity;
}

bool _isControl(Widget widget) => switch (widget) {
  GlassSurface() || ButtonStyleButton() || IconButton() => true,
  Semantics(:final properties) => properties.button ?? false,
  _ => false,
};

bool _current(Element element) => ModalRoute.of(element)?.isCurrent ?? true;

typedef _List = ({Element element, Rect place, RenderBox box});
typedef Title = ({String words, Rect place});

class TitleMeasure {
  TitleMeasure(this.tester) {
    tester.binding.rootElement!.visitChildren(_look);
    final main = PageMeasure(tester).scroll;
    if (main != null && !_isFaded(main)) _add(main);
  }

  final WidgetTester tester;
  final _lists = <_List>[];
  final titles = <({Element element, Title title})>[];

  bool _isFaded(Element element) =>
      element.findAncestorWidgetOfExactType<ClearTop>() != null;

  void _add(Element element) {
    final place = placeOf(element), box = element.renderObject;
    if (place != null && place.height > _page && box is RenderBox) {
      _lists.add((element: element, place: place, box: box));
    }
  }

  void _look(Element element) {
    if (hidden(element) || _isControl(element.widget)) return;
    if (element is RenderObjectElement && _current(element)) {
      final render = element.renderObject;
      if (render is TopFade) _add(element);
      if (render is RenderParagraph) {
        final words = render.text.toPlainText().trim();
        final place = placeOf(element);
        if (words.isNotEmpty && place != null && _seen(element) > _standing) {
          titles.add((element: element, title: (words: words, place: place)));
        }
      }
    }
    element.visitChildren(_look);
  }

  bool _within(Element element, Element list) {
    var found = false;
    element.visitAncestorElements((above) => !(found = above == list));
    return found;
  }

  List<String> through({required bool light}) => [
    for (final (:element, :place, :box) in _lists)
      for (final one in titles)
        if (one.title.place.center.dy < place.top + _bar &&
            place.contains(one.title.place.center) &&
            ModalRoute.of(one.element) == ModalRoute.of(element) &&
            !_within(one.element, element))
          ?_told(one.title, box, light),
  ];

  String? _told(Title title, RenderBox list, bool light) {
    var covered = 0.0;
    if (list case final TopFade fade) {
      if (fade.scrolled < TopVeil.arrives) return null;
      final down = list.globalToLocal(title.place.bottomCenter).dy;
      covered = TopVeil.alone * fade.coverAt(down);
    }
    final seen = lettersThrough(covered, light: light);
    if (seen <= faintest) return null;
    final span = '${title.place.top.round()} to ${title.place.bottom.round()}';
    return 'letters under "${title.words}" ($span) keep a contrast of '
        '${seen.toStringAsFixed(1)}';
  }
}

Future<void> scrollLists(
  WidgetTester tester,
  double by,
  Future<void> Function() settle,
) async {
  for (final list in tester.stateList<ScrollableState>(
    find.byType(Scrollable).hitTestable(),
  )) {
    final position = list.position;
    if (position.axis != Axis.vertical || !position.hasContentDimensions) {
      continue;
    }
    final up = position.axisDirection == AxisDirection.up;
    final start = up ? position.maxScrollExtent : position.minScrollExtent;
    if (!start.isFinite) continue;
    position.jumpTo(
      (start + (up ? -by : by)).clamp(
        position.minScrollExtent,
        position.maxScrollExtent,
      ),
    );
  }
  await settle();
}
