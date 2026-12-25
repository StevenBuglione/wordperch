import 'package:material_ui/material_ui.dart';

import '../tones.dart';
import '../typography.dart';

ThemeData couchTheme(ThemeData theme) {
  final (fill, ink) = (Tones.focused.canvas, Tones.focused.ink);
  WidgetStateProperty<Color?> when(Color lit, Color? rest) =>
      WidgetStateProperty.resolveWith(
        (states) => states.contains(WidgetState.focused) ? lit : rest,
      );
  final rest = theme.colorScheme.onSurface;
  final quiet = rest.withValues(alpha: .13);
  ButtonStyle style(Color? around, {bool words = true}) => ButtonStyle(
    backgroundColor: when(fill, around),
    foregroundColor: when(ink, rest),
    iconColor: when(ink, rest),
    overlayColor: const WidgetStatePropertyAll(Colors.transparent),
    minimumSize: WidgetStatePropertyAll(Size(words ? 120 : 66, 66)),
    iconSize: const WidgetStatePropertyAll(30),
    padding: words
        ? const WidgetStatePropertyAll(EdgeInsets.symmetric(horizontal: 30))
        : null,
    textStyle: words
        ? WidgetStatePropertyAll(type(27, weight: FontWeight.w500))
        : null,
    shape: const WidgetStatePropertyAll(StadiumBorder()),
  );
  return theme.copyWith(
    focusColor: rest.withValues(alpha: .22),
    textButtonTheme: TextButtonThemeData(style: style(null)),
    filledButtonTheme: FilledButtonThemeData(style: style(quiet)),
    elevatedButtonTheme: ElevatedButtonThemeData(style: style(quiet)),
    outlinedButtonTheme: OutlinedButtonThemeData(style: style(null)),
    switchTheme: SwitchThemeData(
      overlayColor: const WidgetStatePropertyAll(Colors.transparent),
      trackOutlineColor: const WidgetStatePropertyAll(Colors.transparent),
      thumbColor: WidgetStateProperty.resolveWith(
        (states) => states.contains(WidgetState.focused) ? ink : Colors.white,
      ),
      trackColor: WidgetStateProperty.resolveWith(
        (states) => states.contains(WidgetState.focused)
            ? fill
            : states.contains(WidgetState.selected)
            ? const Color(0xff30d158)
            : rest.withValues(alpha: .3),
      ),
    ),
    iconButtonTheme: IconButtonThemeData(style: style(null, words: false)),
  );
}
