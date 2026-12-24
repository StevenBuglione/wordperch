import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'symbol_pen.dart';

abstract class SymbolPaint extends CustomPainter {
  SymbolPaint({this.weight, super.repaint});
  final SymbolWeight? weight;
  SymbolWeight _beside = SymbolWeight.regular;

  SymbolWeight get drawn => weight ?? _beside;
}

class SymbolCanvas extends CustomPaint {
  const SymbolCanvas({
    required SymbolPaint super.painter,
    required super.size,
    super.key,
  });

  @override
  RenderCustomPaint createRenderObject(BuildContext context) =>
      _RenderSymbol(painter: painter, preferredSize: size);
}

class _RenderSymbol extends RenderCustomPaint {
  _RenderSymbol({super.painter, super.preferredSize});

  @override
  void paint(PaintingContext context, Offset offset) {
    if (painter case final SymbolPaint symbol when symbol.weight == null) {
      symbol._beside = labelWeight(this);
    }
    super.paint(context, offset);
  }
}

const _rowReach = 3.0;

SymbolWeight labelWeight(RenderBox symbol) {
  final reach = symbol.size.height * _rowReach;
  RenderObject? at = symbol.parent;
  while (at != null && at is! RenderPointerListener) {
    if (at is RenderFlex) {
      if (at.size.height > reach) break;
      final label = _labelIn(at);
      if (label != null) return _matching(label);
    }
    at = at.parent;
  }
  return SymbolWeight.regular;
}

FontWeight? _labelIn(RenderObject object) {
  if (object is RenderParagraph) {
    final style = object.text.style;
    final drawsIcon = style?.fontFamily?.contains('MaterialIcons') ?? false;
    return drawsIcon ? null : style?.fontWeight ?? FontWeight.w400;
  }
  FontWeight? found;
  object.visitChildren((child) => found ??= _labelIn(child));
  return found;
}

SymbolWeight _matching(FontWeight label) => switch (label.value) {
  >= 600 => SymbolWeight.semibold,
  >= 500 => SymbolWeight.medium,
  _ => SymbolWeight.regular,
};
