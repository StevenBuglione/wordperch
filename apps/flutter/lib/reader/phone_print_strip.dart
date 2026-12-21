import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'i18n/language.dart';

class PagePreviews extends ChangeNotifier {
  final _pages = <int, Uint8List>{};
  Uint8List? operator [](int page) => _pages[page];

  void remember(int index, Uint8List bytes) {
    if (_pages.containsKey(index) || bytes.length > 2 << 20) return;
    _pages[index] = bytes;
    while (_pages.length > 9 ||
        _pages.values.fold(0, (sum, data) => sum + data.length) > 6 << 20) {
      final _ = _pages.remove(_pages.keys.first);
    }
    notifyListeners();
  }
}

class PhonePrintStrip extends StatefulWidget {
  const PhonePrintStrip({
    required this.count,
    required this.current,
    required this.previews,
    required this.go,
    super.key,
  });
  final int count, current;
  final PagePreviews previews;
  final ValueChanged<int> go;
  @override
  State<PhonePrintStrip> createState() => _Strip();
}

class _Strip extends State<PhonePrintStrip> {
  int? preview;
  bool focus = false;

  @override
  Widget build(BuildContext context) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final words = context.words;
    final page = preview ?? widget.current;
    final last = widget.count - 1;
    String label(int i) => words.readerOriginalPageOf(i + 1, widget.count);
    void commit(int i) {
      setState(() => preview = null);
      if (i != widget.current) widget.go(i);
    }

    return Semantics(
      slider: true,
      value: label(page),
      focusable: true,
      focused: focus,
      increasedValue: page < last ? label(page + 1) : null,
      decreasedValue: page > 0 ? label(page - 1) : null,
      onIncrease: page < last ? () => commit(page + 1) : null,
      onDecrease: page > 0 ? () => commit(page - 1) : null,
      child: ExcludeSemantics(
        child: Focus(
          onFocusChange: (next) => setState(() => focus = next),
          onKeyEvent: (_, event) {
            if (event is KeyUpEvent) return KeyEventResult.ignored;
            final target = switch (event.logicalKey) {
              LogicalKeyboardKey.arrowLeft => page + (rtl ? 1 : -1),
              LogicalKeyboardKey.arrowRight => page + (rtl ? -1 : 1),
              LogicalKeyboardKey.home => 0,
              LogicalKeyboardKey.end => last,
              _ => null,
            };
            if (target == null) return KeyEventResult.ignored;
            commit(target.clamp(0, last));
            return KeyEventResult.handled;
          },
          child: LayoutBuilder(
            builder: (context, box) {
              final width = box.maxWidth;
              final slots = math.min(widget.count, math.max(1, width ~/ 19));
              final unit = width / slots;
              int hit(double x) =>
                  (((rtl ? width - x : x) / width) * widget.count)
                      .floor()
                      .clamp(0, last);
              void move(double x) => setState(() => preview = hit(x));
              final current = ((page + .5) * slots / widget.count).floor();
              return Listener(
                onPointerCancel: (_) {
                  if (preview != null) setState(() => preview = null);
                },
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapUp: (e) => commit(hit(e.localPosition.dx)),
                  onHorizontalDragStart: (e) => move(e.localPosition.dx),
                  onHorizontalDragUpdate: (e) => move(e.localPosition.dx),
                  onHorizontalDragCancel: () => setState(() => preview = null),
                  onHorizontalDragEnd: (_) => commit(preview ?? widget.current),
                  child: SizedBox(
                    height: 48,
                    child: ListenableBuilder(
                      listenable: widget.previews,
                      builder: (context, _) => Stack(
                        alignment: AlignmentDirectional.centerStart,
                        children: [
                          for (int i = 0; i < slots; i++)
                            PositionedDirectional(
                              start: i * unit,
                              width: unit,
                              child: Center(
                                child: tile(
                                  i == current
                                      ? page
                                      : ((i + .5) * widget.count / slots)
                                            .floor(),
                                  unit,
                                  false,
                                ),
                              ),
                            ),
                          AnimatedPositionedDirectional(
                            start: current * unit,
                            width: unit,
                            duration: preview != null
                                ? Duration.zero
                                : motion(context, 185),
                            curve: curve,
                            child: Center(child: tile(page, unit, true)),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }

  Widget tile(int index, double width, bool active) {
    final bytes = widget.previews[index];
    final h = active ? (preview == null ? 34.0 : 41.0) : 22.0;
    final w = math.min(width - (active ? 0 : 3), h * .71);
    return Container(
      height: h,
      width: w,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(3),
        color: bytes == null ? const Color(0xff48484c) : Colors.white,
        border: active
            ? Border.all(width: 2, color: focus ? phoneTint : Colors.white)
            : null,
        boxShadow: active
            ? const [BoxShadow(color: Colors.black54, blurRadius: 4)]
            : null,
      ),
      clipBehavior: Clip.antiAlias,
      child: bytes == null || preview != null && active
          ? Center(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: text(
                  '${index + 1}',
                  11,
                  bold: true,
                  color: bytes == null ? white : base,
                ),
              ),
            )
          : Image.memory(
              bytes,
              cacheWidth: 64,
              fit: BoxFit.cover,
              excludeFromSemantics: true,
              errorBuilder: (_, _, _) => const SizedBox.shrink(),
            ),
    );
  }
}
