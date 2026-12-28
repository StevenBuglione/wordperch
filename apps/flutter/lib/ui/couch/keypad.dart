import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bands.dart';
import 'keeper.dart';
import 'key_pace.dart';
import 'keypad_plan.dart';
import 'press.dart';
import 'standing.dart';

class CouchKeypad extends StatefulWidget {
  const CouchKeypad({
    required this.write,
    required this.erase,
    required this.clear,
    required this.words,
    this.letters = KeypadPlan.plain,
    super.key,
  });
  final ValueChanged<String> write;
  final VoidCallback erase, clear;
  final ({String space, String erase, String clear}) words;
  final String letters;

  static const size = Size(442, 520);

  @override
  State<CouchKeypad> createState() => CouchKeypadState();
}

class CouchKeypadState extends State<CouchKeypad> {
  static const _pace = 90;
  final _node = FocusNode(debugLabel: 'Keypad');
  final _steps = KeyPace();
  bool _digits = false;
  int _held = 0;
  late var _plan = KeypadPlan(digits: _digits, letters: widget.letters);
  late KeypadCap _at = _plan.first;
  late double _line = _at.column;

  bool get here => _node.hasPrimaryFocus;
  bool get onEdge => _plan.edge(_at);
  void enter() => _node.requestFocus();

  @override
  void initState() {
    super.initState();
    _node.addListener(_changed);
    FocusKeeper.want(_node);
  }

  @override
  void didUpdateWidget(CouchKeypad oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.letters == widget.letters) return;
    _plan = KeypadPlan(digits: _digits, letters: widget.letters);
    _at = _plan.caps.firstWhere(
      (cap) => cap.act == _at.act && cap.name == _at.name,
      orElse: () => _plan.first,
    );
    _line = _at.column;
  }

  @override
  void dispose() {
    _steps.dispose();
    FocusKeeper.forget(_node);
    _node.dispose();
    super.dispose();
  }

  void _changed() => setState(() {});

  void _land(KeypadCap cap, {bool keepLine = false}) => setState(() {
    if (cap.act case KeypadAct.letters || KeypadAct.numbers) {
      _digits = cap.act == KeypadAct.numbers;
      _plan = KeypadPlan(digits: _digits, letters: widget.letters);
    }
    _at = cap;
    if (!keepLine) _line = cap.column;
  });

  void _press(KeypadCap cap) => switch (cap.act) {
    KeypadAct.write => widget.write(cap.name),
    KeypadAct.space => widget.write(' '),
    KeypadAct.erase => widget.erase(),
    KeypadAct.clear => widget.clear(),
    KeypadAct.letters || KeypadAct.numbers => _land(cap),
  };

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (OkKey.keys.contains(key)) {
      if (event is KeyDownEvent) {
        _held = 0;
        _press(_at);
      } else if (event is KeyRepeatEvent &&
          _at.act == KeypadAct.erase &&
          ++_held % 3 > 0) {
        widget.erase();
      }
      return KeyEventResult.handled;
    }
    if (!CouchKeys.moves(event)) return KeyEventResult.ignored;
    if (key == LogicalKeyboardKey.backspace) {
      widget.erase();
      return KeyEventResult.handled;
    }
    if (!CouchKeys.sideways(key) && !CouchKeys.upright(key)) {
      return _typed(event);
    }
    final again = event is KeyRepeatEvent;
    if (!again) _steps.begin(_pace);
    if (again && !_steps.step(_pace)) return KeyEventResult.handled;
    if (CouchKeys.sideways(key)) {
      final next = _plan.beside(
        _at,
        right: key == LogicalKeyboardKey.arrowRight,
      );
      if (next != null) {
        _land(next);
        return KeyEventResult.handled;
      }
    } else {
      final next = _plan.beyond(
        _at,
        _line,
        down: key == LogicalKeyboardKey.arrowDown,
        digits: _digits,
      );
      if (next != null) {
        _land(next, keepLine: true);
        return KeyEventResult.handled;
      }
    }
    return again ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  KeyEventResult _typed(KeyEvent event) {
    final letter = event.character;
    if (letter == null ||
        letter.isEmpty ||
        letter.codeUnits.any((unit) => unit < 32 || unit == 127)) {
      return KeyEventResult.ignored;
    }
    widget.write(letter);
    return KeyEventResult.handled;
  }

  String _name(KeypadCap cap) => switch (cap.act) {
    KeypadAct.space => widget.words.space,
    KeypadAct.erase => widget.words.erase,
    KeypadAct.clear => widget.words.clear,
    _ => cap.name,
  };

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.15,
    child: Focus(
      focusNode: _node,
      includeSemantics: false,
      onKeyEvent: _key,
      child: SizedBox.fromSize(
        size: CouchKeypad.size,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned(
              left: 2,
              top: 0,
              width: 430,
              height: 66,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(33),
                  border: Border.all(color: const Color(0x38000000), width: 2),
                ),
              ),
            ),
            for (final cap in _plan.caps)
              Positioned.fromRect(rect: cap.place, child: _cap(context, cap)),
          ],
        ),
      ),
    ),
  );

  Widget _cap(BuildContext context, KeypadCap cap) {
    final lit = here && cap == _at;
    final chosen = cap.act == (_digits ? KeypadAct.numbers : KeypadAct.letters);
    final ink = Tones.of(context).ink;
    final radius = cap.act == KeypadAct.write ? 16.0 : cap.place.height / 2;
    final color = lit
        ? Tones.focused.ink
        : chosen
        ? ink
        : ink.withValues(alpha: cap.act == KeypadAct.write ? .66 : .7);
    return Semantics(
      button: true,
      label: _name(cap),
      focusable: true,
      focused: lit,
      selected: chosen,
      excludeSemantics: true,
      onTap: () => _tap(cap),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => _tap(cap),
        child: Standing(
          lit,
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: lit
                  ? Colors.white
                  : chosen
                  ? ink.withValues(alpha: .17)
                  : null,
              borderRadius: BorderRadius.circular(radius),
              boxShadow: lit
                  ? const [
                      BoxShadow(
                        color: Color(0x80000000),
                        blurRadius: 30,
                        offset: Offset(0, 12),
                      ),
                    ]
                  : null,
            ),
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: cap.act == KeypadAct.erase
                  ? WpGlyph(Icons.backspace_outlined, size: 42, color: color)
                  : text(
                      switch (cap.act) {
                        KeypadAct.space ||
                        KeypadAct.clear => _name(cap).toUpperCase(),
                        _ => cap.name,
                      },
                      switch (cap.act) {
                        KeypadAct.write => 46,
                        KeypadAct.space || KeypadAct.clear => 27,
                        _ => 23,
                      },
                      weight: lit || chosen
                          ? FontWeight.w600
                          : cap.act == KeypadAct.write
                          ? FontWeight.w400
                          : FontWeight.w500,
                      color: color,
                      lines: 1,
                    ),
            ),
          ),
        ),
      ),
    );
  }

  void _tap(KeypadCap cap) {
    enter();
    _land(cap);
    _press(cap);
  }
}
