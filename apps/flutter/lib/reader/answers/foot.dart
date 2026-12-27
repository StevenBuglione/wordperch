import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/answer_source.dart';
import '../../domain/chat_models.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../composer/desk.dart';
import '../composer/notice_room.dart';
import '../i18n/language.dart';
import 'doors.dart';
import 'keep.dart';
import 'look.dart';
import 'marks.dart';

Future<void> chooseAnother(
  BuildContext context,
  ChatDesk desk, {
  required VoidCallback? retry,
}) async {
  final now = desk.chat.selected;
  final all = [
    for (final account in desk.chat.models?.accounts ?? const <ModelAccount>[])
      ...account.models.where((m) => m.enabled),
  ];
  final recent = desk.chat.models?.recent ?? const <ModelId>[];
  final near = [
    for (final id in recent) ...all.where((m) => m.id == id),
    ...all.where((m) => !recent.contains(m.id)),
  ].where((m) => m.id != now?.id).take(3);
  final picked = await showGlassMenu<Model>(
    context,
    dismiss: context.words.commonClose,
    origin: AlignmentDirectional.bottomEnd,
    width: 256,
    items: [
      if (now != null)
        GlassMenuItem(
          now,
          context.words.composerAskAgain,
          Icons.refresh,
          detail: now.label,
        ),
      null,
      for (final model in near) GlassMenuItem(model, model.label, null),
    ],
  );
  if (picked == null) return;
  if (picked.id != now?.id) await desk.chat.choose(picked);
  retry?.call();
}

String copiedAnswer(
  ReaderStrings words,
  String body,
  List<AnswerSource> sources,
) => body.replaceAllMapped(citationMarks, (mark) {
  final cited = citedBy(mark[0]!, sources);
  if (cited.isEmpty) return '';
  final places = <String>{
    for (final source in cited) source.url ?? words.placeOf(source),
  };
  return ' (${places.join(', ')})';
});

String sourcesTold(ReaderStrings words, List<AnswerSource> sources) {
  final web = sources.where((s) => s.kind == SourceKind.web).length;
  final notes = sources.where((s) => s.kind == SourceKind.note).length;
  final books = [
    for (final source in sources)
      if (source.whole) source.label,
  ];
  final pages = sources.length - web - notes - books.length;
  return [
    if (pages > 0)
      pages == 1 ? words.answerPassageOne : words.answerPassages(pages),
    if (books.isNotEmpty)
      books.length == 1
          ? books.first
          : words.adminLibraryBooks(books.length, books.length),
    if (web > 0) web == 1 ? words.answerSiteOne : words.answerSites(web),
  ].join(', ');
}

class SourcesLine extends StatelessWidget {
  const SourcesLine(this.sources, {required this.place, super.key});
  final List<AnswerSource> sources;
  final OpenPlace? place;

  @override
  Widget build(BuildContext context) {
    final look = AnswerType.of(context);
    final told = sourcesTold(context.words, sources);
    return Press(
      '${context.words.answerSources}, $told',
      () => unawaited(showSources(context, sources, place)),
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: Text(
                told,
                style: look.label.copyWith(fontSize: 15),
                maxLines: 2,
              ),
            ),
            gap(4),
            WpGlyph(
              Icons.chevron_right,
              size: glyphBeside(context, 13),
              color: look.quiet,
            ),
          ],
        ),
      ),
      grow: false,
      radius: 10,
    );
  }
}

class NotesUsed extends StatelessWidget {
  const NotesUsed(this.sources, {required this.place, super.key});
  final List<AnswerSource> sources;
  final OpenPlace? place;

  @override
  Widget build(BuildContext context) {
    final look = AnswerType.of(context);
    final words = context.words;
    final notes = [
      for (final source in sources)
        if (source.kind == SourceKind.note) source,
    ];
    if (notes.isEmpty) return const SizedBox.shrink();
    final pages = {for (final note in notes) note.page};
    final first = notes.first;
    final said = pages.length == 1
        ? words.placeOf(first)
        : words.answerFromNotes(pages.length);
    final go = pages.length == 1
        ? place?.call(first)
        : () => unawaited(showSources(context, notes, place));
    final row = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          WpGlyph(
            Icons.edit_note,
            size: glyphBeside(context, 17),
            color: look.quiet,
          ),
          gap(7),
          Flexible(
            child: Text(
              said,
              style: look.label.copyWith(fontSize: 15),
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          if (go != null) ...[
            gap(4),
            WpGlyph(
              Icons.chevron_right,
              size: glyphBeside(context, 13),
              color: look.quiet,
            ),
          ],
        ],
      ),
    );
    if (go == null) return row;
    return Press(said, go, row, grow: false, radius: 10);
  }
}

class AnswerFoot extends StatelessWidget {
  const AnswerFoot(
    this.desk, {
    required this.id,
    required this.body,
    required this.sources,
    required this.before,
    required this.place,
    super.key,
  });
  final ChatDesk desk;
  final String id, body;
  final List<AnswerSource> sources;
  final String? before;
  final OpenPlace? place;

  Future<void> _copy(BuildContext context) async {
    Haptics.selection();
    await Clipboard.setData(
      ClipboardData(text: copiedAnswer(context.words, body, sources)),
    );
    if (context.mounted) tellAt(desk, context, context.words.composerCopied);
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    Widget tool(String label, IconData icon, void Function(BuildContext) run) =>
        Builder(
          builder: (button) => Press(
            label,
            () => run(button),
            SizedBox.square(
              dimension: 44,
              child: Center(
                child: WpGlyph(
                  icon,
                  size: glyphBeside(context, 19),
                  color: tone.secondary,
                ),
              ),
            ),
            grow: false,
          ),
        );
    final tools = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        tool(
          context.words.composerCopyAnswer,
          Icons.content_copy,
          (at) => unawaited(_copy(at)),
        ),
        if (KeepAnswer.anchor(desk, sources) case final source?)
          KeepAnswer(
            desk,
            id: id,
            body: copiedAnswer(context.words, body, sources),
            source: source,
            key: ValueKey(id),
          ),
        if (before case final question?)
          tool(
            context.words.composerAskAgain,
            Icons.refresh,
            (at) => unawaited(
              chooseAnother(
                at,
                desk,
                retry: () => unawaited(desk.send(words: question)),
              ),
            ),
          ),
      ],
    );
    final large = MediaQuery.textScalerOf(context).scale(15) > 21;
    final told = sources.every((s) => s.kind == SourceKind.note)
        ? null
        : SourcesLine(sources, place: place);
    if (large && told != null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [told, _outset(tools, start: true)],
      );
    }
    return Row(
      children: [
        if (told != null) ...[
          Expanded(
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: told,
            ),
          ),
          _outset(tools),
        ] else
          _outset(tools, start: true),
      ],
    );
  }

  Widget _outset(Widget tools, {bool start = false}) =>
      Transform.translate(offset: Offset(start ? -12 : 12, 0), child: tools);
}

Future<void> showSources(
  BuildContext context,
  List<AnswerSource> sources,
  OpenPlace? place,
) => showReaderSheet<void>(
  context: context,
  backgroundColor: Tones.of(context).raised,
  rounded: true,
  builder: (_) => SourceList(sources, place),
);

class SourceList extends StatelessWidget {
  const SourceList(this.sources, this.place, {super.key});
  final List<AnswerSource> sources;
  final OpenPlace? place;

  @override
  Widget build(BuildContext context) {
    final look = AnswerType.of(context);
    final words = context.words;
    final groups = <String, List<AnswerSource>>{};
    for (final source in sources) {
      final head = switch (source.kind) {
        SourceKind.web => words.answerFromWeb,
        SourceKind.chat => words.answerMarkChat,
        SourceKind.note => words.answerMarkNote,
        SourceKind.book when source.whole => words.aiProjectBooks,
        SourceKind.book => words.placeOf(source),
      };
      groups.putIfAbsent(head, () => []).add(source);
    }
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Center(
            child: Container(
              width: 36,
              height: 5,
              margin: const EdgeInsets.only(top: 7, bottom: 12),
              decoration: pane(fill: look.ink.withValues(alpha: .28)),
            ),
          ),
          Center(
            child: Semantics(
              header: true,
              child: text(
                words.answerSources,
                17,
                weight: FontWeight.w600,
                tracking: -.3,
              ),
            ),
          ),
          Flexible(
            child: ListView(
              shrinkWrap: true,
              padding: const EdgeInsets.fromLTRB(20, 10, 20, 24),
              children: [
                for (final MapEntry(:key, :value) in groups.entries) ...[
                  Padding(
                    padding: const EdgeInsets.only(top: 18, bottom: 2),
                    child: Text(key, style: look.label),
                  ),
                  for (final (i, source) in value.indexed) ...[
                    if (i > 0)
                      Divider(
                        height: 1,
                        thickness: .7,
                        color: look.ink.withValues(alpha: .12),
                      ),
                    _row(context, look, source),
                  ],
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _row(BuildContext context, AnswerType look, AnswerSource source) {
    final web = source.kind == SourceKind.web;
    final said = switch (source) {
      AnswerSource(kind: SourceKind.book, :final quote?) => quote,
      _ => context.words.nameOf(source),
    };
    final leave = place?.call(source);
    final row = Padding(
      padding: const EdgeInsets.symmetric(vertical: 10),
      child: Row(
        children: [
          Expanded(
            child: source.kind == SourceKind.book
                ? text(said, 18, book: true, height: 1.38, lines: 3)
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(said, style: look.small),
                      if (web && said != source.site)
                        Text(source.site, style: look.label),
                      if (source.noteTitle case final title? when title != said)
                        Text(title, style: look.label),
                    ],
                  ),
          ),
          if (leave != null) ...[
            gap(12),
            WpGlyph(
              web ? Icons.open_in_new : Icons.chevron_right,
              size: glyphBeside(context, 14),
              color: look.quiet,
            ),
          ],
        ],
      ),
    );
    if (leave == null) return row;
    return Press(
      said,
      () {
        if (source.whole ||
            source.kind == SourceKind.chat ||
            source.kind == SourceKind.note) {
          Navigator.pop(context);
        }
        leave();
      },
      row,
      grow: false,
      radius: 8,
    );
  }
}
