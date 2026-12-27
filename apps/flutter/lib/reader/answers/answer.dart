import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/answer_source.dart';
import '../../domain/chat_answer.dart';
import '../../domain/chat_attachment.dart';
import '../../domain/helper_suggestion.dart';
import '../../domain/wire_values.dart' show items;
import '../../kit.dart';
import '../../ui/answer_card.dart';
import '../../ui/cover_tint.dart';
import '../../ui/selectable_words.dart';
import '../chat/chat_words.dart';
import '../composer/desk.dart';
import '../helpers/suggested.dart';
import '../i18n/language.dart';
import '../live/stage/kept.dart';
import '../notebook/keep_picture.dart';
import 'card.dart';
import 'doors.dart';
import 'foot.dart';
import 'look.dart';
import 'passage.dart';
import 'prose.dart';

class ClearAnswer extends StatelessWidget {
  const ClearAnswer(
    this.desk,
    this.message, {
    required this.last,
    required this.before,
    required this.colors,
    required this.led,
    required this.stopped,
    this.grows,
    this.fresh = false,
    super.key,
  });
  final ChatDesk desk;
  final Json message;
  final bool last, led, stopped, fresh;
  final String? before;
  final CoverTint? colors;
  final ValueChanged<bool>? grows;

  void _ask(String words) {
    if (words.trim().isEmpty) return;
    desk.attach(
      ChatAttachment(
        kind: AttachmentKind.passage,
        title: ChatAttachment.excerpt(words),
        body: ChatAttachment.clip(words.trim(), ChatAttachment.quoteLimit),
      ),
    );
    desk.focus.requestFocus();
  }

  KeepPicture? get _keep => desk.session.offline || desk.session.api.isDisplay
      ? null
      : (context, picture) => keepPicture(
          context,
          desk.session,
          picture,
          book: answeredBook(desk),
          about: _about,
        );

  String? get _about {
    final said = desk.chat.messages;
    final at = said.indexWhere((one) => one['id'] == message['id']);
    return said
        .take(at < 0 ? said.length : at)
        .toList()
        .reversed
        .expand((one) => items(one, 'context'))
        .where((part) => part['kind'] == 'note')
        .map((part) => part['locator'])
        .whereType<String>()
        .firstOrNull;
  }

  List<Object> get _pieces {
    final found = <Object>[];
    for (final part in items(message, 'parts')) {
      switch (part) {
        case {'type': 'text', 'text': final String words}
            when words.trim().isNotEmpty:
          if (found.lastOrNull case final String above) {
            found.last = '$above\n\n$words';
          } else {
            found.add(words);
          }
        case {
          'type': 'card',
          'kind': 'picture',
          'data': final Map<dynamic, dynamic> data,
        }:
          found.add(data.cast<String, dynamic>());
        case {'type': 'card', 'kind': 'helper-change'}:
          if (HelperSuggestion.read(part) case final change?) found.add(change);
        case {'type': 'moments'}:
          final moments = items(part, 'items');
          found.addAll(moments.length > 1 ? [moments] : moments);
      }
    }
    return found;
  }

  @override
  Widget build(BuildContext context) {
    final body = bodyText(message);
    final sources = usedSources(body, [
      for (final part in parts(message, 'citation')) AnswerSource.read(part),
    ]);
    final task = desk.chat.feed?.state.tasks[message['task']];
    final problem = problemText(context.words, message, task);
    final pieces = _pieces;
    final quiet = led && stopped;
    final place = doorsOf(context, desk);
    return WholeAnswer(
      Padding(
        padding: EdgeInsets.only(top: led ? 6 : 16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (pieces.isNotEmpty) _words(context, pieces, sources, place),
            if (problem != null && !(quiet && (pieces.isNotEmpty || !last)))
              AnswerProblem(
                quiet ? null : problem,
                alone: pieces.isEmpty,
                last: last,
                retry: before == null
                    ? null
                    : () => unawaited(desk.send(words: before)),
                desk: desk,
              ),
            if (last && pieces.isNotEmpty)
              Landing(
                fresh,
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    gap(14),
                    NotesUsed(sources, place: place),
                    AnswerFoot(
                      desk,
                      id: '${message['id']}',
                      body: body,
                      sources: sources,
                      before: before,
                      place: place,
                    ),
                    for (final question in suggestions(message))
                      _next(context, question),
                  ],
                ),
              )
            else if (sources.isNotEmpty && pieces.isNotEmpty) ...[
              gap(6),
              NotesUsed(sources, place: place),
              if (sources.any((s) => s.kind != SourceKind.note))
                SourcesLine(sources, place: place),
            ],
          ],
        ),
      ),
    );
  }

  Widget _words(
    BuildContext context,
    List<Object> pieces,
    List<AnswerSource> sources,
    OpenPlace place,
  ) {
    var chosen = '';
    return SelectableWords(
      onSelectionChanged: (value) => chosen = value?.plainText ?? '',
      contextMenuBuilder: (context, region) =>
          AdaptiveTextSelectionToolbar.buttonItems(
            anchors: region.contextMenuAnchors,
            buttonItems: [
              ContextMenuButtonItem(
                label: context.words.composerQuoteAnswer,
                onPressed: () {
                  ContextMenuController.removeAny();
                  region.clearSelection();
                  _ask(chosen);
                },
              ),
              ...region.contextMenuButtonItems,
            ],
          ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: AnswerCard.around,
        children: [
          for (final piece in pieces)
            if (piece is String)
              AnswerProse(piece, sources: sources, place: place, grows: grows)
            else if (piece is List<Json>)
              KeptMoments(piece, colors, keep: _keep)
            else if (piece is HelperSuggestion)
              SuggestedChange(desk.session, piece)
            else if (piece is Json)
              PictureCard(piece, colors, ask: _ask, keep: _keep),
        ],
      ),
    );
  }

  Widget _next(BuildContext context, String question) => Press(
    question,
    () => unawaited(desk.send(words: question)),
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 11),
      child: SizedBox(
        width: double.infinity,
        child: text(
          question,
          17,
          tracking: -.2,
          color: Tones.of(context).accent,
        ),
      ),
    ),
    grow: false,
    radius: UiCorner.cell,
  );
}

class AnswerProblem extends StatelessWidget {
  const AnswerProblem(
    this.problem, {
    required this.alone,
    required this.last,
    required this.retry,
    required this.desk,
    super.key,
  });
  final String? problem;
  final bool alone, last;
  final VoidCallback? retry;
  final ChatDesk desk;

  @override
  Widget build(BuildContext context) {
    final look = AnswerType.of(context);
    final words = context.words;
    Widget act(String label, VoidCallback run, {required bool strong}) => Press(
      label,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 44),
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 10),
        decoration: ShapeDecoration(
          color: strong ? look.ink : AnswerCard.fillOf(context),
          shape: const StadiumBorder(),
        ),
        child: Center(
          widthFactor: 1,
          heightFactor: 1,
          child: text(
            label,
            16,
            weight: FontWeight.w600,
            tracking: -.2,
            color: strong ? Tones.of(context).canvas : look.ink,
          ),
        ),
      ),
      grow: false,
    );
    return Padding(
      padding: EdgeInsets.only(top: alone ? 0 : 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (problem case final said?)
            Semantics(liveRegion: true, child: Text(said, style: look.body)),
          if (last) ...[
            gap(problem == null ? 6 : 14),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              children: [
                if (retry case final again?)
                  act(
                    problem == null
                        ? words.composerAskAgain
                        : words.composerTryAgain,
                    again,
                    strong: problem != null,
                  ),
                if (problem != null)
                  Builder(
                    builder: (button) => act(
                      words.answerOtherModel,
                      () =>
                          unawaited(chooseAnother(button, desk, retry: retry)),
                      strong: false,
                    ),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

class Landing extends StatelessWidget {
  const Landing(this.fresh, this.child, {super.key});
  final bool fresh;
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: fresh ? 0 : 1, end: 1),
    duration: motion(context, 420),
    curve: Curves.easeOut,
    builder: (context, t, child) => Opacity(
      opacity: t,
      child: Transform.translate(offset: Offset(0, 8 * (1 - t)), child: child),
    ),
    child: child,
  );
}
