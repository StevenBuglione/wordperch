import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/focus_pace.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'menu.dart';
import 'pace_ruler.dart';

class PhonePace extends StatelessWidget {
  const PhonePace(this.reader, {super.key});
  final ReadingSession reader;
  @override
  Widget build(BuildContext context) {
    final index = reader.look.speedIndex;
    Widget step(String title, IconData icon, int delta) {
      final target = index + delta;
      final enabled = target >= 0 && target < reader.look.speeds.length;
      return enabled
          ? circle(title, icon, () => reader.paceStep(target), flat: true)
          : SizedBox.square(
              dimension: 44,
              child: Center(
                child: WpGlyph(
                  icon,
                  size: 20,
                  color: Tones.of(context).ink.withValues(alpha: .30),
                ),
              ),
            );
    }

    return GlassSurface(
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          step(context.words.clientSlower, Icons.remove, -1),
          Flexible(child: FocusSpeed(reader)),
          step(context.words.clientFaster, Icons.add, 1),
        ],
      ),
    );
  }
}

class FocusSpeed extends StatefulWidget {
  const FocusSpeed(this.r, {this.rulerChanged, super.key});
  final ValueChanged<bool>? rulerChanged;
  final ReadingSession r;
  @override
  State<FocusSpeed> createState() => _FocusSpeedState();
}

class _FocusSpeedState extends State<FocusSpeed> {
  int? candidate;
  int start = 0;
  double dy = 0;
  bool focused = false, hover = false;
  @override
  Widget build(BuildContext context) {
    final r = widget.r, words = context.words;
    final speeds = r.look.speeds;
    final phone = displayOf(context).mobile;
    final selected = candidate ?? (phone ? r.wpm : r.look.speedIndex);
    final highlighted = candidate != null || focused;
    final range = FocusPace(r.look.phoneTop);
    int step(int n) => phone
        ? range.shift(selected, n)
        : (selected + n).clamp(0, speeds.length - 1);
    String label(int i) => words.readerWpm(phone ? i : speeds[i]);
    void feel(int next) =>
        Haptics.step(next, low: FocusPace.minimum, high: range.maximum);
    void apply(int next) {
      if (phone) {
        if (next != r.wpm) {
          if (candidate == null) feel(next);
          r.pace(next);
        }
      } else {
        r.paceStep(next);
      }
    }

    void choose() {
      if (phone) {
        final changed = widget.rulerChanged;
        changed?.call(true);
        unawaited(
          showPaceRuler(
            context,
            PaceRuler(r.wpm, r.look.phoneTop, r.pace),
          ).whenComplete(() => changed?.call(false)),
        );
      } else if (displayOf(context).readerChrome) {
        unawaited(focusMenu(context, r, more: true, initial: 'focusWpm'));
      } else {
        r.paceStep((selected + 1) % speeds.length);
      }
    }

    void add() => apply(step(1));
    void subtract() => apply(step(-1));
    return Semantics(
      container: true,
      slider: true,
      label: words.readerGesturesPlaybackSpeed,
      value: label(selected),
      onTap: choose,
      increasedValue: label(step(1)),
      decreasedValue: label(step(-1)),
      onIncrease: step(1) > selected ? add : null,
      onDecrease: step(-1) < selected ? subtract : null,
      child: FocusableActionDetector(
        mouseCursor: SystemMouseCursors.click,
        onShowFocusHighlight: (v) => setState(() => focused = v),
        onShowHoverHighlight: (v) => setState(() => hover = v),
        shortcuts: const {
          SingleActivator(LogicalKeyboardKey.arrowUp): _Pace(1),
          SingleActivator(LogicalKeyboardKey.arrowDown): _Pace(-1),
        },
        actions: {
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              choose();
              return null;
            },
          ),
          _Pace: CallbackAction<_Pace>(
            onInvoke: (e) {
              apply(step(e.step));
              return null;
            },
          ),
        },
        child: ExcludeSemantics(
          child: Listener(
            onPointerCancel: (_) {
              if (candidate != null) setState(() => candidate = null);
            },
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              dragStartBehavior: DragStartBehavior.down,
              onTap: choose,
              onVerticalDragStart: (_) => setState(() {
                dy = 0;
                start = phone ? r.wpm : r.look.speedIndex;
                candidate = start;
              }),
              onVerticalDragUpdate: (e) => setState(() {
                dy += e.delta.dy;
                if (phone) {
                  final next = range.drag(start, dy);
                  if (candidate != next) feel(next);
                  candidate = next;
                  return;
                }
                candidate = (start - (dy / 32).round()).clamp(
                  0,
                  speeds.length - 1,
                );
              }),
              onVerticalDragCancel: () => setState(() => candidate = null),
              onVerticalDragEnd: (_) {
                if (candidate != null) apply(candidate!);
                setState(() => candidate = null);
              },
              child: phone
                  ? _PaceLabel(
                      label(selected),
                      active: highlighted,
                      hover: hover,
                    )
                  : AnimatedContainer(
                      duration: motion(context, 150),
                      curve: curve,
                      transformAlignment: Alignment.center,
                      transform: Matrix4.identity()
                        ..translateByDouble(0, candidate == null ? 0 : -4, 0, 1)
                        ..scaleByDouble(
                          candidate == null ? 1 : 1.09,
                          candidate == null ? 1 : 1.09,
                          1,
                          1,
                        ),
                      height: 52,
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      decoration: BoxDecoration(
                        color: highlighted
                            ? Tones.of(context).ink
                            : hover
                            ? glass
                            : Colors.transparent,
                        borderRadius: BorderRadius.circular(26),
                      ),
                      child: Center(
                        widthFactor: 1,
                        child: FittedBox(
                          fit: BoxFit.scaleDown,
                          child: text(
                            label(selected),
                            16,
                            bold: true,
                            color: highlighted ? base : white,
                            phone: PhoneText.body,
                          ),
                        ),
                      ),
                    ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Pace extends Intent {
  const _Pace(this.step);
  final int step;
}

class _PaceLabel extends StatelessWidget {
  const _PaceLabel(this.label, {required this.active, required this.hover});
  final String label;
  final bool active, hover;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final ink = active || hover
        ? GlassSurface.selection(context)
        : tone.ink.withValues(alpha: .88);
    return AnimatedScale(
      duration: motion(context, 140),
      curve: curve,
      scale: active ? 1.06 : 1,
      alignment: AlignmentDirectional.centerEnd.resolve(
        Directionality.of(context),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minWidth: 68, minHeight: 46),
        child: Padding(
          padding: EdgeInsets.only(
            top: MediaQuery.textScalerOf(context).scale(15) > 20 ? 0 : 14,
          ),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Text(
                  label,
                  style:
                      type(
                        15,
                        weight: FontWeight.w500,
                        tracking: -.3,
                        color: ink,
                      ).copyWith(
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                ),
                gap(3),
                WpGlyph(Icons.expand_more, size: 15, color: ink),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
