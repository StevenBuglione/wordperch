import '../../data/reading_settings.dart';
import '../../domain/focus_design.dart';
import '../../domain/page_theme.dart';
import '../display_options.dart';

FocusDress focusDress(ReadingSettings look, PageTone page) {
  final PageColors colors = page.theme.colors(light: page.light);
  return (
    paper: colors.paper,
    ink: colors.ink,
    accent: colors.accent,
    family: switch (look.get('focusFont') ?? look.font) {
      'newsreader' || 'serif' => 'serif',
      final other => other,
    },
    bold: look.bold,
    letters: look.letters,
  );
}
