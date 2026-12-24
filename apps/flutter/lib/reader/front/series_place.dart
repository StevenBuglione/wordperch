import 'package:flutter/widgets.dart';

import 'series_order.dart';

class SeriesPlace extends StatelessWidget {
  const SeriesPlace(this.volume, {required this.child, super.key});
  final SeriesVolume volume;
  final Widget child;

  static Rect? onScreen(BuildContext within, {String? book, num? number}) {
    Rect? found;
    void look(Element element) {
      if (found != null) return;
      final widget = element.widget;
      if (widget is SeriesPlace &&
          (book != null && widget.volume.book?.id == book ||
              number != null && widget.volume.number == number)) {
        final box = element.renderObject;
        if (box is RenderBox && box.attached && box.hasSize) {
          found = box.localToGlobal(Offset.zero) & box.size;
        }
        return;
      }
      element.visitChildElements(look);
    }

    within.visitChildElements(look);
    return found;
  }

  @override
  Widget build(BuildContext context) => child;
}
