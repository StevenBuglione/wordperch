import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/notebook/page_desk.dart';
import '../../data/notebook/page_writer.dart';
import '../../domain/notebook/block.dart';
import '../../domain/notebook/note_page.dart';
import '../../domain/notebook/steps.dart';
import '../../domain/stage_event.dart';
import '../../ui/haptics.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'page/page_picker.dart';
import 'page/view.dart' show tellUndone;

Future<void> keepPicture(
  BuildContext context,
  LibrarySession session,
  Json picture, {
  String? book,
  String? about,
}) async {
  final words = context.words;
  final desk = session.pages;
  final [askedPage, askedBlock] = switch (about?.split('/')) {
    [final page, final block] => [page, block],
    _ => ['', ''],
  };
  PageCard? from;
  if (askedPage.isNotEmpty) {
    await _on(desk, askedPage, (writer) async {
      if (writer.page?.block(askedBlock)?.kind == LineKind.picture) {
        from = writer.page!.card;
      }
      return null;
    });
  }
  if (!context.mounted) return;
  final target = await pickPictureSpot(
    context,
    session,
    title: words.answerKeep,
    from: from,
    branch: StageSource.named(picture['source']) == StageSource.whatIf,
    book: book,
  );
  if (target == null) return;
  final sources = [
    if (book != null)
      {
        'kind': 'passage',
        'book': book,
        'chapter': ?picture['chapter'],
        if (picture['place'] case final Map<dynamic, dynamic> place)
          ...place.cast<String, dynamic>(),
      },
  ];
  PageStep? undo;
  final trouble = await _on(desk, target.page.id, (writer) async {
    final now = writer.page!;
    final old = target.replaces ? now.block(askedBlock) : null;
    final beside = from?.id == target.page.id ? now.at(askedBlock) : -1;
    final text = '${picture['plain'] ?? ''}';
    final step = old == null
        ? InsertBlock(
            PageBlock(
              id: freshId(),
              wire: LineKind.picture.name,
              text: text,
              fields: picture,
              sources: sources,
            ),
            spotOf(now, beside < 0 ? now.blocks.length : beside + 1),
          )
        : ChangeBlock(
            old.copy(text: text, fields: picture, sources: sources),
            old,
          );
    undo = step.undoneFrom(now);
    writer.act([step]);
    await writer.sent();
    final trouble = writer.trouble;
    if (trouble == PageTrouble.waiting) return null;
    if (trouble != null) writer.act([?undo]);
    return trouble;
  });
  if (!context.mounted) return;
  if (trouble != null) {
    return toast(context, switch (trouble) {
      PageTrouble.full => words.pagesFull,
      PageTrouble.crowded => words.pagesCrowded,
      _ => words.pagesNotSaved,
    });
  }
  Haptics.set();
  toast(
    context,
    words.answerKept,
    action: (
      label: words.readerUndo,
      tap: () => unawaited(
        _on(desk, target.page.id, (writer) async {
          writer.act([?undo]);
          return null;
        }).then((trouble) {
          if (trouble != null && context.mounted) {
            tellUndone(context, UndoResult.unreachable);
          }
        }),
      ),
    ),
  );
}

Future<PageTrouble?> _on(
  PageDesk desk,
  String page,
  Future<PageTrouble?> Function(PageWriter writer) run,
) async {
  final writer = desk.open(page);
  try {
    final read = Completer<void>();
    void look() {
      if (writer.state != PageState.loading && !read.isCompleted) {
        read.complete();
      }
    }

    writer.addListener(look);
    look();
    await read.future;
    writer.removeListener(look);
    if (writer.state != PageState.ready) return PageTrouble.refused;
    return await run(writer);
  } finally {
    desk.close(writer);
  }
}
