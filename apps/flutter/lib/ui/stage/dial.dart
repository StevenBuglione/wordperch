import 'package:material_ui/material_ui.dart';

import '../../domain/figures.dart';
import '../haptics.dart';
import 'keys.dart';
import 'look.dart';

class StageDial extends StatefulWidget {
  const StageDial({
    required this.label,
    required this.value,
    required this.min,
    required this.max,
    required this.step,
    required this.held,
    required this.left,
    super.key,
  });
  final String label;
  final double value, min, max, step;
  final ValueChanged<double> held, left;

  static String written(BuildContext context, double value) =>
      value == value.roundToDouble()
      ? '${value.round()}'
      : figuresIn(
          Localizations.localeOf(context).languageCode,
          value.toStringAsFixed(1),
        );

  @override
  State<StageDial> createState() => _StageDialState();
}

class _StageDialState extends State<StageDial> {
  bool holding = false;
  double? own;

  double get value => own ?? widget.value;
  double _snap(double raw) =>
      ((raw / widget.step).round() * widget.step).clamp(widget.min, widget.max);

  void _drag(double dx, double wide) {
    final next = (value + dx / wide * (widget.max - widget.min)).clamp(
      widget.min,
      widget.max,
    );
    if (_snap(next) != _snap(value)) Haptics.selection();
    setState(() => own = next);
    widget.held(next);
  }

  void _leave() {
    final settled = _snap(value);
    setState(() {
      holding = false;
      own = null;
    });
    widget.held(settled);
    widget.left(settled);
  }

  void _nudge(int way) {
    final next = _snap(value + way * widget.step);
    widget.held(next);
    widget.left(next);
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final shown = StageDial.written(context, _snap(value));
    return Semantics(
      slider: true,
      label: widget.label,
      value: shown,
      increasedValue: StageDial.written(context, _snap(value + widget.step)),
      decreasedValue: StageDial.written(context, _snap(value - widget.step)),
      onIncrease: () => _nudge(1),
      onDecrease: () => _nudge(-1),
      child: StageKeys(
        turn: _nudge,
        child: ExcludeSemantics(
          child: LayoutBuilder(
            builder: (context, box) => GestureDetector(
              behavior: HitTestBehavior.opaque,
              onHorizontalDragStart: (_) => setState(() => holding = true),
              onHorizontalDragUpdate: (event) =>
                  _drag(event.delta.dx, box.maxWidth),
              onHorizontalDragEnd: (_) => _leave(),
              onHorizontalDragCancel: () => setState(() => holding = false),
              child: Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Row(
                      children: [
                        Expanded(
                          child: Text(
                            widget.label,
                            style: look.detail(look.ink),
                          ),
                        ),
                        Text(shown, style: look.name(look.ink, 22)),
                      ],
                    ),
                    const SizedBox(height: 9),
                    SizedBox(
                      height: 18,
                      child: Center(
                        child: AnimatedContainer(
                          duration: scope.still
                              ? Duration.zero
                              : const Duration(milliseconds: 180),
                          height: holding ? 12 : 7,
                          clipBehavior: Clip.antiAlias,
                          decoration: BoxDecoration(
                            borderRadius: BorderRadius.circular(6),
                            color: look.ink.withValues(alpha: .2),
                          ),
                          alignment: Alignment.centerLeft,
                          child: FractionallySizedBox(
                            widthFactor:
                                ((value - widget.min) /
                                        (widget.max - widget.min))
                                    .clamp(0.0, 1.0),
                            heightFactor: 1,
                            child: ColoredBox(color: look.ink),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
