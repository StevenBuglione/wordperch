import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../domain/answer_source.dart';
import '../../domain/answer_steps.dart';
import '../../domain/chat_answer.dart';
import '../../domain/helper_suggestion.dart';
import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../answers/card.dart';
import '../answers/marks.dart';
import '../chat/answer_text.dart';
import '../chat/chat_words.dart';
import '../helpers/suggested.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'panes.dart';
import 'picture.dart';
import 'rows.dart';

class CouchAnswer extends StatelessWidget {
  const CouchAnswer(
    this.session,
    this.message,
    this.task, {
    required this.open,
    this.beginning,
    super.key,
  });
  final LibrarySession session;
  final Json message;
  final Json? task;
  final FocusNode? beginning;
  final VoidCallback? Function(AnswerSource source) open;

  @override
  Widget build(BuildContext context) {
    final body = bodyText(message);
    final steps = answerSteps(body);
    final problem = problemText(context.words, message, task);
    final sources = usedSources(body, [
      for (final part in parts(message, 'citation')) AnswerSource.read(part),
    ]);
    final pictures = keptPictures(message);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 4,
      children: [
        for (final (i, step) in steps.indexed)
          ReadStep(
            AnswerText(step, CouchText.name),
            focusNode: i == 0 ? beginning : null,
          ),
        if (problem != null)
          ReadStep(
            Semantics(
              liveRegion: true,
              child: text(problem, CouchText.body, color: muted, height: 1.4),
            ),
            focusNode: steps.isEmpty ? beginning : null,
          ),
        for (final picture in pictures)
          Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: ReadStep.inset,
              vertical: 16,
            ),
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: Press(
                '${picture['title'] ?? picture['plain'] ?? ''}',
                () => showCouchPicture(context, picture),
                CouchPicture(
                  width: 720,
                  child: PictureCard(picture, null, ask: (_) {}),
                ),
                radius: 48,
                look: FocusLook.lift,
              ),
            ),
          ),
        for (final card in parts(message, 'card'))
          if (HelperSuggestion.read(card) case final change?)
            ReadStep(CouchSuggested(session, change)),
        if (sources.isNotEmpty) ...[
          couchLabel(context.words.couchSources),
          for (final source in sources) _source(context, source),
        ],
      ],
    );
  }

  Widget _source(BuildContext context, AnswerSource source) {
    final words = context.words;
    final (name, line) = switch (source.kind) {
      SourceKind.book => (words.placeOf(source), source.quote),
      SourceKind.web => (source.label, source.site),
      SourceKind.chat => (source.chatTitle ?? words.appTabChats, source.quote),
      SourceKind.note => (words.placeOf(source), source.quote),
    };
    final go = open(source);
    if (go == null) {
      return ReadStep(
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 6,
          children: [
            text(name, CouchText.body, weight: FontWeight.w600, lines: 2),
            if (line != null && line.isNotEmpty)
              text(line, CouchText.small, color: muted, lines: 2),
          ],
        ),
      );
    }
    return CouchRow(
      line == null || source.kind == SourceKind.web ? name : words.quoted(line),
      go,
      detail: source.kind == SourceKind.web
          ? words.tvHandSource
          : line == null
          ? null
          : name,
      serif: source.kind == SourceKind.book && line != null,
      trailing: source.kind == SourceKind.web
          ? Icons.phone_iphone
          : Icons.chevron_right,
      lines: 3,
    );
  }
}
