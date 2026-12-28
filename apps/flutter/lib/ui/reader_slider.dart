import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoSlider;
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/figures.dart';

class ReaderSlider extends StatefulWidget {
  const ReaderSlider({
    required this.value,
    required this.onChanged,
    this.onChangeStart,
    this.onChangeEnd,
    this.min = 0,
    this.max = 1,
    this.divisions,
    this.label,
    this.semanticFormatterCallback,
    this.activeColor,
    this.inactiveColor,
    this.padding,
    super.key,
  });
  final double value, min, max;
  final int? divisions;
  final String? label;
  final String Function(double)? semanticFormatterCallback;
  final ValueChanged<double> onChanged;
  final ValueChanged<double>? onChangeStart, onChangeEnd;
  final Color? activeColor, inactiveColor;
  final EdgeInsetsGeometry? padding;
  @override
  State<ReaderSlider> createState() => _ReaderSlider();
}

class _ReaderSlider extends State<ReaderSlider> {
  bool highlighted = false;

  void _step(double next) {
    widget.onChangeStart?.call(widget.value);
    widget.onChanged(next);
    widget.onChangeEnd?.call(next);
  }

  @override
  Widget build(BuildContext context) {
    final w = widget;
    if (!kIsWeb ||
        !MediaQuery.accessibleNavigationOf(context) &&
            !WidgetsBinding.instance.platformDispatcher.semanticsEnabled) {
      return Slider(
        value: w.value,
        onChanged: w.onChanged,
        onChangeStart: w.onChangeStart,
        onChangeEnd: w.onChangeEnd,
        min: w.min,
        max: w.max,
        divisions: w.divisions,
        label: w.label,
        semanticFormatterCallback: w.semanticFormatterCallback,
        activeColor: w.activeColor,
        inactiveColor: w.inactiveColor,
        padding: w.padding,
      );
    }
    final accent = w.activeColor ?? Theme.of(context).colorScheme.primary;
    final step = (w.max - w.min) / (w.divisions ?? 100);
    final up = (w.value + step).clamp(w.min, w.max),
        down = (w.value - step).clamp(w.min, w.max);
    String describe(double value) =>
        w.semanticFormatterCallback?.call(value) ??
        figuresIn(
          Localizations.localeOf(context).languageCode,
          '${(100 * (value - w.min) / (w.max - w.min)).round()}%',
        );
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return Semantics(
      slider: true,
      focusable: true,
      focused: highlighted,
      value: describe(w.value),
      increasedValue: describe(up),
      decreasedValue: describe(down),
      onIncrease: () => _step(up),
      onDecrease: () => _step(down),
      child: ExcludeSemantics(
        child: Focus(
          onFocusChange: (v) => setState(() => highlighted = v),
          onKeyEvent: (node, e) {
            if (e is KeyUpEvent) return KeyEventResult.ignored;
            final key = e.logicalKey;
            if (key == LogicalKeyboardKey.arrowLeft ||
                key == LogicalKeyboardKey.arrowRight) {
              _step((key == LogicalKeyboardKey.arrowRight) != rtl ? up : down);
            } else if (key == LogicalKeyboardKey.home) {
              _step(w.min);
            } else if (key == LogicalKeyboardKey.end) {
              _step(w.max);
            } else {
              return KeyEventResult.ignored;
            }
            return KeyEventResult.handled;
          },
          child: Container(
            width: double.infinity,
            height: 44,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(24),
              border: Border.all(
                color: highlighted ? accent : Colors.transparent,
              ),
            ),
            child: CupertinoSlider(
              value: w.value,
              min: w.min,
              max: w.max,
              divisions: w.divisions,
              activeColor: accent,
              onChanged: w.onChanged,
              onChangeStart: w.onChangeStart,
              onChangeEnd: w.onChangeEnd,
            ),
          ),
        ),
      ),
    );
  }
}
