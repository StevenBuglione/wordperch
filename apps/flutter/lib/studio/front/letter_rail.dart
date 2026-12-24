import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../../ui/scroll_value.dart';
import 'pieces.dart';

const _alphabet = [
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

class LetteredList extends StatefulWidget {
  const LetteredList({
    required this.heading,
    required this.lead,
    required this.groups,
    required this.scroll,
    this.railAfter,
    this.railTop = 190,
    super.key,
  });
  final Widget heading;
  final List<Widget> lead;
  final Map<String, List<Widget>> groups;
  final ScrollController? scroll;
  final double? railAfter;
  final double railTop;

  static const enough = 20;
  bool get lettered =>
      groups.values.fold(0, (sum, rows) => sum + rows.length) >= enough;

  @override
  State<LetteredList> createState() => _LetteredListState();
}

class _LetteredListState extends State<LetteredList> {
  final _marks = <String, GlobalKey>{};

  void _jump(String letter) {
    final scroll = widget.scroll;
    if (scroll == null || widget.groups.isEmpty) return;
    final from = _alphabet.indexOf(letter);
    final present = _alphabet.where(widget.groups.containsKey);
    final target = present.firstWhere(
      (one) => _alphabet.indexOf(one) >= from,
      orElse: () => present.last,
    );
    final header = _marks[target]?.currentContext?.findRenderObject();
    if (header == null) return;
    final top = PhoneChrome.statusOf(context) + 46;
    final offset = RenderAbstractViewport.of(
      header,
    ).getOffsetToReveal(header, 0).offset;
    scroll.jumpTo((offset - top).clamp(0.0, scroll.position.maxScrollExtent));
  }

  @override
  Widget build(BuildContext context) {
    final rail = LetterRail(_jump);
    final scroll = widget.scroll;
    return Stack(
      children: [
        ReachTop(
          heading: widget.heading,
          (context, status) => ListView(
            controller: scroll,
            clipBehavior: Clip.none,
            scrollCacheExtent: const ScrollCacheExtent.pixels(100000),
            padding: EdgeInsets.only(
              top: status,
              bottom: PhoneChrome.clearanceOf(context) + 24,
            ),
            children: [
              ...widget.lead,
              for (final MapEntry(:key, :value) in widget.groups.entries) ...[
                if (widget.lettered)
                  KeyedSubtree(
                    key: _marks[key] ??= GlobalKey(),
                    child: Letter(key),
                  ),
                ...value,
              ],
            ],
          ),
        ),
        if (widget.lettered)
          PositionedDirectional(
            end: 0,
            top: widget.railTop,
            child: switch ((widget.railAfter, scroll)) {
              (final after?, final moving?) => ScrollValue<bool>(
                source: moving,
                read: () =>
                    moving.positions.length == 1 && moving.offset > after,
                child: rail,
                builder: (_, here, child) => IgnorePointer(
                  ignoring: !here,
                  child: FadedGlass.towards(
                    here ? 1 : 0,
                    duration: motion(context, 180),
                    child: child!,
                  ),
                ),
              ),
              _ => rail,
            },
          ),
      ],
    );
  }
}

class LetterRail extends StatefulWidget {
  const LetterRail(this.jump, {super.key});
  final ValueChanged<String> jump;

  @override
  State<LetterRail> createState() => _LetterRailState();
}

class _LetterRailState extends State<LetterRail> {
  static const _step = 15.0, _bubble = 76.0;
  int _at = 0;
  bool _held = false;

  void _touch(double y) {
    final next = (y / _step).floor().clamp(0, _alphabet.length - 1);
    if (_held && next == _at) return;
    setState(() {
      _held = true;
      _at = next;
    });
    Haptics.select();
    widget.jump(_alphabet[next]);
  }

  void _step1(int by) =>
      _touch(((_at + by).clamp(0, _alphabet.length - 1) + .5) * _step);

  void _release() => setState(() => _held = false);

  @override
  Widget build(BuildContext context) => MediaQuery.withNoTextScaling(
    child: Semantics(
      slider: true,
      label: 'Letters',
      value: _alphabet[_at],
      increasedValue: _alphabet[math.min(_at + 1, _alphabet.length - 1)],
      decreasedValue: _alphabet[math.max(_at - 1, 0)],
      onIncrease: () {
        _step1(1);
        _release();
      },
      onDecrease: () {
        _step1(-1);
        _release();
      },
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
            BesideGlass(
              Padding(
                padding: const EdgeInsetsDirectional.only(start: 14, end: 3),
                child: Column(
                  children: [
                    for (final letter in _alphabet)
                      SizedBox(
                        height: _step,
                        width: 14,
                        child: Center(
                          child: text(
                            letter,
                            11,
                            weight: FontWeight.w600,
                            color: Tones.of(context).accent,
                            height: 1,
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
            PositionedDirectional(
              end: 58,
              top: (_at + .5) * _step - _bubble / 2,
              child: IgnorePointer(
                child: FadedGlass.towards(
                  _held ? 1 : 0,
                  duration: motion(context, 120),
                  child: GlassSurface(
                    child: SizedBox.square(
                      dimension: _bubble,
                      child: Center(
                        child: text(
                          _alphabet[_at],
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

class Letter extends StatelessWidget {
  const Letter(this.letter, {super.key});
  final String letter;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(pageEdge, 18, pageEdge, 2),
    child: Semantics(
      header: true,
      child: text(letter, 20, weight: FontWeight.w700, color: quiet(context)),
    ),
  );
}
