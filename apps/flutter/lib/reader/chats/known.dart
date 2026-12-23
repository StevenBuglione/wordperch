import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_memory.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart' show confirmChange;
import '../chat/phone_sheet.dart';
import '../components.dart' show humanError, toast;
import '../i18n/language.dart';
import 'ask_words.dart';
import 'heading.dart';
import 'memory.dart';

class KnownPassage extends StatelessWidget {
  const KnownPassage(this.known, this.open, {super.key});
  final List<KnownLine> known;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final passage = known.take(3).map((line) => line.words).join(' ');
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 26, 20, 0),
      child: Press(
        '${w.aiBookKnown}. $passage',
        open,
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            IgnorePointer(child: ChatHeading(w.aiBookKnown, open: () {})),
            text(passage, 20, book: true, height: 1.42),
          ],
        ),
        grow: false,
        radius: 12,
      ),
    );
  }
}

Future<void> showKnown(
  BuildContext context,
  BookSpaces? spaces,
  List<KnownLine> known, {
  required String? book,
  required bool later,
  required ValueChanged<String> open,
}) => showChatSheet<void>(
  context,
  context.words.aiBookKnown,
  (scroll) => _Known(spaces, known, scroll, open, book: book, later: later),
);

class _Known extends StatefulWidget {
  const _Known(
    this.spaces,
    this.known,
    this.scroll,
    this.open, {
    required this.book,
    required this.later,
  });
  final BookSpaces? spaces;
  final List<KnownLine> known;
  final ScrollController scroll;
  final ValueChanged<String> open;
  final String? book;
  final bool later;

  @override
  State<_Known> createState() => _KnownState();
}

class _KnownState extends State<_Known> {
  late List<KnownLine> known = widget.known;
  String? chosen;

  Future<void> _try(
    List<KnownLine> next,
    Future<void>? Function() change,
  ) async {
    final before = known;
    setState(() => known = next);
    try {
      await change();
    } on Object catch (error) {
      if (!mounted) return;
      setState(() => known = before);
      toast(context, humanError(error));
    }
  }

  Future<void> correct(KnownLine line) async {
    final words = await askForWords(
      context,
      title: context.words.aiBookCorrectTitle,
      words: line.words,
      limit: KnownLine.longest,
    );
    if (words == null || words == line.words || !mounted) return;
    await _try([
      for (final old in known) old.id == line.id ? old.corrected(words) : old,
    ], () => widget.spaces?.correct(line.id, words));
  }

  Future<void> forget(KnownLine line) async {
    final w = context.words;
    final sure = await confirmChange(
      context,
      w.aiBookForgetTitle,
      w.aiBookForgetBody,
      w.aiBookForget,
    );
    if (!sure || !mounted) return;
    await _try([
      for (final old in known)
        if (old.id != line.id) old,
    ], () => widget.spaces?.forget(line.id));
  }

  Future<void> forgetAll(String book) async {
    final w = context.words;
    final sure = await confirmChange(
      context,
      w.aiBookForgetAllTitle,
      w.aiBookForgetAllBody,
      w.aiBookForget,
    );
    if (!sure || !mounted) return;
    await _try(const [], () => widget.spaces?.forgetAll(book));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return ListView(
      controller: widget.scroll,
      padding: EdgeInsets.fromLTRB(
        22,
        6,
        22,
        28 + MediaQuery.viewPaddingOf(context).bottom,
      ),
      children: [
        text(
          known.isEmpty ? w.aiBookKnownNone : w.aiBookKnownNote,
          16,
          height: 1.36,
          color: muted,
        ),
        gap(12),
        for (final line in known)
          AnimatedSize(
            key: ValueKey(line.id),
            duration: motion(context, 260),
            curve: curve,
            alignment: Alignment.topCenter,
            child: _line(context, line),
          ),
        if (widget.later && known.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 12),
            child: text(w.aiBookKnownLater, 16, color: muted),
          ),
        if (widget.book case final book? when known.isNotEmpty)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Press(
              w.aiBookForgetAll,
              () => unawaited(forgetAll(book)),
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 20),
                child: text(
                  w.aiBookForgetAll,
                  17,
                  tracking: -.2,
                  color: Theme.of(context).colorScheme.error,
                ),
              ),
              grow: false,
              radius: 10,
            ),
          ),
      ],
    );
  }

  Widget _line(BuildContext context, KnownLine line) {
    final open = chosen == line.id;
    final tone = Tones.of(context);
    final w = context.words;
    Widget act(String label, VoidCallback run, Color color) => Press(
      label,
      run,
      Padding(
        padding: const EdgeInsetsDirectional.only(end: 26, top: 12, bottom: 12),
        child: text(label, 17, tracking: -.2, color: color),
      ),
      grow: false,
      radius: 8,
    );
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Semantics(
            expanded: open,
            child: Press(
              line.words,
              () => setState(() => chosen = open ? null : line.id),
              SizedBox(
                width: double.infinity,
                child: text(line.words, 20, book: true, height: 1.36),
              ),
              grow: false,
              radius: 10,
            ),
          ),
          if (line.byReader)
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: text(w.aiBookByYou, 14, color: muted),
            )
          else
            for (final source in line.sources.take(2))
              Press(
                w.aiBookFromChat(source.title),
                () {
                  Navigator.pop(context);
                  widget.open(source.thread);
                },
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 7),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 7,
                    children: [
                      WpGlyph(
                        Icons.chat_bubble_outline,
                        size: 16,
                        color: tone.accent,
                      ),
                      Flexible(
                        child: text(
                          source.title,
                          15,
                          color: tone.accent,
                          weight: FontWeight.w500,
                          lines: 1,
                        ),
                      ),
                      WpGlyph(
                        Icons.chevron_right,
                        size: 13,
                        color: tone.accent,
                      ),
                    ],
                  ),
                ),
                grow: false,
                radius: 8,
              ),
          if (open)
            Row(
              children: [
                act(
                  w.aiBookCorrect,
                  () => unawaited(correct(line)),
                  tone.accent,
                ),
                act(
                  w.aiBookForget,
                  () => unawaited(forget(line)),
                  Theme.of(context).colorScheme.error,
                ),
              ],
            ),
        ],
      ),
    );
  }
}
