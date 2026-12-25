import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/couch/tile_ground.dart';

double _against(Color ink, double light) {
  final words = ink.computeLuminance();
  return (words + .05) / (light + .05);
}

Color _under(Color cover, double veil) =>
    Color.alphaBlend(Colors.black.withValues(alpha: veil), cover);

void main() {
  test('words on a tile stay readable over any cover', () {
    for (final cover in const [
      Color(0xffffffff),
      Color(0xffffe600),
      Color(0xfff3ead2),
      Color(0xff19e6c8),
      Color(0xffff7a00),
      Color(0xff808080),
      Color(0xff101010),
    ]) {
      final light = cover.computeLuminance();
      final foot = _under(cover, TileLevels.of(light, light).foot);
      final quiet = Color.alphaBlend(Colors.white.withValues(alpha: .86), foot);
      expect(
        _against(quiet, foot.computeLuminance()),
        greaterThanOrEqualTo(4.5),
        reason: '$cover',
      );
    }
  });

  test('a white cover still stands out from its tile', () {
    final ground = _under(Colors.white, TileLevels.of(1, 1).over);
    expect(_against(Colors.white, ground.computeLuminance()), greaterThan(2.5));
  });
}
