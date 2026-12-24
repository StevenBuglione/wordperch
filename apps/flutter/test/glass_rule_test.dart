import 'package:flutter_test/flutter_test.dart';

import '../tool/glass.dart';

void main() {
  test('a page cannot make its own glass', () {
    const page = 'lib/reader/library.dart';
    for (final code in [
      'return BackdropFilter(filter: soft, child: child);',
      'filter: ui.ImageFilter.blur(sigmaX: 9),',
      'child: GlassPane(shapes: shapes),',
      'look: GlassLook.night,',
    ]) {
      expect(violations(page, code), hasLength(1), reason: code);
    }
  });

  test('a page can use the shared glass', () {
    const page = 'lib/reader/library.dart';
    for (final code in [
      'child: GlassSurface(child: button),',
      'child: GlassGroup(child: row),',
      'child: MyBackdropFilterNote(),',
    ]) {
      expect(violations(page, code), isEmpty, reason: code);
    }
    expect(
      violations('lib/ui/glass_pane.dart', 'BackdropFilterLayer()'),
      isEmpty,
    );
  });

  test('a shader cannot turn the page over for OpenGL', () {
    const path = 'shaders/glass.frag';
    expect(
      flips(path, '#ifdef IMPELLER_TARGET_OPENGLES\n  uv.y = 1.0 - uv.y;'),
      hasLength(1),
    );
    expect(flips(path, 'return texture(uBehind, uv);'), isEmpty);
  });
}
