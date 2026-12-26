import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/composer/dock.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

typedef Piece = ({Rect place, String name, bool scrolls});

Rect? placeOf(Element element) {
  final box = element.findRenderObject();
  if (box is! RenderBox || !box.attached || !box.hasSize) return null;
  final place = MatrixUtils.transformRect(
    box.getTransformTo(null),
    Offset.zero & box.size,
  );
  return place.isFinite ? place : null;
}

String? _drawn(Element element) {
  final render = element.renderObject;
  return switch (render) {
    RenderParagraph() => switch (render.text.toPlainText().trim()) {
      '' => null,
      final words => '"${words.split('\n').first}"',
    },
    RenderEditable() => 'a text field',
    RenderImage(:final image) when image != null => 'a picture',
    _ => null,
  };
}

bool hidden(Element element) => switch (element.widget) {
  TickerMode(enabled: false) ||
  Offstage(offstage: true) ||
  Visibility(visible: false) => true,
  Opacity(:final opacity) => opacity < .02,
  FadeTransition(:final opacity) => opacity.value < .02,
  AnimatedOpacity(:final opacity) => opacity < .02,
  _ => false,
};

bool _isBottomBar(Widget widget) =>
    widget is ScrollingPhoneBar || widget is ChatDock;

bool _isBar(Widget widget) =>
    _isBottomBar(widget) || widget is SettingsHeading || widget is AppBar;

bool _isHeld(Widget widget) =>
    widget is PinnedHeaderSliver || widget is SliverPersistentHeader;

bool paintsOver(Widget widget) => switch (widget) {
  ColoredBox(:final color) => color.a > 0,
  DecoratedBox() || BackdropFilter() || ShaderMask() || RawImage() => true,
  PhysicalModel(:final color) || PhysicalShape(:final color) => color.a > 0,
  CustomPaint(:final painter, :final foregroundPainter) =>
    painter != null || foregroundPainter != null,
  _ => false,
};

class PageMeasure {
  PageMeasure(this.tester) {
    _screen = Offset.zero & tester.view.physicalSize;
    scroll = _mainScroll();
    tester.binding.rootElement!.visitChildren(
      (element) => _visit(element, bar: false, inside: false, clip: _screen),
    );
  }

  final WidgetTester tester;
  late final Rect _screen;
  late final Element? scroll;
  final content = <Piece>[], bars = <Piece>[];
  final bands = <String>[];
  var _above = false;
  final kinds = <String>{};

  static bool _current(Element element) =>
      ModalRoute.of(element)?.isCurrent ?? true;

  Element? _mainScroll() {
    Element? largest;
    var area = 0.0;
    void look(Element element) {
      if (hidden(element)) return;
      if (element.widget case Scrollable(:final axisDirection)
          when axisDirectionToAxis(axisDirection) == Axis.vertical &&
              _current(element)) {
        final place = placeOf(element);
        final seen = place != null && place.overlaps(_screen)
            ? place.intersect(_screen)
            : Rect.zero;
        final size = seen.width * seen.height;
        if (size > area && seen.height >= 80) {
          area = size;
          largest = element;
        }
      }
      element.visitChildren(look);
    }

    tester.binding.rootElement!.visitChildren(look);
    return largest;
  }

  ScrollPosition? get position => switch (scroll) {
    final StatefulElement element =>
      (element.state as ScrollableState).position,
    _ => null,
  };

  AxisDirection? get direction => switch (scroll?.widget) {
    Scrollable(:final axisDirection) => axisDirection,
    _ => null,
  };

  Rect? get page {
    Rect? place;
    scroll?.visitAncestorElements((element) {
      if (element.widget is! Scaffold) return true;
      place = placeOf(element);
      return false;
    });
    return place;
  }

  bool get wholePage => switch (scroll) {
    final element? => ModalRoute.of(element)?.opaque ?? true,
    _ => false,
  };

  bool get unclipped {
    var free = false;
    void look(Element element) {
      switch (element.widget) {
        case Viewport(:final clipBehavior):
          free = clipBehavior == Clip.none;
        case SingleChildScrollView(:final clipBehavior):
          free = clipBehavior == Clip.none;
        default:
          element.visitChildren(look);
      }
    }

    scroll?.visitChildren(look);
    final view = scroll?.findAncestorWidgetOfExactType<SingleChildScrollView>();
    return free || view?.clipBehavior == Clip.none;
  }

  bool _isGlass(Element element) =>
      element.widget is GlassSurface ||
      element.findAncestorWidgetOfExactType<GlassSurface>() != null;

  void _band(Element element, Widget widget) {
    if (!paintsOver(widget) || !_current(element)) return;
    final place = placeOf(element);
    if (place == null || !_screen.overlaps(place)) return;
    if (place.width < _screen.width - 32) return;
    if (place.top < 110 || place.bottom > _screen.bottom - 110) {
      bands.add('${widget.runtimeType} at $place');
    }
  }

  void _visit(
    Element element, {
    required bool bar,
    required bool inside,
    required Rect clip,
  }) {
    if (hidden(element)) return;
    final widget = element.widget;
    if (widget is ModalBarrier) return;
    kinds.add('${widget.runtimeType}'.split('<').first);
    var held = bar || _isBar(widget) || (inside && _isHeld(widget));
    if (!inside && widget is GlassSurface) held = true;
    final within = inside || element == scroll;
    if (_above && !within && !_isGlass(element)) _band(element, widget);
    if (element == scroll) {
      _above = true;
      held = false;
    }
    var bounds = clip;
    if (widget is Viewport ||
        widget is ShrinkWrappingViewport ||
        widget is SingleChildScrollView) {
      if (placeOf(element) case final place?) bounds = clip.intersect(place);
    }
    final cover = widget is PlainCover;
    if (element is RenderObjectElement || cover) {
      final name = cover ? 'a picture' : _drawn(element);
      final place = name == null ? null : placeOf(element);
      if (name != null && place != null && _current(element)) {
        final seen = place.intersect(bounds);
        if (seen.width > 1 && seen.height > 1) {
          (held ? bars : content).add((
            place: seen,
            name: name,
            scrolls: inside && !held,
          ));
        }
      }
      if (held && (widget is DecoratedBox || widget is Container)) {
        final box = placeOf(element)?.intersect(clip);
        if (box != null &&
            box.height > 0 &&
            box.width < _screen.width * .5 &&
            _current(element)) {
          bars.add((place: box, name: 'a button', scrolls: false));
        }
      }
    }
    if (cover) return;
    element.visitChildren(
      (child) => _visit(child, bar: held, inside: within, clip: bounds),
    );
  }
}
