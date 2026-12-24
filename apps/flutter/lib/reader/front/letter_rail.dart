import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../i18n/language.dart';

const railLetters = [
  'A',
  'B',
  'C',
  'D',
  'E',
  'F',
  'G',
  'H',
  'I',
  'J',
  'K',
  'L',
  'M',
  'N',
  'O',
  'P',
  'Q',
  'R',
  'S',
  'T',
  'U',
  'V',
  'W',
  'X',
  'Y',
  'Z',
  '#',
];

class LetterRail extends StatefulWidget {
  const LetterRail(this.jump, {this.step = 15, super.key});
  final ValueChanged<String> jump;
  final double step;

  @override
  State<LetterRail> createState() => _LetterRailState();
}

class _LetterRailState extends State<LetterRail> {
  static const _bubble = 76.0;
  int _at = 0;
  bool _held = false;

  void _touch(double y) =>
      _go((y / widget.step).floor().clamp(0, railLetters.length - 1));

  void _go(int next) {
    if (_held && next == _at) return;
    setState(() {
      _held = true;
      _at = next;
    });
    Haptics.selection();
    widget.jump(railLetters[next]);
  }

  void _by(int step) {
    _go((_at + step).clamp(0, railLetters.length - 1));
    _release();
  }

  void _release() => setState(() => _held = false);

  @override
  Widget build(BuildContext context) => MediaQuery.withNoTextScaling(
    child: Semantics(
      slider: true,
      label: context.words.libraryLetters,
      value: railLetters[_at],
      increasedValue: railLetters[math.min(_at + 1, railLetters.length - 1)],
      decreasedValue: railLetters[math.max(_at - 1, 0)],
      onIncrease: () => _by(1),
      onDecrease: () => _by(-1),
      excludeSemantics: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onVerticalDragDown: (touch) => _touch(touch.localPosition.dy),
        onVerticalDragUpdate: (touch) => _touch(touch.localPosition.dy),
        onVerticalDragEnd: (_) => _release(),
        onVerticalDragCancel: _release,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            BesideGlass(_Letters(widget.step)),
            PositionedDirectional(
              end: 58,
              top: (_at + .5) * widget.step - _bubble / 2,
              child: IgnorePointer(
                child: FadedGlass.towards(
                  _held ? 1 : 0,
                  duration: motion(context, 120),
                  child: GlassSurface(
                    child: SizedBox.square(
                      dimension: _bubble,
                      child: Center(
                        child: text(
                          railLetters[_at],
                          38,
                          weight: FontWeight.w600,
                          color: Tones.of(context).ink,
                          height: 1,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

class _Letters extends StatelessWidget {
  const _Letters(this.step);
  final double step;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.only(start: 14, end: 3),
    child: Column(
      children: [
        for (final letter in railLetters)
          SizedBox(
            height: step,
            width: 14,
            child: Center(
              child: text(
                letter,
                math.min(11, step - 3),
                weight: FontWeight.w600,
                color: Tones.of(context).accent,
                height: 1,
              ),
            ),
          ),
      ],
    ),
  );
}
