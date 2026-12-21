import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'menu.dart';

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
  const FocusSpeed(this.r, {super.key});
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
    final selected = candidate ?? r.look.speedIndex;
    final highlighted = candidate != null || focused;
    final phone = displayOf(context).mobile;
    String label(int i) =>
        words.readerWpm(speeds[i.clamp(0, speeds.length - 1)]);
    void choose() {
      if (displayOf(context).readerChrome) {
        unawaited(focusMenu(context, r, more: true, initial: 'focusWpm'));
      } else {
        r.paceStep((selected + 1) % speeds.length);
      }
    }

    void add() => r.paceStep(selected + 1);
    void subtract() => r.paceStep(selected - 1);
    return Semantics(
      container: true,
      slider: true,
      label: words.readerGesturesPlaybackSpeed,
      value: label(selected),
      onTap: choose,
      increasedValue: label(selected + 1),
      decreasedValue: label(selected - 1),
      onIncrease: selected < speeds.length - 1 ? add : null,
      onDecrease: selected > 0 ? subtract : null,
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
              r.paceStep(selected + e.step);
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
                start = r.look.speedIndex;
                candidate = start;
              }),
              onVerticalDragUpdate: (e) => setState(() {
                dy += e.delta.dy;
                candidate = (start - (dy / 32).round()).clamp(
                  0,
                  speeds.length - 1,
                );
              }),
              onVerticalDragCancel: () => setState(() => candidate = null),
              onVerticalDragEnd: (_) {
                if (candidate != null) r.paceStep(candidate!);
                setState(() => candidate = null);
              },
              child: AnimatedContainer(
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
                height: phone ? 46 : 52,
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
                      phone ? 14 : 16,
                      bold: true,
                      color: highlighted ? base : white,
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
