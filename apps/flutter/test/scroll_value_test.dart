import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/scroll_value.dart';

void main() {
  testWidgets('only rebuilds when the visible scroll effect changes', (
    t,
  ) async {
    final first = _Signal(0);
    final next = _Signal(23);
    addTearDown(first.dispose);
    addTearDown(next.dispose);
    final painted = <double>[];
    Future<void> render(ValueNotifier<double> source, double limit) =>
        t.pumpWidget(
          ScrollValue<double>(
            source: source,
            read: () => source.value.clamp(0.0, limit),
            builder: (_, value, child) {
              painted.add(value);
              return child!;
            },
            child: const SizedBox(),
          ),
        );
    await render(first, 52);
    for (final offset in [-10, 0, 15, 52, 80, 105, 52, 33]) {
      first.value = offset.toDouble();
      await t.pump();
    }
    expect(painted, [0, 15, 52, 33]);
    await render(next, 52);
    expect(first.listening, isFalse);
    expect(painted.last, 23);
    await render(next, 20);
    expect(painted.last, 20);
    await t.pumpWidget(const SizedBox());
    expect(next.listening, isFalse);
  });
}

class _Signal extends ValueNotifier<double> {
  _Signal(super.value);
  bool get listening => hasListeners;
}
