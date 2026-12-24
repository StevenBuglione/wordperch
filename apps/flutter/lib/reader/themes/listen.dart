import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/ground.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../library_session.dart';
import '../page_tone.dart';
import '../reading_session.dart';
import 'light.dart';

class ListenTheme extends StatelessWidget {
  const ListenTheme(
    this.session,
    this.book,
    this.r, {
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r,
    child: child,
    builder: (context, child) {
      final page = PageTone.from(context, r.look);
      final paper = page.palette(context).background;
      final tone = pageControlsTone(context, paper);
      return ToneScope(
        tone,
        child: Theme(
          data: readerTheme(tone, phone: true),
          child: ToneGround(
            paper,
            child: Stack(
              fit: StackFit.expand,
              children: [
                ThemeLight(
                  session,
                  book,
                  page,
                  contrast: tone == Tones.contrast,
                  dim: .09,
                ),
                child!,
              ],
            ),
          ),
        ),
      );
    },
  );
}
