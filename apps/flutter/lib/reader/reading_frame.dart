import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../data/catalog.dart';
import '../ui/motion.dart';
import '../ui/tones.dart';
import 'artwork.dart';
import 'components.dart';
import 'display_options.dart';
import 'focus/frame.dart';
import 'focus/remote.dart';
import 'library_session.dart';
import 'reading_dock.dart';
import 'reading_session.dart';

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
    this.remoteDock,
    super.key,
  });
  final ReadingSession r;
  final LibrarySession session;
  final CatalogBook book;

  final VoidCallback close, escape, find;
  final bool controls, busy;
  final Widget? page;
  final ReadingDock? remoteDock;
  final Widget Function({ValueChanged<BuildContext>? display}) dock;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final pageMode = page != null;
    final content = SafeArea(
      child: r.focus && d.couch
          ? RemotePlayer(session, book, r, dock: remoteDock)
          : r.focus
          ? FocusFrame(session, book, r, close: close, busy: busy, dock: dock)
          : page!,
    );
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
        child: r.focus && d.mobile && !d.short
            ? ColoredBox(
                color: Colors.black,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    IgnorePointer(
                      child: AnimatedOpacity(
                        opacity: r.playing ? 0 : 1,
                        curve: curve,
                        duration: motion(context, r.playing ? 140 : 220),
                        child: ToneScope(
                          Tones.of(context) == Tones.contrast
                              ? Tones.contrast
                              : Tones.phoneDark,
                          child: BookLight(
                            session,
                            book,
                            const SizedBox.expand(),
                            immersive: true,
                            dim: .44,
                            navigation: true,
                          ),
                        ),
                      ),
                    ),
                    content,
                  ],
                ),
              )
            : r.focus && !r.playing
            ? BookLight(session, book, content, dim: .66)
            : _Paper(
                animate: d.mobile && !r.focus && !r.playing,
                color: r.focus || r.playing
                    ? Colors.black
                    : PageTone.of(r).palette(context).background,
                child: content,
              ),
      ),
    );
  }
}

class _Paper extends StatefulWidget {
  const _Paper({
    required this.color,
    required this.animate,
    required this.child,
  });

  final Color color;
  final bool animate;
  final Widget child;

  @override
  State<_Paper> createState() => _PaperState();
}

class _PaperState extends State<_Paper> {
  Color? previous;

  @override
  void didUpdateWidget(_Paper oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.animate || !oldWidget.animate) {
      previous = null;
    } else if (widget.color != oldWidget.color) {
      previous = oldWidget.color;
    }
  }

  @override
  Widget build(BuildContext context) {
    final duration = motion(context, 230);
    return ColoredBox(
      color: widget.color,
      child: Stack(
        fit: StackFit.expand,
        children: [
          widget.child,
          if (previous != null && duration != Duration.zero)
            Positioned.fill(
              child: IgnorePointer(
                child: TweenAnimationBuilder<Color?>(
                  key: ValueKey(widget.color),
                  duration: duration,
                  curve: curve,
                  tween: ColorTween(
                    begin: previous,
                    end: previous!.withValues(alpha: 0),
                  ),
                  builder: (_, color, _) => ColoredBox(color: color!),
                  onEnd: () => setState(() => previous = null),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
