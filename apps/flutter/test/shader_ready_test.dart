import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

void main() {
  testWidgets('a shader is rehearsed once, whoever asks first', (tester) async {
    var rehearsals = 0, finished = 0;
    final source = ShaderSource(
      'shaders/drop.frag',
      canvas: true,
      rehearse: (_) async {
        rehearsals++;
        await Future<void>.delayed(const Duration(milliseconds: 20));
        finished++;
      },
    );
    await tester.runAsync(() async {
      source.prepare();
      await source.makeReady();
      expect(source.value, isNotNull);
      expect(finished, 1);
      source.prepare();
      await source.makeReady();
    });
    expect(rehearsals, 1);
  });

  testWidgets('a missing shader is over without an error', (tester) async {
    var rehearsals = 0;
    final source = ShaderSource(
      'shaders/none.frag',
      canvas: true,
      rehearse: (_) async => rehearsals++,
    );
    await tester.runAsync(source.makeReady);
    expect(source.value, isNull);
    expect(rehearsals, 0);
  });
}
