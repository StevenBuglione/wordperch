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
}
