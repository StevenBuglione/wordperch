import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reader_automations.dart';
import '../../domain/sent_elsewhere.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../connections/automations.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/heading.dart';
import 'pictures.dart';

class SentElsewhere extends StatefulWidget {
  const SentElsewhere(this.session, {super.key});
  final LibrarySession session;

  @override
  State<SentElsewhere> createState() => _SentElsewhereState();
}

class _SentElsewhereState extends State<SentElsewhere> {
  List<Sending> _all = const [];

  ReaderAutomations get _store => ReaderAutomations(widget.session.api);

  @override
  void initState() {
    super.initState();
    widget.session.helpers.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    widget.session.helpers.removeListener(_load);
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final found = await _store.load();
      if (!mounted) return;
      setState(() => _all = sendings(found.entries, found.targets));
    } on Object catch (_) {}
  }

  Future<void> _open() async {
    await openPreference<void>(context, Automations(_store));
    await _load();
  }

  @override
  Widget build(BuildContext context) => _all.isEmpty
      ? const SizedBox.shrink()
      : Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            gap(22),
            FrontHeading(context.words.helpersSentElsewhere),
            for (final sending in _all)
              _SendingLine(sending, () => unawaited(_open())),
          ],
        );
}

class _SendingLine extends StatelessWidget {
  const _SendingLine(this.sending, this.open);
  final Sending sending;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tone = Tones.of(context);
    final sentence = _sentence(context, sending);
    final note = switch (sending.standing) {
      Standing.fine => null,
      Standing.paused => words.helpersPaused,
      Standing.lost => words.helpersSentLost,
    };
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 0, UiEdge.page, 18),
      child: Press(
        [sentence, ?note].join(', '),
        open,
        Row(
          spacing: 16,
          children: [
            SendingTile(sending.to, 82),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  text(
                    sentence,
                    PhoneText.body.size,
                    tracking: -.4,
                    height: 1.25,
                  ),
                  if (note != null)
                    text(
                      note,
                      PhoneText.second.size,
                      tracking: -.2,
                      height: 1.25,
                      weight: sending.standing == Standing.lost
                          ? FontWeight.w600
                          : FontWeight.w400,
                      color: sending.standing == Standing.lost
                          ? tone.accent
                          : tone.secondary,
                    ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: 20, color: tone.secondary),
          ],
        ),
        radius: UiCorner.small,
        grow: false,
      ),
    );
  }
}

String _sentence(BuildContext context, Sending sending) {
  final words = context.words;
  final to = switch (sending.to) {
    Destined.readwise => 'Readwise',
    Destined.folder => words.helpersSentFolder,
    Destined.address => words.helpersSentAddress,
    Destined.plugin => sending.name,
  };
  return switch (sending.kinds) {
    [Sent.highlight] => words.helpersSentHighlight(to),
    [Sent.note] => words.helpersSentNote(to),
    [Sent.finished] => words.helpersSentFinished(to),
    [Sent.chapter] => words.helpersSentChapter(to),
    [Sent.quiz] => words.helpersSentQuiz(to),
    [Sent.added] => words.helpersSentAdded(to),
    final kinds => words.helpersSentMany(
      _together(words, [for (final kind in kinds) _plural(words, kind)]),
      to,
    ),
  };
}

String _plural(ReaderStrings words, Sent kind) => switch (kind) {
  Sent.highlight => words.helpersSentHighlights,
  Sent.note => words.helpersSentNotes,
  Sent.finished => words.helpersSentBooks,
  Sent.chapter => words.helpersSentChapters,
  Sent.quiz => words.helpersSentQuizzes,
  Sent.added => words.helpersSentNew,
};

String _together(ReaderStrings words, List<String> all) => switch (all) {
  [] => '',
  [final only] => only,
  [...final first, final last] => words.helpersSentAnd(first.join(', '), last),
};
