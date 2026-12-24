import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/kept_answers.dart';
import '../../domain/answer_source.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../composer/desk.dart';
import '../composer/notice_room.dart';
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
  bool busy = false;

  KeptAnswers get kept => widget.desk.session.keptAnswers;
  String get book => answeredBook(widget.desk)!;
  String get body => ChatAttachment.clip(widget.body, KeepAnswer.longest);

  @override
  void initState() {
    super.initState();
    unawaited(kept.look(book));
  }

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

  void _tell({VoidCallback? undo}) => tellAt(
    widget.desk,
    context,
    context.words.answerKept,
    action: undo == null ? null : (label: context.words.voiceUndo, tap: undo),
  );

  Future<void> _undo(String book, String id, String body) => _working(() async {
    final gone = await kept.undo(book, id, body);
    if (!gone && mounted) _tell();
  });

  void _keep() {
    Haptics.selection();
    if (kept.of(book, widget.id) != null) return _tell();
    unawaited(
      _working(() async {
        final (book, id, body) = (this.book, widget.id, this.body);
        final source = widget.source;
        final answer = await kept.keep(book, id, {
          'href': source.href,
          'start': source.start,
          'end': source.end,
          'quote': source.onPage,
          'body': body,
          'chapter': ?source.chapter,
        });
        if (!mounted) return;
        _tell(
          undo: answer.made ? () => unawaited(_undo(book, id, body)) : null,
        );
      }),
    );
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: kept,
    builder: (context, _) {
      final saved = kept.of(book, widget.id) != null;
      return Press(
        saved ? context.words.answerKept : context.words.answerKeep,
        _keep,
        SizedBox.square(
          dimension: 44,
          child: Center(
            child: WpGlyph(
              saved ? Icons.check : Icons.edit_note,
              size: glyphBeside(context, 19),
              color: Tones.of(context).secondary,
            ),
          ),
        ),
        grow: false,
      );
    },
  );
}
