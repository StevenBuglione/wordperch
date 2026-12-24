import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'page_measure.dart';

typedef Look = ({
  String kind,
  String value,
  String what,
  String owner,
  Rect place,
});

String _short(double value) =>
    value.toStringAsFixed(1).replaceFirst(RegExp(r'\.0$'), '');

String _hex(Color color) => color.toARGB32().toRadixString(16).padLeft(8, '0');

class PageLook {
  PageLook(this.tester) {
    _screen = Offset.zero & tester.view.physicalSize;
    tester.binding.rootElement!.visitChildren((e) => _visit(e, false));
  }

  final WidgetTester tester;
  late final Rect _screen;
  final found = <Look>[];

  static final _json = InspectorSerializationDelegate(
    service: WidgetInspectorService.instance,
  );

  static String? _place(Widget widget) {
    if (!debugIsWidgetLocalCreation(widget)) return null;
    final json = widget.toDiagnosticsNode().toJsonMap(_json);
    final made = json['creationLocation'];
    if (made is! Map) return null;
    final file = '${made['file']}'.split('/apps/flutter/').last;
    return file.startsWith('lib/') ? '$file:${made['line']}' : null;
  }

  static const _shared = {'lib/ui/typography.dart', 'lib/ui/press.dart'};

  String _owner(Element element) {
    String? place;
    bool look(Element ancestor) {
      final made = _place(ancestor.widget);
      if (made == null || _shared.contains(made.split(':').first)) return true;
      place = made;
      return false;
    }

    if (look(element)) element.visitAncestorElements(look);
    return place ?? '';
  }

  void _add(Element element, String kind, String value, String what) {
    final place = placeOf(element);
    if (place == null || !_screen.overlaps(place)) return;
    if (!(ModalRoute.of(element)?.isCurrent ?? true)) return;
    found.add((
      kind: kind,
      value: value,
      what: what,
      owner: _owner(element),
      place: place,
    ));
  }

  void _corner(Element element, BorderRadiusGeometry? round) {
    final place = placeOf(element);
    if (round == null || place == null) return;
    final radii = round.resolve(TextDirection.ltr);
    final most = [
      radii.topLeft.x,
      radii.topRight.x,
      radii.bottomLeft.x,
      radii.bottomRight.x,
    ].reduce((a, b) => a > b ? a : b);
    final side = place.shortestSide;
    if (most == 0 || side < 24) return;
    if (most >= side / 2 - .5) return;
    _add(element, 'corner', _short(most), '${place.size}');
  }

  void _visit(Element element, bool glass) {
    if (hidden(element)) return;
    final widget = element.widget;
    if (widget is PlainCover || widget is ModalBarrier) return;
    final within = glass || widget is GlassSurface;
    switch (widget) {
      case RichText(:final text):
        text.visitChildren((span) {
          if (span is TextSpan && (span.text ?? '').trim().isNotEmpty) {
            final style = span.style ?? text.style;
            final family = style?.fontFamily ?? '';
            if (!family.contains('Icons') && !family.contains('Symbol')) {
              final words = span.text!.trim();
              _add(
                element,
                'words',
                '${_short(style?.fontSize ?? 14)} '
                    'w${style?.fontWeight?.value ?? 400} '
                    '${family.contains('News') ? 'book' : 'interface'}',
                words.length > 28 ? words.substring(0, 28) : words,
              );
              if (style?.color case final color?) {
                _add(element, 'ink', _hex(color), words.split('\n').first);
              }
            }
          }
          return true;
        });
      case DecoratedBox(:final BoxDecoration decoration):
        _corner(element, decoration.borderRadius);
        if (decoration.color case final color? when color.a > 0 && !within) {
          _add(element, 'fill', _hex(color), '');
        }
      case DecoratedBox(:final ShapeDecoration decoration):
        _shape(element, decoration.shape);
      case ClipRRect(:final borderRadius):
        _corner(element, borderRadius);
      case ClipRSuperellipse(:final borderRadius):
        _corner(element, borderRadius);
      case PhysicalShape(:final ShapeBorderClipper clipper):
        _shape(element, clipper.shape);
      default:
    }
    element.visitChildren((child) => _visit(child, within));
  }

  void _shape(Element element, ShapeBorder shape) =>
      _corner(element, switch (shape) {
        RoundedRectangleBorder(:final borderRadius) => borderRadius,
        RoundedSuperellipseBorder(:final borderRadius) => borderRadius,
        ContinuousRectangleBorder(:final borderRadius) => borderRadius,
        _ => null,
      });
}
