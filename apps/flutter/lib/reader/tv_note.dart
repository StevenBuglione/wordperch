import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../data/notebook.dart';
import '../kit.dart';
import '../speech/dictation.dart';
import 'components.dart';
import 'i18n/language.dart';

String tvExcerpt(String passage) {
  if (passage.length <= 600) return passage;
  final space = passage.lastIndexOf(' ', 600);
  final end = space > 0
      ? space
      : passage.codeUnitAt(599) & 0xfc00 == 0xd800
      ? 599
      : 600;
  return passage.substring(0, end);
}

class TvNote extends StatefulWidget {
  const TvNote(
    this.notebook,
    this.book,
    this.href,
    this.chapter,
    this.start,
    this.quote, {
    this.speech,
    this.handed,
    super.key,
  });
  final Notebook notebook;
  final String book, href, quote;
  final int start;
  final int? chapter;
  final Dictation? speech;
  final ValueChanged<String>? handed;
  @override
  State<TvNote> createState() => _TvNoteState();
}

class _TvNoteState extends State<TvNote> {
  late final quote = tvExcerpt(widget.quote);
  final id = const Uuid().v4();
  bool saving = false, closing = false, hearing = false;
  String words = '';
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  @override
  void initState() {
    super.initState();
    if (widget.speech != null) unawaited(hear());
  }

  @override
  void dispose() {
    widget.speech?.cancel();
    super.dispose();
  }

  Future<void> hear() async {
    if (hearing || saving || widget.speech == null) return;
    setState(() {
      hearing = true;
      errorSaid = null;
      words = '';
    });
    final line = (await widget.speech!.listen())?.trim() ?? '';
    if (!mounted) return;
    setState(() {
      hearing = false;
      words = line.length <= 2000
          ? line
          : line.substring(
              0,
              line.codeUnitAt(1999) & 0xfc00 == 0xd800 ? 1999 : 2000,
            );
    });
  }

  Future<void> send(bool draft) async {
    if (saving || hearing || (!draft && words.isEmpty)) return;
    final notes = widget.notebook;
    if (!notes.api.isDisplay) return;
    setState(() {
      saving = true;
      errorSaid = null;
    });
    final end = widget.start + quote.length;
    try {
      if (draft) {
        await notes.handOff(
          widget.book,
          widget.href,
          widget.chapter,
          widget.start,
          end,
          quote,
          words,
          id,
        );
        widget.handed?.call(id);
      } else {
        await notes.notes.add(widget.book, {
          'href': widget.href,
          'start': widget.start,
          'end': end,
          'chapter': ?widget.chapter,
          'quote': quote,
          'body': words,
          'id': id,
        });
      }
      if (mounted) {
        Navigator.of(
          context,
        ).pop(draft ? context.words.tvNoteSent : context.words.tvNoteSaved);
      }
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        closing = false;
        saving = false;
        errorSaid = (w) =>
            (draft ? w.tvNoteSendFailed : w.tvNoteSaveFailed)(humanError(e));
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final heard = words.isNotEmpty;
    final busy = hearing || saving;
    return PopScope<String>(
      canPop: !saving,
      onPopInvokedWithResult: (popped, result) {
        if (!popped && saving) setState(() => closing = true);
      },
      child: Dialog(
        alignment: AlignmentDirectional.bottomStart,
        insetPadding: const EdgeInsets.fromLTRB(56, 32, 56, 60),
        backgroundColor: Tones.of(context).raised,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1040),
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(36),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 22,
              children: [
                Semantics(
                  header: true,
                  child: text(
                    switch (widget.chapter) {
                      final chapter? => w.tvNoteTitleChapter(chapter),
                      null => w.tvNoteTitle,
                    },
                    26,
                    bold: true,
                  ),
                ),
                text(
                  quote,
                  26,
                  book: true,
                  color: muted,
                  lines: 3,
                  height: 1.45,
                ),
                Semantics(
                  liveRegion: true,
                  child: text(
                    hearing
                        ? w.tvNoteListening
                        : heard
                        ? words
                        : widget.speech == null
                        ? w.tvNoteTyped
                        : w.tvNoteMissed,
                    30,
                    height: 1.4,
                    lines: heard ? 4 : null,
                  ),
                ),
                if (error != null)
                  Semantics(liveRegion: true, child: text(error!, 24)),
                if (!busy)
                  Wrap(
                    spacing: 16,
                    runSpacing: 12,
                    children: [
                      if (heard)
                        action(
                          w.tvNoteSave,
                          Icons.check,
                          () => send(false),
                          tv: true,
                          primary: true,
                          first: true,
                        ),
                      if (widget.speech != null)
                        action(
                          w.tvNoteAgain,
                          Icons.refresh,
                          hear,
                          tv: true,
                          first: !heard,
                        ),
                      action(
                        w.tvNoteOnPhone,
                        Icons.smartphone,
                        () => send(true),
                        tv: true,
                        first: widget.speech == null,
                      ),
                    ],
                  ),
                Focus(
                  autofocus: saving,
                  canRequestFocus: saving,
                  child: Semantics(
                    liveRegion: true,
                    child: text(
                      closing
                          ? w.tvNoteClosing
                          : saving
                          ? w.tvNoteSending
                          : w.tvNoteBack,
                      20,
                      color: muted,
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
