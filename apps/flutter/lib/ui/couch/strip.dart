import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';
import 'bands.dart';
import 'standing.dart';

class CouchStrip extends StatefulWidget {
  const CouchStrip(
    this.letters, {
    required this.go,
    required this.leave,
    required this.name,
    super.key,
  });
  final List<String> letters;
  final ValueChanged<int> go;
  final VoidCallback leave;
  final String name;

  static const wide = 52.0;

  @override
  State<CouchStrip> createState() => CouchStripState();
}

class CouchStripState extends State<CouchStrip> {
  static const _pace = 70, _rests = Duration(milliseconds: 110);
  final _node = FocusNode(debugLabel: 'Letters', skipTraversal: true);
  final _steps = Stopwatch()..start();
  Timer? _wait;
  int _at = 0;

  @override
  void dispose() {
    _wait?.cancel();
    _node.dispose();
    super.dispose();
  }

  void enter(int index) {
    setState(() => _at = index.clamp(0, widget.letters.length - 1));
    _node.requestFocus();
  }

  void _show({required bool quick}) {
    _wait?.cancel();
    if (!quick) return widget.go(_at);
    _wait = Timer(_rests, () => widget.go(_at));
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final quick = event is KeyRepeatEvent;
    if (CouchKeys.sideways(key)) {
      if (key == LogicalKeyboardKey.arrowLeft && !quick) _leave();
      return KeyEventResult.handled;
    }
    if (key == LogicalKeyboardKey.select || key == LogicalKeyboardKey.enter) {
      if (!quick) _leave();
      return KeyEventResult.handled;
    }
    if (!CouchKeys.upright(key)) return KeyEventResult.ignored;
    if (quick && _steps.elapsedMilliseconds < _pace) {
      return KeyEventResult.handled;
    }
    _steps.reset();
    final next = _at + (key == LogicalKeyboardKey.arrowDown ? 1 : -1);
    if (next < 0 || next >= widget.letters.length) {
      return KeyEventResult.handled;
    }
    setState(() => _at = next);
    _show(quick: quick);
    return KeyEventResult.handled;
  }

  void _leave() {
    if (_wait?.isActive ?? false) {
      _wait!.cancel();
      widget.go(_at);
    }
    widget.leave();
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: _node,
    includeSemantics: false,
    onKeyEvent: _key,
    child: ListenableBuilder(
      listenable: _node,
      builder: (context, _) {
        final lit = _node.hasPrimaryFocus;
        return Semantics(
          focusable: true,
          focused: lit,
          label: '${widget.name}, ${widget.letters[_at]}',
          excludeSemantics: true,
          child: Standing(
            lit,
            child: LayoutBuilder(
              builder: (context, box) {
                final each = box.maxHeight / widget.letters.length;
                final size = (each * .74).clamp(12.0, 23.0);
                return Column(
                  children: [
                    for (final (i, letter) in widget.letters.indexed)
                      SizedBox(
                        height: each,
                        child: _letter(
                          context,
                          letter,
                          size,
                          lit: lit && i == _at,
                        ),
                      ),
                  ],
                );
              },
            ),
          ),
        );
      },
    ),
  );

  Widget _letter(
    BuildContext context,
    String letter,
    double size, {
    required bool lit,
  }) => OverflowBox(
    minHeight: 0,
    minWidth: 0,
    maxHeight: CouchStrip.wide,
    maxWidth: CouchStrip.wide,
    child: Container(
      width: lit ? CouchStrip.wide : null,
      height: lit ? CouchStrip.wide : null,
      alignment: Alignment.center,
      decoration: lit
          ? BoxDecoration(
              color: Tones.focused.canvas,
              shape: BoxShape.circle,
              boxShadow: const [
                BoxShadow(
                  color: Color(0x8c000000),
                  blurRadius: 24,
                  offset: Offset(0, 10),
                ),
              ],
            )
          : null,
      child: MediaQuery.withNoTextScaling(
        child: text(
          letter,
          lit ? 30 : size,
          weight: lit ? FontWeight.w700 : FontWeight.w600,
          color: lit
              ? Tones.focused.ink
              : Tones.of(context).ink.withValues(alpha: .66),
        ),
      ),
    ),
  );
}
