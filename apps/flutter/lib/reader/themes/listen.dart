import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/ground.dart';
import '../device_style.dart';
import '../display_options.dart';
import '../library_session.dart';
import '../page_tone.dart';
import 'light.dart';

class ListenTheme extends StatelessWidget {
  const ListenTheme(
    this.session,
    this.book,
    this.look, {
    required this.child,
    this.changes,
    this.ceiling,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSettings Function() look;
  final Listenable? changes;
  final double? ceiling;
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: changes ?? const AlwaysStoppedAnimation(0),
    child: child,
    builder: (context, child) {
      final page = PageTone.from(context, look());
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
                  ceiling: ceiling,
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
