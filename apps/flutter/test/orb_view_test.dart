import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/orb_light.dart';

import 'support/orb_view.dart';
import 'support/phone_tour.dart';

const _pose = (
  drift: 3.0,
  core: .5,
  rim: .5,
  spin: 1.0,
  gather: 0.0,
  life: 1.0,
);
const _gold = (first: Color(0xffc2ac61), second: Color(0xff40b4b3));
const _rose = (first: Color(0xffe76a9c), second: Color(0xff7e45d3));

class _Painter extends CustomPainter {
  const _Painter(this.draw, {super.repaint});
  final void Function(Canvas canvas, Size size) draw;

  @override
  void paint(Canvas canvas, Size size) => draw(canvas, size);

  @override
  bool shouldRepaint(_Painter old) => true;
}

Widget _over(Widget app, Widget shown) => Directionality(
  textDirection: TextDirection.ltr,
  child: Stack(
    children: [
      app,
      Center(child: SizedBox(width: 200, height: 200, child: shown)),
    ],
  ),
);

Widget _painted(
  void Function(Canvas canvas, Size size) draw, [
  Listenable? again,
]) => CustomPaint(
  size: const Size(200, 200),
  painter: _Painter(draw, repaint: again),
);

Future<Object?> _reported(WidgetTester tester, Widget shown) async {
  Object? error;
  await PhoneTour.run(
    tester,
    (_) async => error = tester.takeException(),
    screen: const Size(402, 874),
    around: (app, _) => _over(app, shown),
  );
  return error;
}

Future<Uint8List> _pixels(WidgetTester tester) async {
  final view = tester.binding.renderViews.first;
  final layer = view.debugLayer! as OffsetLayer;
  final area = Rect.fromCenter(
    center: view.size.center(Offset.zero),
    width: 200,
    height: 200,
  );
  return (await tester.runAsync(() async {
    final image = await layer.toImage(area);
    final bytes = (await image.toByteData())!;
    image.dispose();
    return bytes.buffer.asUint8List();
  }))!;
}

({double mean, int most}) _apart(Uint8List one, Uint8List other) {
  var sum = 0, most = 0;
  for (var i = 0; i < one.length; i++) {
    final apart = (one[i] - other[i]).abs();
    sum += apart;
    if (apart > most) most = apart;
  }
  return (mean: sum / one.length, most: most);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a row that is too wide is reported', (tester) async {
    final error = await _reported(
      tester,
      const Row(children: [SizedBox(width: 260, height: 20)]),
    );
    expect('$error', contains('overflowed by 60 pixels'));
  });

  testWidgets('a painter that throws is reported', (tester) async {
    final error = await _reported(
      tester,
      _painted((_, _) => throw StateError('no paint')),
    );
    expect('$error', contains('no paint'));
  });

  testWidgets('a shader without all it needs is reported', (tester) async {
    final program = await tester.runAsync(
      () => ui.FragmentProgram.fromAsset('shaders/orb.frag'),
    );
    final light = program!.fragmentShader();
    addTearDown(light.dispose);
    final error = await _reported(
      tester,
      _painted((_, _) => light.setFloat(400, 1)),
    );
    expect(error, isNotNull);
  });

  testWidgets('only a frame with the live orb is not drawn', (tester) async {
    final program = await tester.runAsync(
      () => ui.FragmentProgram.fromAsset('shaders/orb.frag'),
    );
    final light = OrbLight(program!);
    addTearDown(light.dispose);
    final orb = ValueNotifier(false);
    addTearDown(orb.dispose);
    await PhoneTour.run(
      tester,
      (tour) async {
        final view = tester.widget<View>(find.byType(View)).view as OrbView;
        expect((view.drawn > 0, view.skipped), (true, 0));
        final before = view.drawn;
        orb.value = true;
        await tester.pump();
        expect((view.drawn, view.skipped), (before, 1));
        orb.value = false;
        await tester.pump();
        expect((view.drawn, view.skipped), (before + 1, 1));
      },
      screen: const Size(402, 874),
      around: (app, _) => _over(
        app,
        _painted((canvas, size) {
          if (!orb.value) return;
          light.paint(canvas, size.center(Offset.zero), 50, 1, _pose, (
            first: _gold.first,
            second: _gold.second,
            paper: false,
          ), 100);
        }, orb),
      ),
    );
  });

  testWidgets('a screen reader finds its way from the top', (tester) async {
    final handle = tester.ensureSemantics();
    await PhoneTour.run(
      tester,
      (_) async => expect(
        tester.semantics.simulatedAccessibilityTraversal(),
        isNotEmpty,
      ),
      screen: const Size(402, 874),
    );
    handle.dispose();
  });

  testWidgets('a picture has the orb as people see it', (tester) async {
    final program = await tester.runAsync(
      () => ui.FragmentProgram.fromAsset('shaders/orb.frag'),
    );
    final light = OrbLight(program!);
    addTearDown(light.dispose);
    final pictures = <String, Uint8List>{};
    final again = ValueNotifier(0);
    final made = <ui.Image>[];
    ui.Image.onCreate = made.add;
    addTearDown(() => ui.Image.onCreate = null);
    addTearDown(again.dispose);
    Future<void> show(String name, OrbTint tint, {required bool later}) =>
        PhoneTour.run(
          tester,
          (tour) async {
            if (!later) OrbLight.leftToPictures = null;
            again.value++;
            final before = made.length;
            await tour.settle(2);
            expect(made.length > before, !later, reason: 'its own picture');
            pictures[name] = await _pixels(tester);
          },
          screen: const Size(402, 874),
          around: (app, _) => _over(
            app,
            _painted((canvas, size) {
              canvas.drawRect(
                Offset.zero & size,
                Paint()..color = const Color(0xff000000),
              );
              light.paint(
                canvas,
                size.center(Offset.zero),
                50,
                1,
                _pose,
                tint,
                100,
              );
            }, again),
          ),
        );
    OrbTint tint(({Color first, Color second}) of) =>
        (first: of.first, second: of.second, paper: false);
    await show('real', tint(_gold), later: false);
    await show('later', tint(_gold), later: true);
    await show('other', tint(_rose), later: true);
    final same = _apart(pictures['real']!, pictures['later']!);
    final other = _apart(pictures['real']!, pictures['other']!);
    expect(same.mean, lessThan(1));
    expect(other.mean, greaterThan(same.mean * 10));
  });
}
