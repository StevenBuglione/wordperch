import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/shelf_player.dart';

import 'page_measure.dart';
import 'phone_tour.dart';

typedef Reachable = ({Rect place, String name, bool main});

const _most = 260.0;

bool _current(Element element) => ModalRoute.of(element)?.isCurrent ?? true;

bool _tapped(Widget widget) => switch (widget) {
  GestureDetector(:final onTap, :final onTapUp, :final onLongPress) =>
    onTap != null || onTapUp != null || onLongPress != null,
  InkResponse(:final onTap) => onTap != null,
  ButtonStyleButton(:final enabled) => enabled,
  Switch(:final onChanged) => onChanged != null,
  EditableText() => true,
  _ => false,
};

String _named(Element element) {
  final words = <String>[];
  void look(Element inner) {
    if (inner.renderObject case final RenderParagraph drawn
        when inner is RenderObjectElement) {
      words.add(drawn.text.toPlainText());
    }
    if (inner.widget case Semantics(
      :final properties,
    ) when properties.label?.isNotEmpty ?? false) {
      words.add(properties.label!);
    }
    inner.visitChildren(look);
  }

  look(element);
  return words.isEmpty ? '${element.widget.runtimeType}' : words.first;
}

class BarClear {
  BarClear(this.tour) : tester = tour.tester;
  final PhoneTour tour;
  final WidgetTester tester;

  Rect? get bar {
    for (final element
        in find
            .byWidgetPredicate((w) => w is ShelfPlayer)
            .hitTestable()
            .evaluate()) {
      if (_current(element)) return placeOf(element);
    }
    return null;
  }

  Future<void> toTheEnd() async {
    for (var round = 0; round < 2; round++) {
      for (final list
          in tester
              .stateList<ScrollableState>(find.byType(Scrollable))
              .toList()) {
        if (!list.mounted || list.position.axis != Axis.vertical) continue;
        if (!_current(list.context as Element)) continue;
        for (var i = 0; i < 60; i++) {
          final position = list.position;
          final end = position.axisDirection == AxisDirection.up
              ? position.minScrollExtent
              : position.maxScrollExtent;
          if ((position.pixels - end).abs() < 1) break;
          position.jumpTo(
            end.isFinite ? end : position.pixels + position.viewportDimension,
          );
          await tour.settle(2);
          if (!list.mounted) break;
        }
      }
    }
  }

  List<Reachable> beneath(Rect bar) {
    final found = <Reachable>[];
    void look(Element element, Rect clip) {
      final widget = element.widget;
      if (hidden(element) || widget is ShelfPlayer) return;
      if (widget
          case IgnorePointer(ignoring: true) ||
              AbsorbPointer(absorbing: true)) {
        return;
      }
      var bounds = clip;
      if (widget is Viewport && widget.clipBehavior != Clip.none) {
        if (placeOf(element) case final place?) bounds = clip.intersect(place);
      }
      if (_tapped(widget) && _current(element)) {
        final place = placeOf(element)?.intersect(bounds);
        if (place != null && place.height < _most) {
          final shared = place.intersect(bar);
          if (shared.width > 1 && shared.height > 1) {
            found.add((
              place: place,
              name: _named(element),
              main: widget is FilledButton,
            ));
          }
        }
      }
      element.visitChildren((inner) => look(inner, bounds));
    }

    final screen = Offset.zero & tester.view.physicalSize;
    tester.binding.rootElement!.visitChildren((e) => look(e, screen));
    return found;
  }
}
