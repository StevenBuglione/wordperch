import 'focus/remote.dart';
import 'focus/frame.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'i18n/language.dart';
import 'components.dart';
import 'display_options.dart';
import 'library_session.dart';
import 'places.dart';
import 'reading_session.dart';
import 'reading_tools.dart';

/// Keyboard commands are scoped to the active reading surface. Modal sheets
/// and the in-book conversation have their own focus and back handling.
class ReadingFrame extends StatelessWidget {
  const ReadingFrame(
    this.r,
    this.session,
    this.book,
    this.places, {
    required this.close,
    required this.escape,
    required this.find,
    required this.contents,
    required this.controls,
    required this.busy,
    required this.page,
    required this.body,
    super.key,
  });
  final ReadingSession r;
  final LibrarySession session;
  final CatalogBook book;
  final Places places;
  final VoidCallback close, escape, find, contents;
  final bool controls, busy;
  final Widget? page;
  final Widget body;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final pageMode = page != null;
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): escape,
        if (pageMode) ...{
          const SingleActivator(LogicalKeyboardKey.keyF, control: true): find,
          const SingleActivator(LogicalKeyboardKey.keyF, meta: true): find,
          if (!controls) ...{
            const SingleActivator(LogicalKeyboardKey.pageDown): () =>
                r.turnPage?.call(true),
            const SingleActivator(LogicalKeyboardKey.pageUp): () =>
                r.turnPage?.call(false),
            if (r.look.paged) ...{
              const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                  r.turnPage?.call(true),
              const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                  r.turnPage?.call(false),
              const SingleActivator(LogicalKeyboardKey.space): () =>
                  r.turnPage?.call(true),
              const SingleActivator(
                LogicalKeyboardKey.space,
                shift: true,
              ): () =>
                  r.turnPage?.call(false),
            },
          },
        },
        if (d.couch && r.playing) ...{
          const SingleActivator(LogicalKeyboardKey.select): r.pause,
          const SingleActivator(LogicalKeyboardKey.enter): r.pause,
        },
        if (r.focus)
          const SingleActivator(LogicalKeyboardKey.mediaPlayPause): r.toggle,
        if (r.focus) ...{
          const SingleActivator(LogicalKeyboardKey.space): r.toggle,
          const SingleActivator(LogicalKeyboardKey.mediaRewind): () =>
              r.sentence(-1),
          const SingleActivator(LogicalKeyboardKey.mediaFastForward): () =>
              r.sentence(1),
          if (!d.couch) ...{
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
                r.sentence(-1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
                r.sentence(1),
          },
        },
      },
      child: Focus(
        autofocus: !d.couch || r.focus,
        child: ColoredBox(
          color: r.focus ? base : pageColor(r),
          child: SafeArea(
            child: r.focus && d.couch
                ? RemoteFocus(session, book, r)
                : r.focus
                ? FocusFrame(session, book, r, close: close, busy: busy)
                : pageMode
                ? page!
                : Column(
                    children: [
                      if (!r.playing)
                        Padding(
                          padding: const EdgeInsets.fromLTRB(12, 6, 12, 12),
                          child: Row(
                            children: [
                              circle(
                                context.words.clientCloseBook,
                                Icons.close,
                                close,
                                tint: pageInk(r),
                              ),
                              gap(10),
                              Expanded(
                                child: text(
                                  book.title,
                                  d.couch ? 25 : 17,
                                  bold: true,
                                  color: pageInk(r),
                                  lines: 1,
                                  align: TextAlign.center,
                                ),
                              ),
                              gap(10),
                              circle(
                                context.words.clientFindInBook,
                                Icons.search,
                                find,
                                tint: pageInk(r),
                              ),
                              BookmarkButton(places, r),
                              circle(
                                context.words.libraryBookChapters,
                                Icons.format_list_numbered,
                                contents,
                                tint: pageInk(r),
                              ),
                            ],
                          ),
                        ),
                      if (busy) const LinearProgressIndicator(),
                      Expanded(child: body),
                      if (!r.playing) ReadingTools(session, book, r),
                      LinearProgressIndicator(
                        semanticsLabel: context.words.clientChapterProgress,
                        value: r.fraction,
                        color: r.prefs.lineColor,
                        minHeight: d.couch ? 4 : 2.5,
                        backgroundColor: glass,
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}
