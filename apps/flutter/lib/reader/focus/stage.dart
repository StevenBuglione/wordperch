import 'dart:async';

import 'package:flutter/foundation.dart' show ValueListenable, kIsWeb;
import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/focus_line.dart';
import '../../domain/focus_pace.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../live/clear.dart';
import '../player_pull.dart';
import '../reading_session.dart';
import 'mobile_word.dart';
import 'palette.dart';
import 'profile.dart';
import 'word.dart';

class FocusStage extends StatefulWidget {
  const FocusStage(
    this.r, {
    required this.toggle,
    required this.preview,
    this.controls,
    this.heading,
    this.beneath = 0,
    super.key,
  });
  final ReadingSession r;
  final ValueListenable<double>? controls, heading;
  final double beneath;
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
  FocusProfile? dimmer;
  bool dimHint = false;
  bool finePace = false;
  int? previewSpeed;
  void endDrag({required bool commit}) {
    if (dimmer case final profile?) {
      if (!commit && initial != null) profile.brightness(initial!);
      unawaited(profile.flush());
    } else if (finePace) {
      final r = widget.r;
      r.playback.previewPace = null;
      if (commit && previewSpeed != null && previewSpeed != r.wpm) {
        r.pace(previewSpeed!, keepClock: true);
      }
      if (!commit) {
        hint?.cancel();
        hint = null;
      }
      setState(() => previewSpeed = null);
    }
    initial = null;
    dimmer = null;
    finePace = false;
  }

  @override
  void dispose() {
    hint?.cancel();
    if (finePace) widget.r.playback.previewPace = null;
    super.dispose();
  }

  double aboveTitle(double wordFoot) {
    final room = widget.r.titleRoom;
    if (room.wordFoot.value != wordFoot) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) room.wordFoot.value = wordFoot;
      });
    }
    return (room.top.value ?? double.infinity) - 10;
  }

  void rest() {
    final r = widget.r;
    if (!r.playing) return;
    r.holding.value = true;
    r.pause();
  }

  void carryOn() {
    final r = widget.r;
    if (!r.holding.value) return;
    r.holding.value = false;
    if (!r.playing) r.toggle();
  }

  void adjust(DragUpdateDetails e) {
    drag += e.delta.dy;
    if (initial == null || !finePace && drag.abs() <= 20) return;
    if (dimmer case final profile?) {
      profile.brightness(initial! - (drag / 2.8).round());
    } else if (finePace) {
      final r = widget.r;
      final next = FocusPace(r.look.phoneTop).drag(initial!, drag);
      if (next == (previewSpeed ?? initial)) return;
      Haptics.step(next, low: FocusPace.minimum, high: r.look.phoneTop);
      previewSpeed = next;
      if (r.playing) r.playback.previewPace = next;
    } else {
      final step = initial! - (drag / 42).round();
      if (step != widget.r.look.speedIndex) widget.r.paceStep(step);
    }
    dimHint = dimmer != null;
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
    final phone = PhoneFocusStyle.of(context);
    final sentence =
        StyleScope.of(
          context,
        )?.settings.chrome.enabled('sentence', fallback: false) ??
        false;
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
        final metrics = phone == null
            ? WordMetrics(size, scaler, serif, .5, centered: upright)
            : MobileWord.metrics(
                phone.paint,
                scaler,
                defaultSerif: serif,
                landscape: wide,
                phrase: false,
              );
        final split =
            upright && !accessible && (r.look.focusVoice || r.look.words == 1);
        final signature = (
          r,
          r.text,
          split ? box.maxWidth : null,
          split,
          split ? metrics.fitKey : null,
          serif,
          scaler,
          accessible,
        );
        if (layout != signature) {
          layout = signature;
          final room =
              box.maxWidth -
              (phone == null ? 52 : 2 * WordMetrics.mobileInset + 4);
          p.layout(
            FocusLine(
              r.text,
              fits: split ? (w) => metrics.fits(w, room) : null,
            ),
            r.offset,
            accessible: accessible,
          );
        }
        return Listener(
          onPointerCancel: (_) {
            if (finePace || dimmer != null) endDrag(commit: false);
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            dragStartBehavior: phone == null
                ? DragStartBehavior.start
                : DragStartBehavior.down,
            excludeFromSemantics: true,
            onTap: widget.toggle,
            onLongPressStart: phone == null ? null : (_) => rest(),
            onLongPressEnd: phone == null ? null : (_) => carryOn(),
            onLongPressCancel: phone == null ? null : carryOn,
            onVerticalDragStart: (e) {
              dimmer = e.localPosition.dx <= 56 ? phone?.profile : null;
              finePace =
                  phone != null && e.localPosition.dx >= box.maxWidth - 60;
              initial = finePace
                  ? r.wpm
                  : dimmer?.collection.brightness ??
                        (e.localPosition.dx >= box.maxWidth - 60
                            ? r.look.speedIndex
                            : null);
              drag = 0;
            },
            onVerticalDragUpdate: adjust,
            onVerticalDragCancel: () => endDrag(commit: false),
            onVerticalDragEnd: (_) => endDrag(commit: true),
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
                    final value = fraction == null
                        ? r.word
                        : p.preview(fraction);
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
                                d.couch ? 44 : onPhone(context, 22, 26),
                                book: true,
                                height: 1.45,
                              ).copyWith(color: phone?.paint.text),
                              textAlign: TextAlign.center,
                            ),
                          ),
                        ),
                      );
                    }
                    if (phone != null) {
                      return ListenableBuilder(
                        listenable: Listenable.merge([
                          widget.controls,
                          widget.heading,
                          ClearRoom.shared.resting,
                          r.titleRoom.top,
                        ]),
                        builder: (context, _) => MobileWord(
                          value,
                          phone.paint,
                          defaultSerif: serif,
                          phrase: p.count > 1,
                          landscape: wide,
                          resting:
                              fraction == null && !r.playing && !r.turns.active,
                          place: sentence ? null : p.place,
                          taken: (widget.controls?.value ?? 0) + widget.beneath,
                          crown: (widget.heading?.value ?? 0) + 20,
                          calling: ClearRoom.shared.resting.value,
                          under: aboveTitle,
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
                    return word;
                  },
                ),
                if (d.mobile && !accessible)
                  const Positioned.fill(
                    left: 56,
                    right: 60,
                    child: ReaderPullRegion(),
                  ),
                if (hint != null && phone == null && r.playing)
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
                if (phone != null)
                  Positioned(
                    top: dimHint || !r.playing
                        ? (wide && !r.playing ? 61 : 22)
                        : null,
                    bottom: dimHint || !r.playing
                        ? null
                        : wide
                        ? 20
                        : 90,
                    left: 0,
                    right: 0,
                    child: IgnorePointer(
                      child: AnimatedSwitcher(
                        duration: motion(context, 175),
                        transitionBuilder: FadedGlass.between,
                        child:
                            hint == null && previewSpeed == null ||
                                !dimHint && !r.playing && previewSpeed == null
                            ? const SizedBox.shrink()
                            : _FocusHint(
                                dim: dimHint,
                                value: dimHint
                                    ? context.words.readerPercent(
                                        phone.profile.collection.brightness,
                                      )
                                    : context.words.readerWpm(
                                        previewSpeed ?? r.wpm,
                                      ),
                              ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}

class _FocusHint extends StatelessWidget {
  const _FocusHint({required this.dim, required this.value});
  final bool dim;
  final String value;

  @override
  Widget build(BuildContext context) => Center(
    child: GlassSurface(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (dim) ...[
              WpGlyph(
                Icons.light_mode_outlined,
                size: 17,
                color: Tones.of(context).ink,
              ),
              gap(6),
            ],
            Flexible(
              child: text(
                value,
                16,
                weight: FontWeight.w500,
                phone: PhoneText.body,
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
