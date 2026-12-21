import 'dart:async';

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/material.dart';

import '../../domain/focus_line.dart';
import '../../kit.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'word.dart';

class FocusStage extends StatefulWidget {
  const FocusStage(
    this.r, {
    required this.toggle,
    required this.preview,
    super.key,
  });
  final ReadingSession r;
  final VoidCallback toggle;
  final ValueNotifier<double?> preview;
  @override
  State<FocusStage> createState() => _FocusStageState();
}

class _FocusStageState extends State<FocusStage> {
  Record? layout;
  Timer? hint;
  int? initial;
  double drag = 0;
  @override
  void dispose() {
    hint?.cancel();
    super.dispose();
  }

  void adjust(DragUpdateDetails e) {
    drag += e.delta.dy;
    if (initial == null || drag.abs() <= 20) return;
    widget.r.paceStep(initial! - (drag / 42).round());
    hint?.cancel();
    setState(
      () => hint = Timer(
        const Duration(milliseconds: 1200),
        () => setState(() => hint = null),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = widget.r, d = displayOf(context);
    final accessible = !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    final scaler = MediaQuery.textScalerOf(context);
    final p = r.playback;
    return LayoutBuilder(
      builder: (c, box) {
        final wide = box.maxWidth > box.maxHeight && box.maxHeight < 560;
        final upright = d.mobile && !wide;
        final serif = focusTypeface(context, r.look) == 'serif';
        final size = d.couch
            ? switch (p.count) {
                2 => 96.0,
                3 => 80.0,
                _ => 112.0,
              }
            : d.mobile
            ? (upright && serif
                  ? 58.0
                  : wide
                  ? 52.0
                  : 48.0)
            : p.count == 1 && d.split
            ? 90.0
            : 64.0;
        final metrics = WordMetrics(size, scaler, serif, .5, centered: upright);
        final split =
            upright && !accessible && (r.look.focusVoice || r.look.words == 1);
        final signature = (
          r,
          r.text,
          split ? box.maxWidth : null,
          split,
          serif,
          scaler,
          accessible,
        );
        if (layout != signature) {
          layout = signature;
          p.layout(
            FocusLine(
              r.text,
              fits: split ? (w) => metrics.fits(w, box.maxWidth - 52) : null,
            ),
            r.offset,
            accessible: accessible,
          );
        }
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onTap: widget.toggle,
          onVerticalDragStart: (e) {
            initial = e.localPosition.dx >= box.maxWidth - 60
                ? r.look.speedIndex
                : null;
            drag = 0;
          },
          onVerticalDragUpdate: adjust,
          onHorizontalDragStart: (_) => drag = 0,
          onHorizontalDragUpdate: (e) => drag += e.delta.dx,
          onHorizontalDragEnd: (_) {
            if (drag.abs() > 48) r.sentence(drag < 0 ? 1 : -1);
          },
          child: Stack(
            fit: StackFit.expand,
            children: [
              ValueListenableBuilder<double?>(
                valueListenable: widget.preview,
                builder: (c, fraction, _) {
                  final value = fraction == null ? r.word : p.preview(fraction);
                  if (accessible) {
                    return Center(
                      child: SingleChildScrollView(
                        padding: EdgeInsets.symmetric(
                          horizontal: d.couch ? 160 : 24,
                        ),
                        child: Semantics(
                          liveRegion: true,
                          child: Text(
                            value,
                            style: type(
                              d.couch ? 44 : 26,
                              book: true,
                              height: 1.45,
                            ),
                            textAlign: TextAlign.center,
                          ),
                        ),
                      ),
                    );
                  }
                  final word = Align(
                    alignment: Alignment(
                      0,
                      d.couch ? 0 : (wide || box.maxHeight < 720 ? -.12 : 0),
                    ),
                    child: FocusWord(
                      metrics,
                      value,
                      phrase: p.count > 1,
                      tv: d.couch,
                      showAnchor:
                          !upright &&
                          (!d.readerChrome || d.short || !r.playing),
                    ),
                  );
                  if (!upright) return word;
                  return TweenAnimationBuilder<double>(
                    tween: Tween(begin: .95, end: 1),
                    duration: motion(c, 240),
                    curve: curve,
                    builder: (_, scale, child) =>
                        Transform.scale(scale: scale, child: child),
                    child: word,
                  );
                },
              ),
              if (hint != null && r.playing)
                Positioned(
                  top: 22,
                  left: 0,
                  right: 0,
                  child: Center(
                    child: text(
                      context.words.readerWpm(r.wpm),
                      17,
                      color: muted,
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}
