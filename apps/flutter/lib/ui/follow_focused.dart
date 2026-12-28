import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

typedef PlaceOf = int? Function(Key key);

void followFocused(
  BuildContext list,
  PlaceOf placeOf,
  double Function(int index) startOf, {
  double Function(int index)? startedAt,
}) {
  final focus = FocusManager.instance;
  final focused = focus.primaryFocus?.context;
  if (focused == null ||
      !focused.mounted ||
      focus.highlightMode != FocusHighlightMode.traditional) {
    return;
  }
  int? to;
  RenderBox? tile;
  var inside = false;
  focused.visitAncestorElements((above) {
    if (above == list) {
      inside = true;
      return false;
    }
    if (above.widget.key case final key? when to == null) to = placeOf(key);
    if (tile == null) {
      final box = above.renderObject;
      if (box is RenderBox &&
          box.parentData is SliverMultiBoxAdaptorParentData) {
        tile = box;
      }
    }
    return true;
  });
  final box = tile, place = to;
  if (!inside || box == null || place == null || !box.hasSize) return;
  final cell = box.parentData! as SliverMultiBoxAdaptorParentData;
  final from = cell.index;
  final viewport = RenderAbstractViewport.maybeOf(box);
  if (from == null || from == place || viewport == null) return;
  final position = Scrollable.of(focused).position;
  final shift = startOf(place) - (startedAt ?? startOf)(from);
  final start = viewport.getOffsetToReveal(box, 0).offset + shift;
  final end = viewport.getOffsetToReveal(box, 1).offset + shift;
  if (start < position.pixels || end > position.pixels) {
    position.correctBy(shift);
  }
}
