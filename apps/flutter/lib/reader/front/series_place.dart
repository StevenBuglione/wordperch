import 'package:flutter/widgets.dart';

import 'series_order.dart';

class SeriesPlace extends StatelessWidget {
  const SeriesPlace(this.volume, {required this.child, super.key});
  final SeriesVolume volume;
  final Widget child;

  static final awaited = ValueNotifier<String?>(null);

  static bool shownIn(BuildContext within) =>
      _where(within, (_) => true) != null;

  static Element? find(BuildContext within, {String? book, num? number}) =>
      _where(
        within,
        (volume) =>
            book != null && volume.book?.id == book ||
            number != null && volume.number == number,
      );

  static Element? _where(
    BuildContext within,
    bool Function(SeriesVolume volume) fits,
  ) {
    Element? found;
    void look(Element element) {
      if (found != null) return;
      final widget = element.widget;
      if (widget is SeriesPlace && fits(widget.volume)) {
        if (rectOf(element) != null) found = element;
        return;
      }
      element.visitChildElements(look);
    }

    within.visitChildElements(look);
    return found;
  }

  static Rect? rectOf(BuildContext place) {
    final box = place.mounted ? place.findRenderObject() : null;
    return box is RenderBox && box.attached && box.hasSize
        ? box.localToGlobal(Offset.zero) & box.size
        : null;
  }

  static Rect? onScreen(BuildContext within, {String? book, num? number}) =>
      switch (find(within, book: book, number: number)) {
        final place? => rectOf(place),
        null => null,
      };

  @override
  Widget build(BuildContext context) => AwaitedCover(volume.book?.id, child);
}

class AwaitedCover extends StatelessWidget {
  const AwaitedCover(this.book, this.child, {super.key});
  final String? book;
  final Widget child;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: SeriesPlace.awaited,
    child: child,
    builder: (context, flying, child) => Visibility.maintain(
      visible: flying == null || flying != book,
      child: child!,
    ),
  );
}
