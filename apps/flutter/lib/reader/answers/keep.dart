import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:uuid/uuid.dart';

import '../../data/notes.dart';
import '../../domain/answer_source.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../composer/desk.dart';
import '../i18n/language.dart';
import 'doors.dart';
import 'look.dart';

class KeepAnswer extends StatefulWidget {
  const KeepAnswer(
    this.desk, {
    required this.id,
    required this.body,
    required this.source,
    super.key,
  });
  final ChatDesk desk;
  final String id, body;
  final AnswerSource source;

  static const longest = 8000;

  static AnswerSource? anchor(ChatDesk desk, List<AnswerSource> sources) =>
      answeredBook(desk) == null || desk.session.offline
      ? null
      : sources.where((s) => s.kind == SourceKind.book && s.placed).firstOrNull;

  @override
  State<KeepAnswer> createState() => _KeepAnswerState();
}

class _KeepAnswerState extends State<KeepAnswer> {
  Annotation? kept;
  bool busy = false;

  Annotations get notes => widget.desk.session.notes;

  Future<void> _working(Future<void> Function() run) async {
    if (busy) return;
    busy = true;
    try {
      await run();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      busy = false;
    }
  }

  void _tell() => toast(
    context,
    context.words.answerKept,
    action: (label: context.words.voiceUndo, tap: _undo),
  );

  void _undo() => unawaited(
    _working(() async {
      final note = kept;
      if (note == null) return;
      await notes.remove(note);
      if (mounted) setState(() => kept = null);
    }),
  );

  void _keep() {
    Haptics.selection();
    if (kept != null) return _tell();
    unawaited(
      _working(() async {
        final source = widget.source;
        final note = await notes.add(answeredBook(widget.desk)!, {
          'href': source.href,
          'start': source.start,
          'end': source.end,
          'quote': source.onPage,
          'body': ChatAttachment.clip(widget.body, KeepAnswer.longest),
          'chapter': ?source.chapter,
          'id': const Uuid().v5(Namespace.oid.value, 'answer ${widget.id}'),
        });
        if (!mounted) return;
        setState(() => kept = note);
        _tell();
      }),
    );
  }

  @override
  Widget build(BuildContext context) => Press(
    kept == null ? context.words.answerKeep : context.words.answerKept,
    _keep,
    SizedBox.square(
      dimension: 44,
      child: Center(
        child: WpGlyph(
          kept == null ? Icons.edit_note : Icons.check,
          size: glyphBeside(context, 19),
          color: Tones.of(context).secondary,
        ),
      ),
    ),
    grow: false,
  );
}
