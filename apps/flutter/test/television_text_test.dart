import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/television.dart';

class _SparesLargeText extends TextScaler {
  const _SparesLargeText();
  @override
  double scale(double size) => size < 24 ? size * 1.3 : size;
  @override
  double get textScaleFactor => 1.3;
}

void main() {
  test('a TV that spares large text still enlarges ours', () {
    const scaler = CanvasScaler(_SparesLargeText(), 2);
    expect(scaler.scale(30), 39);
    expect(scaler.scale(96), 96);
  });

  testWidgets('the TV asks about the size a reader sees', (tester) async {
    tester.view
      ..physicalSize = const Size(1920, 1080)
      ..devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    late TextScaler inside;
    await tester.pumpWidget(
      MediaQuery(
        data: MediaQueryData.fromView(
          tester.view,
        ).copyWith(textScaler: const _SparesLargeText()),
        child: Television(
          child: Builder(
            builder: (context) {
              inside = MediaQuery.textScalerOf(context);
              return const SizedBox();
            },
          ),
        ),
      ),
    );
    expect(inside.scale(30), 39);
  });
}
