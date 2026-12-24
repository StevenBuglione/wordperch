import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../press.dart';
import '../typography.dart';
import 'bits.dart';
import 'look.dart';

class NamedText extends StatefulWidget {
  const NamedText(
    this.words,
    this.people,
    this.open, {
    this.size = 19,
    super.key,
  });
  final String words;
  final List<StoryPerson> people;
  final void Function(String id) open;
  final double size;

  @override
  State<NamedText> createState() => _NamedTextState();
}

class _NamedTextState extends State<NamedText> {
  final taps = <TapGestureRecognizer>[];

  void _clear() {
    for (final tap in taps) {
      tap.dispose();
    }
    taps.clear();
  }

  @override
  void dispose() {
    _clear();
    super.dispose();
  }

  List<(int, int, StoryPerson)> get _found {
    final found = <(int, int, StoryPerson)>[];
    for (final person in widget.people) {
      final at = RegExp(
        '\\b(${RegExp.escape(person.name)}|${RegExp.escape(person.short)})\\b',
        caseSensitive: person.kind == StoryKind.person,
      ).firstMatch(widget.words);
      if (at == null) continue;
      if (found.any((f) => at.start < f.$2 && at.end > f.$1)) continue;
      found.add((at.start, at.end, person));
    }
    return found..sort((a, b) => a.$1.compareTo(b.$1));
  }

  @override
  Widget build(BuildContext context) {
    _clear();
    final look = StoryLook.of(context);
    final spans = <InlineSpan>[];
    var at = 0;
    for (final (start, end, person) in _found) {
      final tap = TapGestureRecognizer()..onTap = () => widget.open(person.id);
      taps.add(tap);
      spans
        ..add(TextSpan(text: widget.words.substring(at, start)))
        ..add(
          TextSpan(
            text: widget.words.substring(start, end),
            recognizer: tap,
            style: TextStyle(
              color: look.ink,
              decoration: TextDecoration.underline,
              decorationColor: look.ink.withValues(alpha: .35),
              decorationThickness: 1,
            ),
          ),
        );
      at = end;
    }
    spans.add(TextSpan(text: widget.words.substring(at)));
    return Text.rich(
      TextSpan(
        style: type(
          widget.size,
          book: true,
          color: look.told,
          height: 1.42,
          tracking: -.1,
        ),
        children: spans,
      ),
    );
  }
}

class FaceRow extends StatelessWidget {
  const FaceRow(this.people, this.open, {super.key});
  final List<StoryPerson> people;
  final void Function(String id) open;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    if (people.isEmpty) return const SizedBox.shrink();
    if (people.first.kind != StoryKind.person) {
      return Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final p in people)
            Press(
              p.name,
              () => open(p.id),
              Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: 15,
                  vertical: 11,
                ),
                decoration: BoxDecoration(
                  color: look.raised,
                  borderRadius: BorderRadius.circular(24),
                ),
                child: Text(
                  p.short,
                  style: type(
                    15,
                    weight: FontWeight.w500,
                    color: look.ink,
                    tracking: -.2,
                  ),
                ),
              ),
            ),
        ],
      );
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final p in people)
          SizedBox(
            width: 70.8,
            child: Press(
              p.name,
              () => open(p.id),
              radius: 20,
              Column(
                spacing: 7,
                children: [
                  StoryFace(p, size: 52),
                  Text(
                    p.short,
                    maxLines: 2,
                    textAlign: TextAlign.center,
                    overflow: TextOverflow.ellipsis,
                    style: type(
                      13,
                      weight: FontWeight.w500,
                      color: look.told,
                      tracking: -.1,
                      height: 1.15,
                    ),
                  ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}
