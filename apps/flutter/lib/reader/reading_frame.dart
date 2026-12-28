import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../ui/ground.dart';
import '../ui/motion.dart';
import 'artwork.dart';
import 'components.dart';
import 'display_options.dart';
import 'focus/canvas.dart';
import 'focus/frame.dart';
import 'focus/menu.dart';
import 'library_session.dart';
import 'page_room.dart';
import 'reading_session.dart';

Map<ShortcutActivator, VoidCallback> pageKeys(
  BuildContext context,
  ReadingSession r,
) {
  void next() => r.turnPage?.call(true);
  void previous() => r.turnPage?.call(false);
  return {
    const SingleActivator(LogicalKeyboardKey.pageDown): next,
    const SingleActivator(LogicalKeyboardKey.pageUp): previous,
    if (pagesTurn(context, r.look)) ...{
      const SingleActivator(LogicalKeyboardKey.arrowRight): next,
      const SingleActivator(LogicalKeyboardKey.arrowLeft): previous,
      const SingleActivator(LogicalKeyboardKey.space): next,
      const SingleActivator(LogicalKeyboardKey.space, shift: true): previous,
    },
  };
}

Map<ShortcutActivator, VoidCallback> focusKeys(ReadingSession r) => {
  const SingleActivator(LogicalKeyboardKey.mediaPlayPause): r.toggle,
  const SingleActivator(LogicalKeyboardKey.space): r.toggle,
  const SingleActivator(LogicalKeyboardKey.mediaRewind): () => r.sentence(-1),
  const SingleActivator(LogicalKeyboardKey.mediaFastForward): () =>
      r.sentence(1),
  const SingleActivator(LogicalKeyboardKey.arrowLeft): () => r.sentence(-1),
  const SingleActivator(LogicalKeyboardKey.arrowRight): () => r.sentence(1),
};

class CornerKeys extends StatelessWidget {
  const CornerKeys(
    this.r, {
    required this.leave,
    required this.step,
    required this.child,
    super.key,
  });
  final ReadingSession r;
  final VoidCallback leave;
  final ValueChanged<int>? step;
  final Widget child;

  static final _press = {
    const SingleActivator(LogicalKeyboardKey.space),
    const SingleActivator(LogicalKeyboardKey.space, shift: true),
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.openOver,
    child: child,
    builder: (context, child) => CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): leave,
        if (!r.openOver.any)
          if (!r.listening)
            ...((r.focus ? focusKeys(r) : pageKeys(context, r))
              ..removeWhere((key, _) => _press.contains(key)))
          else if (step case final step?) ...{
            const SingleActivator(LogicalKeyboardKey.arrowLeft): () => step(-1),
            const SingleActivator(LogicalKeyboardKey.arrowRight): () => step(1),
          },
      },
      child: child!,
    ),
  );
}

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
    this.extras,
    this.keys,
    super.key,
  });
  final ReadingSession r;
  final LibrarySession session;
  final CatalogBook book;

  final VoidCallback close, escape, find;
  final bool controls, busy;
  final Widget? page;
  final FocusNode? keys;
  final List<PlayerAction> Function(BuildContext trigger)? extras;
  final Widget Function({ValueChanged<BuildContext>? display}) dock;

  static const _copyKeys = [
    SingleActivator(LogicalKeyboardKey.keyC, control: true),
    SingleActivator(LogicalKeyboardKey.keyC, meta: true),
  ];

  KeyEventResult _copySelected(FocusNode _, KeyEvent event) {
    final focused = FocusManager.instance.primaryFocus?.context;
    final inText =
        focused?.findAncestorWidgetOfExactType<EditableText>() != null;
    final asked = _copyKeys.any(
      (keys) => keys.accepts(event, HardwareKeyboard.instance),
    );
    if (!asked || inText || r.copySelected?.call() != true) {
      return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final pageMode = page != null;
    final edges = pageMode && pageMeetsEdges(context);
    final content = SafeArea(
      top: !edges,
      bottom: !edges,
      child: r.focus
          ? FocusFrame(
              session,
              book,
              r,
              close: close,
              busy: busy,
              dock: dock,
              extras: extras,
            )
          : page!,
    );
    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.escape): escape,
        if (pageMode) ...{
          const SingleActivator(LogicalKeyboardKey.keyF, control: true): find,
          const SingleActivator(LogicalKeyboardKey.keyF, meta: true): find,
          if (!controls) ...pageKeys(context, r),
        },
        if (r.focus) ...focusKeys(r),
      },
      child: Focus(
        focusNode: keys,
        autofocus: true,
        onKeyEvent: pageMode ? _copySelected : null,
        child: r.focus && d.mobile
            ? ListenableBuilder(
                listenable: r.turns,
                child: content,
                builder: (_, child) => MobileFocusCanvas(
                  session,
                  book,
                  r,
                  playing: r.playing || r.turns.dark,
                  turning: r.turns.active,
                  child: child!,
                ),
              )
            : r.focus && !r.playing
            ? BookLight(session, book, content, dim: .66)
            : _Paper(
                animate: d.mobile && !r.focus && !r.playing,
                color: r.focus || r.playing
                    ? Colors.black
                    : PageTone.of(context, r).palette(context).background,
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
    return ToneGround(
      widget.color,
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
