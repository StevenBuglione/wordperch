import 'focus/remote.dart';
import 'focus/frame.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../data/catalog.dart';
import 'components.dart';
import 'display_options.dart';
import 'library_session.dart';
import 'reading_session.dart';

/// Keyboard commands are scoped to the active reading surface. Modal sheets
/// and the in-book conversation have their own focus and back handling.
class ReadingFrame extends StatelessWidget {
  const ReadingFrame(
    this.r,
    this.session,
    this.book, {
    required this.close,
    required this.escape,
    required this.find,
    required this.controls,
    required this.busy,
    required this.page,
    required this.dock,
    super.key,
  });
  final ReadingSession r;
  final LibrarySession session;
  final CatalogBook book;

  final VoidCallback close, escape, find;
  final bool controls, busy;
  final Widget? page;
  final Widget dock;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final pageMode = page != null;
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): escape,
        if (pageMode && !d.couch) ...{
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
          color: r.focus ? Colors.black : pageColor(r),
          child: SafeArea(
            child: r.focus && d.couch
                ? RemotePlayer(session, book, r)
                : r.focus
                ? FocusFrame(
                    session,
                    book,
                    r,
                    close: close,
                    busy: busy,
                    dock: dock,
                  )
                : page!,
          ),
        ),
      ),
    );
  }
}
