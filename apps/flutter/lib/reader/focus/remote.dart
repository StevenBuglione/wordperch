import 'dart:async';
import 'light.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../../data/catalog.dart';
import '../../domain/text_anchor.dart';
import '../../kit.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'remote_key.dart';
import 'remote_bar.dart';
import 'stage.dart';

/// Kotlin RemotePlayer has two rows and a chapter rail. Give every control
/// an explicit D-pad destination independent of the title or menu width.
class RemotePlayer extends StatefulWidget {
  const RemotePlayer(this.session, this.book, this.r, {this.page, super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final PageActions? page;
  @override
  State<RemotePlayer> createState() => _RemotePlayerState();
}

class _RemotePlayerState extends State<RemotePlayer> {
  static const transport = [
    PlayerTarget.previous,
    PlayerTarget.play,
    PlayerTarget.ahead,
    PlayerTarget.speed,
    PlayerTarget.more,
    PlayerTarget.display,
  ];
  bool get isPage => widget.page != null;
  PlayerTarget get mainKey =>
      isPage ? PlayerTarget.contents : PlayerTarget.play;
  List<PlayerTarget> get lowerKeys => [
    ...RemoteBar.modes,
    if (isPage) PlayerTarget.contents,
    if (widget.page?.ask != null) ...[PlayerTarget.ask, PlayerTarget.xray],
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
    go(mainKey);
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
    // Leave system Back to PopScope. Android also delivers a raw key.
    if (current == PlayerTarget.track) {
      final rewind = left || key == LogicalKeyboardKey.mediaRewind;
      if (rewind || right || key == LogicalKeyboardKey.mediaFastForward) {
        preview.value =
            ((preview.value ?? r.fraction) + (rewind ? -.025 : .025)).clamp(
              0,
              1,
            );
      } else if (up) {
        go(isPage ? PlayerTarget.display : PlayerTarget.play);
      } else if (key == LogicalKeyboardKey.escape) {
        cancel();
      } else if (down) {
        go(isPage ? mainKey : PlayerTarget.focus);
      } else if (select || key == LogicalKeyboardKey.mediaPlayPause) {
        confirm();
      } else {
        return KeyEventResult.ignored;
      }
    } else {
      final lower = lowerKeys.contains(current);
      final row = isPage
          ? [...lowerKeys, PlayerTarget.more, PlayerTarget.display]
          : lower
          ? lowerKeys
          : transport;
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
          go(mainKey);
        }
      });
    }
    final w = context.words;
    bool option(String name) =>
        StyleScope.of(
          context,
        )?.settings.chrome.enabled(name, fallback: false) ??
        false;
    final controls = RemoteBar(
      widget.session,
      widget.book,
      r,
      nodes,
      preview,
      page: widget.page,
      atTrack: atTrack,
      confirm: confirm,
      seek: seek,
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
          if (!isPage)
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
          if (!isPage &&
              !r.playing &&
              option('sentence') &&
              !r.playback.sentences)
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
