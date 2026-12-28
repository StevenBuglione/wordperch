import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/reader_account.dart';
import '../data/reading_settings.dart';
import '../data/solid_glass.dart';
import '../domain/reading_pace.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';

String focusTypeface(BuildContext context, ReadingSettings look) {
  if (look.get('focusFont') == null && displayOf(context).readerChrome) {
    return 'serif';
  }
  return look.focusSerif ? 'serif' : 'inter';
}

class DeviceStyle extends ChangeNotifier {
  DeviceStyle(this.settings);
  final ReadingSettings settings;
  int _revision = 0;
  Future<void> _saving = Future.value();
  String get language =>
      languageLocale(settings.language)?.toLanguageTag() ?? deviceLanguage;

  Future<void> restoreLanguage(
    ReaderAccount account,
    bool Function() active,
  ) async {
    final revision = ++_revision;
    try {
      final tag = (await account.preferences())['ui.language'];
      if (!active() ||
          revision != _revision ||
          tag == null ||
          tag == language) {
        return;
      }
      if (tag == deviceLanguage || languageLocale(tag) != null) {
        change((s) => s.setLanguage(tag));
      }
    } on Object catch (_) {}
  }

  Future<void> chooseLanguage(ReaderAccount account, String tag) {
    if (tag != deviceLanguage && languageLocale(tag) == null) {
      throw ArgumentError.value(tag);
    }
    ++_revision;
    change((s) => s.setLanguage(tag));
    return _saving = _saving.then((_) async {
      try {
        await account.change('ui.language', tag);
      } on Object catch (_) {}
    });
  }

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

class AccessibleInterface extends StatefulWidget {
  const AccessibleInterface(this.child, {super.key});
  final Widget child;
  @override
  State<AccessibleInterface> createState() => _AccessibleInterfaceState();
}

class _AccessibleInterfaceState extends State<AccessibleInterface>
    with WidgetsBindingObserver {
  bool _solid = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_ask());
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) unawaited(_ask());
  }

  Future<void> _ask() async {
    final solid = await systemWantsSolidGlass();
    if (mounted && solid != _solid) setState(() => _solid = solid);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final look = StyleScope.of(context)?.settings;
    if (look == null) return widget.child;
    final data = MediaQuery.of(context);
    final still = data.disableAnimations || data.reduceMotion;
    return AccessScope(
      solid: _solid || look.enabled('solid'),
      boldRing: look.enabled('ring'),
      platformMotion: still,
      child: MediaQuery(
        data: data.copyWith(
          boldText: data.boldText || look.enabled('bold'),
          disableAnimations: still || look.enabled('motion'),
        ),
        child: widget.child,
      ),
    );
  }
}

Tones interfaceTones(
  BuildContext context,
  DeviceStyle? style, {
  bool tv = false,
}) {
  final base = style?.tones ?? Tones.dark;
  final d = displayOf(context);
  if (tv) return base == Tones.dark ? Tones.couch : base;
  if (!d.readerChrome) return base;
  return base.forPhone(increasedContrast: MediaQuery.highContrastOf(context));
}

ThemeData readerTheme(Tones tones, {bool phone = false}) {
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
  final theme = ThemeData(
    colorScheme: colors,
    typography: phone
        ? Typography.material2021(
            englishLike: Typography.englishLike2021.apply(
              letterSpacingFactor: 0,
            ),
          )
        : null,
    fontFamily: interfaceFamily(17),
    scaffoldBackgroundColor: tones.canvas,
    scrollbarTheme: phone
        ? ScrollbarThemeData(
            thickness: WidgetStateProperty.resolveWith(
              (states) =>
                  states.contains(WidgetState.hovered) ||
                      states.contains(WidgetState.dragged)
                  ? 9
                  : 3,
            ),
            radius: const Radius.circular(5),
            crossAxisMargin: 3,
            mainAxisMargin: 8,
          )
        : null,
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        visualDensity: VisualDensity.standard,
        minimumSize: const Size(64, 44),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
    ),
    iconButtonTheme: IconButtonThemeData(
      style: IconButton.styleFrom(
        visualDensity: VisualDensity.standard,
        minimumSize: const Size.square(44),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      ),
    ),
    actionIconTheme: ActionIconThemeData(
      backButtonIconBuilder: (_) => const WpGlyph(Icons.arrow_back_ios_new),
      closeButtonIconBuilder: (_) => const WpGlyph(Icons.close),
    ),
    segmentedButtonTheme: const SegmentedButtonThemeData(
      selectedIcon: WpGlyph(Icons.check, size: 18),
    ),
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
  return phone ? _phoneTheme(theme, tones) : theme;
}

ThemeData _phoneTheme(ThemeData theme, Tones tones) {
  TextStyle face(TextStyle style) =>
      style.copyWith(inherit: false, textBaseline: TextBaseline.alphabetic);
  final label = face(
    type(17, weight: FontWeight.w600, optical: true, tracking: -.2),
  );
  const pill = StadiumBorder();
  const inset = EdgeInsets.symmetric(horizontal: 22, vertical: 12);
  final rule = tones.ink.withValues(alpha: tones == Tones.contrast ? .55 : .14);
  final words = theme.textTheme;
  return theme.copyWith(
    colorScheme: theme.colorScheme.copyWith(error: tones.danger),
    textTheme: words.copyWith(
      headlineSmall: words.headlineSmall?.copyWith(fontSize: 22),
      titleLarge: words.titleLarge?.copyWith(fontSize: 20),
      titleMedium: words.titleMedium?.copyWith(fontSize: 17),
      bodyLarge: words.bodyLarge?.copyWith(fontSize: 17),
      bodyMedium: words.bodyMedium?.copyWith(fontSize: 15),
      bodySmall: words.bodySmall?.copyWith(fontSize: 13),
    ),
    bottomSheetTheme: const BottomSheetThemeData(
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(
          top: Radius.circular(UiCorner.sheet),
        ),
      ),
    ),
    splashFactory: NoSplash.splashFactory,
    inputDecorationTheme: theme.inputDecorationTheme.copyWith(
      hintStyle: TextStyle(color: tones.phoneHint),
    ),
    dividerColor: rule,
    dividerTheme: DividerThemeData(color: rule, thickness: .6, space: 1),
    listTileTheme: ListTileThemeData(
      iconColor: tones.ink,
      textColor: tones.ink,
      titleTextStyle: face(
        type(17, color: tones.ink, optical: true, tracking: -.2),
      ),
      subtitleTextStyle: face(
        type(15, color: tones.secondary, optical: true, tracking: -.1),
      ),
      leadingAndTrailingTextStyle: face(
        type(17, color: tones.secondary, optical: true),
      ),
      minTileHeight: 52,
    ),
    textButtonTheme: TextButtonThemeData(
      style: TextButton.styleFrom(
        visualDensity: VisualDensity.standard,
        minimumSize: const Size(44, 44),
        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
        textStyle: face(type(17, optical: true, tracking: -.2)),
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        backgroundColor: tones.ink,
        foregroundColor: tones.canvas,
        minimumSize: const Size(64, 50),
        padding: inset,
        shape: pill,
        textStyle: label,
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        backgroundColor: tones.control,
        foregroundColor: tones.ink,
        side: BorderSide.none,
        minimumSize: const Size(64, 50),
        padding: inset,
        shape: pill,
        textStyle: label,
      ),
    ),
    progressIndicatorTheme: ProgressIndicatorThemeData(
      color: tones.accent,
      linearTrackColor: tones.control,
      linearMinHeight: 3,
      borderRadius: BorderRadius.circular(3),
    ),
  );
}
