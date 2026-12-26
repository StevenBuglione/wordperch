import 'package:flutter/widgets.dart';

import '../../data/catalog.dart';
import '../../domain/page_theme.dart';
import '../../ui/access_scope.dart';
import '../../ui/paper_glow.dart';
import '../../ui/tones.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../library_session.dart';

class ThemeLight extends StatelessWidget {
  const ThemeLight(
    this.session,
    this.book,
    this.page, {
    this.contrast = false,
    this.dim = .44,
    this.ceiling,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final PageTone page;
  final bool contrast;
  final double dim;
  final double? ceiling;

  static double _veil(PageTone page) => switch ((page.theme, page.light)) {
    (PageTheme.perch, false) => 0,
    (PageTheme.ink, _) => .52,
    (_, false) => .42,
    (_, true) => .3,
  };

  @override
  Widget build(BuildContext context) {
    final paper = Color(
      0xff000000 | page.theme.colors(light: page.light).paper,
    );
    final quiet =
        AccessScope.opaque(context) ||
        StyleScope.of(context)?.settings.chrome.enabled('ambient') == false;
    if (page.light && (quiet || contrast)) return ColoredBox(color: paper);
    return Stack(
      fit: StackFit.expand,
      children: [
        if (page.light) ...[
          ColoredBox(color: paper),
          BookTint(session, book.id, (_, colors) => PaperGlow(colors)),
        ] else
          ToneScope(
            contrast ? Tones.contrast : Tones.phoneDark,
            child: BookLight(
              session,
              book,
              const SizedBox.expand(),
              immersive: true,
              dim: dim,
              ceiling: ceiling,
              navigation: true,
            ),
          ),
        ColoredBox(color: paper.withValues(alpha: _veil(page))),
      ],
    );
  }
}
