import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'i18n/language.dart';
import 'page_tone.dart';
import 'passage_tools.dart';

class PickedTools extends StatelessWidget {
  const PickedTools({
    required this.tools,
    required this.ink,
    required this.paper,
    required this.margins,
    required this.placed,
    required this.close,
    required this.note,
    this.lookUp,
    this.over,
    super.key,
  });
  final List<PassageAction> tools;
  final Color ink, paper;
  final EdgeInsets margins;
  final Alignment placed;
  final VoidCallback close, note;
  final VoidCallback? lookUp;
  final Rect? over;

  @override
  Widget build(BuildContext context) => switch (over) {
    final words? when tools.isNotEmpty => CustomSingleChildLayout(
      delegate: OverWords(words),
      child: PassageTools(tools, ink, close),
    ),
    _ => _within(context),
  };

  Widget _within(BuildContext context) => Padding(
    padding: margins,
    child: tools.isNotEmpty
        ? Align(alignment: placed, child: PassageTools(tools, ink, close))
        : Align(
            alignment: Alignment.bottomCenter,
            child: ToneScope(
              pageControlsTone(context, paper),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (lookUp case final lookUp?)
                    circle(
                      context.words.clientLookUp,
                      Icons.menu_book_outlined,
                      lookUp,
                    ),
                  action(context.words.clientAddNote, Icons.edit_note, note),
                ],
              ),
            ),
          ),
  );
}

class OverWords extends SingleChildLayoutDelegate {
  const OverWords(this.words);
  final Rect words;

  static const _line = 24.0, _edge = 12.0;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen().deflate(const EdgeInsets.symmetric(horizontal: 24));

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final left = words.center.dx - childSize.width / 2;
    final above = words.top - _line - childSize.height;
    final below = words.bottom + _line;
    final last = size.height - childSize.height - _edge;
    return Offset(
      left.clamp(_edge, math.max(_edge, size.width - childSize.width - _edge)),
      (above >= _edge ? above : below).clamp(_edge, math.max(_edge, last)),
    );
  }

  @override
  bool shouldRelayout(OverWords old) => old.words != words;
}
