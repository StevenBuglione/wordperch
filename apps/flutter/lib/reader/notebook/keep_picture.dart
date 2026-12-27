import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/notebook/page_desk.dart';
import '../../data/notebook/page_writer.dart';
import '../../domain/notebook/block.dart';
import '../../domain/notebook/steps.dart';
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
}) async {
  final words = context.words;
  final target = await pickPage(
    context,
    session,
    title: words.answerKeep,
    book: book,
  );
  if (target == null) return;
  final desk = session.pages;
  final id = freshId();
  final trouble = await _on(desk, target.id, (writer) async {
    final now = writer.page!;
    writer.act([
      InsertBlock(
        PageBlock(
          id: id,
          wire: LineKind.picture.name,
          text: '${picture['plain'] ?? ''}',
          fields: picture,
          sources: [
            if (book != null)
              {
                'kind': 'passage',
                'book': book,
                'chapter': ?picture['chapter'],
                if (picture['place'] case final Map<dynamic, dynamic> place)
                  ...place.cast<String, dynamic>(),
              },
          ],
        ),
        spotOf(now, now.blocks.length),
      ),
    ]);
    await writer.sent();
    final trouble = writer.trouble;
    if (trouble == PageTrouble.waiting) return null;
    if (trouble != null) writer.act([RemoveBlock(id)]);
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
        _on(desk, target.id, (writer) async {
          writer.act([RemoveBlock(id)]);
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
