import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_layer.dart';

void main() {
  ShaderSource source(List<int> done, {int steps = 4}) => ShaderSource(
    'shaders/drop.frag',
    canvas: true,
    rehearse: (_) async => [
      for (var i = 0; i < steps; i++)
        () async {
          await Future<void>.delayed(const Duration(milliseconds: 20));
          done.add(i);
        },
    ],
  );

  testWidgets('a shader is rehearsed once, whoever asks first', (tester) async {
    final done = <int>[], shader = source(done);
    await tester.runAsync(() async {
      shader.prepare();
      expect(await Future.wait([shader.makeReady(), shader.makeReady()]), [
        0,
        0,
      ]);
      expect(shader.value, isNotNull);
      shader.prepare();
      expect(await shader.makeReady(), 0);
    });
    expect(done, [0, 1, 2, 3]);
  });

  testWidgets('a rehearsal stops in time and goes on where it stopped', (
    tester,
  ) async {
    final done = <int>[], shader = source(done);
    await tester.runAsync(() async {
      await shader.makeReady(within: Duration.zero);
      expect(shader.left, 4);
      final left = await shader.makeReady(
        within: const Duration(milliseconds: 25),
      );
      expect(left, inInclusiveRange(1, 3));
      expect(done.length, 4 - left);
      expect(await shader.makeReady(), 0);
    });
    expect(done, [0, 1, 2, 3]);
  });

  testWidgets('WebKit loads a shader and never rehearses it', (tester) async {
    final done = <int>[], shader = source(done);
    ShaderSource.rehearses = false;
    addTearDown(() => ShaderSource.rehearses = true);
    await tester.runAsync(() async {
      shader.prepare();
      expect(await shader.makeReady(), 0);
    });
    expect(shader.value, isNotNull);
    expect(done, isEmpty);
  });

  testWidgets('a missing shader is over without an error', (tester) async {
    var rehearsals = 0;
    final source = ShaderSource(
      'shaders/none.frag',
      canvas: true,
      rehearse: (_) async {
        rehearsals++;
        return [];
      },
    );
    await tester.runAsync(source.makeReady);
    expect(source.value, isNull);
    expect(rehearsals, 0);
  });
}
