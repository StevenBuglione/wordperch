import '../domain/reading_pace.dart';
import 'package:flutter/material.dart';
import '../data/reading_settings.dart';
import '../kit.dart';

class DeviceStyle extends ChangeNotifier {
  DeviceStyle(this.settings);
  final ReadingSettings settings;
  Tones get tones => switch (settings.appearance) {
    Appearance.dark => Tones.dark,
    Appearance.paper => Tones.paper,
    Appearance.contrast => Tones.contrast,
  };
  void change(void Function(ReadingSettings) edit) {
    edit(settings);
    notifyListeners();
  }
}

class StyleScope extends InheritedNotifier<DeviceStyle> {
  const StyleScope(DeviceStyle? style, {super.key, required super.child})
    : super(notifier: style);
  static ReadingPace pace(BuildContext context) =>
      of(context)?.settings.pace ?? const ReadingPace();
  static DeviceStyle? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StyleScope>()?.notifier;
}

class AccessibleInterface extends StatelessWidget {
  const AccessibleInterface(this.child, {super.key});
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final look = StyleScope.of(context)?.settings;
    if (look == null) return child;
    final data = MediaQuery.of(context);
    return AccessScope(
      solid: look.enabled('solid'),
      boldRing: look.enabled('ring'),
      platformMotion: data.disableAnimations,
      child: MediaQuery(
        data: data.copyWith(
          boldText: data.boldText || look.enabled('bold'),
          disableAnimations: data.disableAnimations || look.enabled('motion'),
        ),
        child: child,
      ),
    );
  }
}

ThemeData readerTheme(Tones tones) {
  final light = tones == Tones.paper;
  final colors = (light ? const ColorScheme.light() : const ColorScheme.dark())
      .copyWith(
        primary: tones.accent,
        onPrimary: tones.canvas,
        surface: tones.canvas,
        onSurface: tones.ink,
        secondary: tones.ink,
        onSecondary: tones.canvas,
        secondaryContainer: tones.ink,
        onSecondaryContainer: tones.canvas,
        outline: light ? tones.secondary : const Color(0xff606063),
      );
  return ThemeData(
    colorScheme: colors,
    fontFamily: 'Inter',
    scaffoldBackgroundColor: tones.canvas,
    chipTheme: ChipThemeData(
      shape: const StadiumBorder(),
      side: BorderSide.none,
      backgroundColor: tones.control,
      selectedColor: tones.ink,
      labelStyle: type(15, color: tones.ink),
      secondaryLabelStyle: type(15, color: tones.canvas),
      checkmarkColor: tones.canvas,
    ),
    inputDecorationTheme: InputDecorationTheme(
      filled: true,
      fillColor: tones.ink.withValues(alpha: .083),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(16),
        borderSide: BorderSide.none,
      ),
    ),
  );
}
