import 'progress.dart';
import 'light.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../../data/catalog.dart';
import '../../kit.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_heading.dart';
import '../page_icons.dart';

import '../page_timeline.dart';
import '../reading_session.dart';
import 'menu.dart';
import 'speed.dart';
import 'stage.dart';
import 'transport.dart';

/// Pausing reveals the controls around the fixed word. No part of the
/// control layer participates in measuring or positioning that word.
class FocusFrame extends StatefulWidget {
  const FocusFrame(
    this.session,
    this.book,
    this.r, {
    required this.close,
    required this.busy,
    required this.dock,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final VoidCallback close;
  final bool busy;
  final Widget dock;
  @override
  State<FocusFrame> createState() => _FocusFrameState();
}

class _FocusFrameState extends State<FocusFrame> {
  final preview = ValueNotifier<double?>(null);
  final lower = GlobalKey();
  bool hidden = false;
  double pull = 0;

  @override
  void dispose() {
    preview.dispose();
    super.dispose();
  }

  Widget dismissible(Widget child) => GestureDetector(
    behavior: HitTestBehavior.translucent,
    onVerticalDragStart: (_) => pull = 0,
    onVerticalDragUpdate: (e) => pull += e.delta.dy,
    onVerticalDragEnd: (_) {
      if (pull > 48) setState(() => hidden = true);
    },
    child: child,
  );

  @override
  Widget build(BuildContext context) {
    final r = widget.r, w = context.words;
    final visible = !hidden && !r.playing;
    final style = StyleScope.of(context)?.settings.chrome;
    // The Kotlin browser does not treat enabling the semantic tree as
    // Android touch exploration. Keep the word view in accessible web.
    final accessible = !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    final elapsed = style?.enabled('playerProgress', fallback: false) ?? false;
    final sentence = style?.enabled('sentence', fallback: false) ?? false;
    return ToneScope(
      Tones.dark,
      child: LayoutBuilder(
        builder: (c, box) {
          final width = box.maxWidth, height = box.maxHeight;
          final short = height < 510, compact = width < 660;
          final stacked =
              !short && (width < 520 || height > width && width < 820);
          final slim =
              height < 620 ||
              style?.enabled('compactPlayer', fallback: false) == true;
          final margin = short
              ? 22.0
              : compact
              ? 24.0
              : math.min(width * .052, 100.0);
          final side = compact ? 12.0 : margin - 10;
          final bottom = short
              ? 8.0
              : compact
              ? 16.0
              : math.min(height * .055, 62.0);
          void display() {
            final depth = lower.currentContext?.size?.height ?? 120;
            focusMenu(
              c,
              r,
              more: false,
              inset: EdgeInsets.fromLTRB(
                12,
                12,
                margin,
                short ? 14 : math.min(depth + bottom + 12, height * .43),
              ),
            );
          }

          final header = Row(
            children: [
              pageButton(w.clientCloseBook, PageIcon.chevronLeft, widget.close),
              if (short) Expanded(child: widget.dock) else const Spacer(),
              pageButton(
                w.readerChromeMore,
                PageIcon.ellipsis,
                () => focusMenu(
                  c,
                  r,
                  more: true,
                  inset: EdgeInsets.fromLTRB(
                    12,
                    compact || short ? 68 : 82,
                    side,
                    12,
                  ),
                ),
              ),
            ],
          );
          final transport = FocusTransport(
            r,
            small: slim || !stacked && width < 820,
          );
          final tools = Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Flexible(child: FocusSpeed(r)),
              gap(8),
              pageButton(w.settingsDisplay, PageIcon.type, display),
            ],
          );
          final heading = PageHeading(
            widget.session,
            widget.book,
            r,
            quiet: false,
            slim: slim,
            stacked: stacked,
          );
          final controls = ProgressControls(
            r,
            (toggle, hide) => Column(
              key: lower,
              mainAxisSize: MainAxisSize.min,
              children: [
                if (sentence && !accessible && height >= (stacked ? 740 : 620))
                  Padding(
                    padding: EdgeInsets.only(bottom: compact ? 20 : 32),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 610),
                      child: ValueListenableBuilder<double?>(
                        valueListenable: preview,
                        builder: (c, point, _) => Text(
                          r.playback.contextAt(point),
                          textAlign: TextAlign.center,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: type(
                            compact ? 17 : 21,
                            book: true,
                            color: muted,
                            height: 1.35,
                          ).copyWith(fontStyle: FontStyle.italic),
                        ),
                      ),
                    ),
                  ),
                if (stacked || width < 470) ...[
                  OverflowBar(
                    alignment: MainAxisAlignment.spaceBetween,
                    overflowAlignment: OverflowBarAlignment.end,
                    spacing: slim ? 6 : 12,
                    overflowSpacing: slim ? 6 : 12,
                    children: [
                      IntrinsicWidth(child: heading),
                      tools,
                    ],
                  ),
                  if (!stacked) transport,
                ] else
                  Row(
                    children: [
                      Expanded(child: heading),
                      gap(slim ? 6 : 12),
                      transport,
                      gap(slim ? 6 : 12),
                      Expanded(
                        child: Align(
                          alignment: Alignment.centerRight,
                          child: tools,
                        ),
                      ),
                    ],
                  ),
                PageTimeline(
                  r,
                  showLabel: elapsed,
                  toggleInfo: toggle,
                  hideInfo: hide,
                  onPreview: (v) => preview.value = v,
                ),
                if (stacked) ...[gap(slim ? 6 : 16), transport],
                if (!short) ...[gap(slim ? 4 : 10), widget.dock],
              ],
            ),
          );
          return Stack(
            fit: StackFit.expand,
            children: [
              FocusStage(
                r,
                preview: preview,
                toggle: () {
                  if (hidden) {
                    setState(() => hidden = false);
                    return;
                  }
                  r.toggle();
                },
              ),
              IgnorePointer(
                ignoring: !visible,
                child: ExcludeFocus(
                  excluding: !visible,
                  child: ExcludeSemantics(
                    excluding: !visible,
                    child: AnimatedOpacity(
                      opacity: visible ? 1 : 0,
                      duration: visible ? Duration.zero : motion(context, 140),
                      child: Stack(
                        children: [
                          Positioned.fill(
                            child: PlayerLight(widget.session, widget.book.id),
                          ),
                          Positioned(
                            left: side,
                            right: side,
                            top: compact || short ? 8 : 20,
                            child: dismissible(header),
                          ),
                          Positioned(
                            left: margin,
                            right: margin,
                            bottom: bottom,
                            child: dismissible(controls),
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              if (r.playing) ...[
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: LinearProgressIndicator(
                    semanticsLabel: w.clientChapterProgress,
                    minHeight: 2,
                    value: r.fraction,
                    color: gold,
                    backgroundColor: glass,
                  ),
                ),
                Positioned.fill(
                  child: Semantics(
                    button: true,
                    label: w.readerPlaybackPause,
                    onTap: r.pause,
                  ),
                ),
              ],
              if (widget.busy)
                const Align(
                  alignment: Alignment.topCenter,
                  child: LinearProgressIndicator(),
                ),
            ],
          );
        },
      ),
    );
  }
}
