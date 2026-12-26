import 'package:material_ui/material_ui.dart';

import 'named_line.dart';
import 'press.dart';
import 'surfaces.dart';
import 'tokens.dart';
import 'typography.dart';

class QuietQuestion extends StatelessWidget {
  const QuietQuestion(
    this.words,
    this.choices, {
    required this.ink,
    required this.choose,
    required this.stop,
    required this.stopping,
    required this.after,
    this.about,
    this.chosen,
    this.own = _plain,
    super.key,
  });
  final String words, stopping, after;
  final ({String name, String Function(String name) said})? about;
  final List<String> choices;
  final int? chosen;
  final Color ink;
  final ValueChanged<int> choose;
  final VoidCallback stop;
  final Widget Function(Widget button) own;

  static Widget _plain(Widget button) => button;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    mainAxisSize: MainAxisSize.min,
    children: [
      if (about case final about?) ...[
        NamedLine(
          about.name,
          15,
          line: about.said,
          color: ink.withValues(alpha: .66),
          phone: PhoneText.second,
          height: 1.35,
        ),
        const SizedBox(height: 4),
      ],
      QuietWords(words, ink),
      const SizedBox(height: 10),
      Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final (i, choice) in choices.indexed) own(_pill(i, choice)),
        ],
      ),
      if (chosen == null)
        own(
          Press(
            stopping,
            stop,
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: UiSize.iconButton),
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                widthFactor: 1,
                heightFactor: 1,
                child: QuietWords(stopping, ink, faint: true),
              ),
            ),
            radius: 10,
          ),
        )
      else
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: UiSize.iconButton),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            heightFactor: 1,
            child: Semantics(
              liveRegion: true,
              child: QuietWords(after, ink, faint: true),
            ),
          ),
        ),
    ],
  );

  Widget _pill(int i, String choice) {
    final picked = chosen == i;
    return Semantics(
      selected: picked,
      child: Press(
        choice,
        () => choose(i),
        feel: true,
        AnimatedContainer(
          duration: const Duration(milliseconds: 180),
          constraints: const BoxConstraints(minHeight: UiSize.iconButton),
          padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 9),
          decoration: pane(fill: ink.withValues(alpha: picked ? .24 : .09)),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: text(
              choice,
              16,
              color: ink,
              weight: FontWeight.w500,
              phone: PhoneText.body,
              height: 1.25,
            ),
          ),
        ),
      ),
    );
  }
}

class QuietWords extends StatelessWidget {
  const QuietWords(this.words, this.ink, {this.faint = false, super.key});
  final String words;
  final Color ink;
  final bool faint;

  @override
  Widget build(BuildContext context) => text(
    words,
    faint ? 15 : 16,
    color: ink.withValues(alpha: faint ? .66 : .84),
    phone: faint ? PhoneText.second : PhoneText.body,
    height: 1.35,
  );
}
