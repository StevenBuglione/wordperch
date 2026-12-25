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
  final card = theme.colorScheme.surfaceContainerHigh;
  return theme.copyWith(
    dialogTheme: theme.dialogTheme.copyWith(
      constraints: const BoxConstraints(minWidth: 720, maxWidth: 1040),
      titleTextStyle: type(40, weight: FontWeight.w700, color: rest),
      contentTextStyle: type(29, color: rest.withValues(alpha: .8)),
      actionsPadding: const EdgeInsets.fromLTRB(40, 12, 40, 40),
    ),
    snackBarTheme: theme.snackBarTheme.copyWith(
      behavior: SnackBarBehavior.floating,
      backgroundColor: card,
      contentTextStyle: type(27, weight: FontWeight.w500, color: rest),
      insetPadding: const EdgeInsets.fromLTRB(96, 0, 96, 62),
      shape: const StadiumBorder(),
      elevation: 0,
    ),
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
