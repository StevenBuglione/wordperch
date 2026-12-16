import 'dart:async';
import 'progress.dart';
import 'light.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../../data/catalog.dart';
import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_icons.dart';
import '../reading_session.dart';
import 'menu.dart';
import 'remote_key.dart';
import 'remote_track.dart';
import 'stage.dart';

/// Kotlin RemotePlayer has two rows and a chapter rail. Give every control
/// an explicit D-pad destination independent of the title or menu width.
class RemoteFocus extends StatefulWidget {
  const RemoteFocus(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  @override
  State<RemoteFocus> createState() => _RemoteFocusState();
}

class _RemoteFocusState extends State<RemoteFocus> {
  static const transport = [
    PlayerTarget.previous,
    PlayerTarget.play,
    PlayerTarget.ahead,
    PlayerTarget.speed,
    PlayerTarget.more,
    PlayerTarget.display,
  ];
  static const modes = [
    PlayerTarget.focus,
    PlayerTarget.listen,
    PlayerTarget.page,
  ];
  final nodes = {
    for (final target in PlayerTarget.values)
      target: FocusNode(debugLabel: target.name),
  };
  final preview = ValueNotifier<double?>(null);
  final playing = FocusNode();
  ReadingSession get r => widget.r;
  bool? _lastPlay;
  Timer? pace;
  late int lastSpeed;
  void speedChanged() {
    if (r.wpm == lastSpeed) return;
    lastSpeed = r.wpm;
    pace?.cancel();
    setState(
      () => pace = Timer(const Duration(milliseconds: 1500), () {
        if (mounted) setState(() => pace = null);
      }),
    );
  }

  bool get atTrack => nodes[PlayerTarget.track]!.hasPrimaryFocus;
  void go(PlayerTarget target) => nodes[target]!.requestFocus();

  @override
  void initState() {
    super.initState();
    lastSpeed = r.wpm;
    r.addListener(speedChanged);
    nodes[PlayerTarget.track]!.addListener(_trackChanged);
  }

  void _trackChanged() {
    if (!mounted) return;
    if (!atTrack) preview.value = null;
    r.cancelSeek = atTrack ? cancel : null;
    setState(() {});
  }

  void cancel() {
    preview.value = null;
    go(PlayerTarget.play);
  }

  void seek(double fraction) {
    var at = (r.text.length * fraction).round().clamp(0, r.text.length);
    if (!validOffsets(r.text, at, at) && at > 0) at--;
    r.seek(at);
    cancel();
  }

  void confirm() {
    final pending = preview.value;
    if (pending == null) {
      cancel();
    } else {
      seek(pending);
    }
  }

  @override
  void dispose() {
    r.removeListener(speedChanged);
    pace?.cancel();
    r.cancelSeek = null;
    for (final n in nodes.values) {
      n.dispose();
    }
    playing.dispose();
    preview.dispose();
    super.dispose();
  }

  KeyEventResult move(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final key = event.logicalKey;
    final down = key == LogicalKeyboardKey.arrowDown,
        up = key == LogicalKeyboardKey.arrowUp;
    final left = key == LogicalKeyboardKey.arrowLeft,
        right = key == LogicalKeyboardKey.arrowRight;
    final select =
        key == LogicalKeyboardKey.enter ||
        key == LogicalKeyboardKey.select ||
        key == LogicalKeyboardKey.numpadEnter;
    if (r.playing) {
      if (select || down) {
        r.pause();
      } else if (left || right) {
        r.sentence(left ? -1 : 1);
      } else {
        return KeyEventResult.ignored;
      }
      return KeyEventResult.handled;
    }
    final current = nodes.keys
        .where((k) => nodes[k]!.hasPrimaryFocus)
        .firstOrNull;
    if (current == null) return KeyEventResult.ignored;
    if (current == PlayerTarget.track) {
      final rewind = left || key == LogicalKeyboardKey.mediaRewind;
      if (rewind || right || key == LogicalKeyboardKey.mediaFastForward) {
        preview.value =
            ((preview.value ?? r.fraction) + (rewind ? -.025 : .025)).clamp(
              0,
              1,
            );
        // Android sends system Back to PopScope. Do not also consume it
        // as a keyboard shortcut before the route processes that action.
      } else if (up || key == LogicalKeyboardKey.escape) {
        cancel();
      } else if (down) {
        go(PlayerTarget.focus);
      } else if (select || key == LogicalKeyboardKey.mediaPlayPause) {
        confirm();
      } else {
        return KeyEventResult.ignored;
      }
    } else {
      final lower = modes.contains(current);
      final row = lower ? modes : transport;
      final i = row.indexOf(current);
      if (left || right) {
        go(row[(i + (left ? -1 : 1)).clamp(0, row.length - 1)]);
      } else if (lower && up || !lower && down) {
        go(PlayerTarget.track);
      } else if (!up && !down) {
        return KeyEventResult.ignored;
      }
    }
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) {
    if (_lastPlay != r.playing) {
      _lastPlay = r.playing;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        if (r.playing) {
          playing.requestFocus();
        } else {
          go(PlayerTarget.play);
        }
      });
    }
    final w = context.words;
    final style = StyleScope.of(context)?.settings.chrome;
    bool option(String key) => style?.enabled(key, fallback: false) ?? false;
    final compact = option('compactPlayer');
    final chapter = r.chapter(r.href);
    final heading = chapter == null
        ? w.readerThisSection
        : w.readerNumberedChapter(chapter);
    void menu(bool more) => focusMenu(
      context,
      r,
      more: more,
      tv: true,
      inset: EdgeInsets.fromLTRB(92, 60, 92, compact ? 334 : 354),
    );
    Widget key(
      PlayerTarget target,
      String label,
      VoidCallback action, {
      PageIcon? icon,
    }) => RemoteKey(
      target,
      nodes[target]!,
      label,
      action,
      icon: icon,
      selected: modes.contains(target) ? target == PlayerTarget.focus : null,
    );
    final title = Expanded(
      child: Row(
        children: [
          if (option('playerArt') && !compact) ...[
            BookCover(widget.session, widget.book, 70),
            gap(18),
          ],
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (chapter != null) ...[
                  text(heading, compact ? 23 : 26, color: muted, lines: 1),
                  gap(8),
                ],
                text(
                  widget.book.title,
                  compact ? 40 : 52,
                  bold: true,
                  lines: compact ? 1 : 2,
                  height: 1.06,
                ),
              ],
            ),
          ),
        ],
      ),
    );
    final spacing = compact ? 14.0 : 20.0;
    final controls = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        atTrack ? ProgressPopover(r, tv: true) : const SizedBox.shrink(),
        Row(
          children: [
            title,
            gap(spacing),
            key(
              PlayerTarget.previous,
              w.readerChromeBackSentence,
              () => r.sentence(-1),
              icon: PageIcon.backSentence,
            ),
            gap(spacing),
            key(PlayerTarget.play, w.readerChromePlay, r.toggle),
            gap(spacing),
            key(
              PlayerTarget.ahead,
              w.readerChromeAheadSentence,
              () => r.sentence(1),
              icon: PageIcon.aheadSentence,
            ),
            gap(spacing),
            Expanded(
              child: Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  Flexible(
                    child: key(
                      PlayerTarget.speed,
                      w.tvReaderWpm(r.wpm),
                      () => r.paceStep(
                        (r.look.speedIndex + 1) % r.look.speeds.length,
                      ),
                    ),
                  ),
                  gap(spacing),
                  key(
                    PlayerTarget.more,
                    w.readerChromeMore,
                    () => menu(true),
                    icon: PageIcon.ellipsis,
                  ),
                  gap(spacing),
                  key(
                    PlayerTarget.display,
                    w.settingsDisplay,
                    () => menu(false),
                    icon: PageIcon.type,
                  ),
                ],
              ),
            ),
          ],
        ),
        gap(compact ? 10 : 20),
        RemoteTrack(
          r,
          nodes[PlayerTarget.track]!,
          preview,
          heading,
          label: option('playerProgress'),
          confirm: confirm,
          jump: seek,
        ),
        gap(compact ? 12 : 24),
        Row(
          children: [
            key(PlayerTarget.focus, w.settingsFocus, () {}),
            gap(16),
            key(PlayerTarget.listen, w.settingsListen, r.listen),
            gap(16),
            key(PlayerTarget.page, w.settingsPage, () => r.mode(false)),
          ],
        ),
      ],
    );
    return Focus(
      onKeyEvent: move,
      child: Stack(
        fit: StackFit.expand,
        children: [
          AnimatedOpacity(
            opacity: r.playing ? 0 : 1,
            duration: motion(context, r.playing ? 140 : 0),
            child: PlayerLight(widget.session, widget.book.id),
          ),
          Focus(
            focusNode: playing,
            canRequestFocus: r.playing,
            child: FocusStage(r, toggle: r.toggle, preview: preview),
          ),
          if (r.playing && pace != null)
            Positioned(
              top: 70,
              left: 0,
              right: 0,
              child: Center(
                child: text(w.tvReaderWpm(r.wpm), 25, color: muted),
              ),
            ),
          if (!r.playing && option('sentence') && !r.playback.sentences)
            Align(
              alignment: const Alignment(0, .255),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 1220),
                child: ValueListenableBuilder<double?>(
                  valueListenable: preview,
                  builder: (c, point, _) => Text(
                    r.playback.contextAt(point),
                    style: type(
                      34,
                      book: true,
                      color: muted,
                    ).copyWith(fontStyle: FontStyle.italic),
                    textAlign: TextAlign.center,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ),
            ),
          if (r.playing)
            Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              child: LinearProgressIndicator(
                semanticsLabel: w.clientChapterProgress,
                value: r.fraction,
                minHeight: 4,
                color: gold,
                backgroundColor: glass,
              ),
            ),
          Positioned(
            left: 92,
            right: 92,
            bottom: 60,
            child: IgnorePointer(
              ignoring: r.playing,
              child: ExcludeFocus(
                excluding: r.playing,
                child: ExcludeSemantics(
                  excluding: r.playing,
                  child: AnimatedOpacity(
                    opacity: r.playing ? 0 : 1,
                    duration: motion(context, r.playing ? 140 : 0),
                    child: controls,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
