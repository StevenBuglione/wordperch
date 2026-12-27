import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/clear_top.dart';
import 'device_style.dart';
import 'i18n/language.dart';
import 'perch/look.dart';
import 'perch/pieces.dart';
import 'perch/still.dart';

class Welcome extends StatelessWidget {
  const Welcome(this.name, {super.key});
  final String name;
  @override
  Widget build(BuildContext context) {
    final short = MediaQuery.sizeOf(context).height < 540;
    final first = name.trim().split(' ').first;
    final label = first.isEmpty
        ? context.words.setupWelcomeTitle
        : context.words.setupWelcomeName(
            '${first.characters.first.toUpperCase()}${first.characters.skip(1).string}',
          );
    final style = StyleScope.of(context)!;
    final start = FilledButton(
      style: FilledButton.styleFrom(minimumSize: const Size(56, 50)),
      onPressed: () => style.change((s) => s.welcome()),
      child: Text(context.words.libraryStartReading),
    );
    if (perchSignIn(context)) {
      final edge = MediaQuery.paddingOf(context);
      final room = EdgeInsets.fromLTRB(
        UiEdge.page,
        edge.top + (short ? 12 : 20),
        UiEdge.page,
        edge.bottom + (short ? 12 : 20),
      );
      return LayoutBuilder(
        builder: (context, box) => ClearTop(
          clock: edge.top,
          child: SingleChildScrollView(
            padding: room,
            child: ConstrainedBox(
              constraints: BoxConstraints(
                minHeight: math.max(0, box.maxHeight - room.vertical),
              ),
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 560),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      PerchHeading(
                        label,
                        short ? null : context.words.setupWelcomeBody,
                        bird: false,
                      ),
                      gap(short ? 16 : 24),
                      const ReadingChoices(),
                      gap(20),
                      PerchButton(
                        context.words.libraryStartReading,
                        () => style.change((s) => s.welcome()),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      );
    }
    return Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 560),
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: 24,
            vertical: short
                ? 12
                : MediaQuery.sizeOf(context).width < 600
                ? 32
                : 64,
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Flexible(
                child: SingleChildScrollView(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: _choices(context, label, short),
                  ),
                ),
              ),
              gap(16),
              start,
            ],
          ),
        ),
      ),
    );
  }
}

List<Widget> _choices(BuildContext context, String label, bool short) => [
  Semantics(
    header: true,
    child: text(
      label,
      short ? 28 : 40,
      label: true,
      height: 1.1,
      phone: short ? null : PhoneText.page,
    ),
  ),
  if (!short) ...[
    gap(10),
    text(context.words.setupWelcomeBody, 17, color: muted, height: 1.45),
  ],
  gap(short ? 16 : 24),
  const ReadingChoices(),
];

class ReadingChoices extends StatelessWidget {
  const ReadingChoices({super.key});
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final look = style.settings;
    final w = context.words;
    final sizes = {
      .92: w.settingsSizeSmall,
      1.0: w.settingsSizeMedium,
      1.2: w.settingsSizeLarge,
      1.35: w.settingsSizeLarger,
    };
    final space = MediaQuery.sizeOf(context).height < 540 ? 16.0 : 24.0;
    final scale =
        sizes.keys
            .where((size) => (size - look.scale).abs() < .01)
            .firstOrNull ??
        1.0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ReadingChoice(
          context.words.setupOpenBooksIn,
          context.words.setupOpenBooksInNote,
          {
            ReadingWay.focus: w.settingsFocus,
            ReadingWay.listen: w.settingsListen,
            ReadingWay.page: w.settingsPage,
          },
          look.way,
          (v) => style.change((s) => s.chooseWay(v)),
        ),
        gap(space),
        ReadingChoice(
          context.words.readerTheme,
          context.words.setupThemeNote,
          {
            Appearance.dark: w.settingsModeDark,
            Appearance.paper: w.settingsModePaper,
            Appearance.contrast: w.settingsHighContrast,
          },
          look.appearance,
          (v) => style.change((s) => s.chooseAppearance(v)),
        ),
        gap(space),
        ReadingChoice(
          context.words.settingsTextSize,
          context.words.settingsTextSizeNote,
          sizes,
          scale,
          (v) => style.change((s) => s.set('textScale', v.toString())),
        ),
        gap(10),
        text(
          context.words.settingsVoiceSampleText,
          17 * look.scale,
          book: true,
          height: 1.5,
        ),
      ],
    );
  }
}

class ReadingChoice<T> extends StatelessWidget {
  const ReadingChoice(
    this.title,
    this.subtitle,
    this.values,
    this.current,
    this.choose, {
    super.key,
  });
  final String title, subtitle;
  final Map<T, String> values;
  final T current;
  final ValueChanged<T> choose;
  @override
  Widget build(BuildContext context) {
    final colors = Tones.of(context);
    return Semantics(
      container: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(title, 15, bold: true),
          gap(10),
          text(subtitle, 14, color: muted, phone: PhoneText.second),
          gap(10),
          LayoutBuilder(
            builder: (ctx, box) {
              final large =
                  MediaQuery.textScalerOf(ctx).scale(14) > 18 ||
                  box.maxWidth < 320;
              Widget item(MapEntry<T, String> entry) {
                final selected = entry.key == current;
                return Semantics(
                  selected: selected,
                  child: TextButton(
                    style: TextButton.styleFrom(
                      minimumSize: const Size(0, 46),
                      padding: const EdgeInsets.symmetric(horizontal: 5),
                      foregroundColor: selected ? colors.canvas : colors.ink,
                      backgroundColor: selected
                          ? colors.ink
                          : Colors.transparent,
                      shape: const StadiumBorder(),
                    ),
                    onPressed: () => choose(entry.key),
                    child: Text(entry.value, textAlign: TextAlign.center),
                  ),
                );
              }

              return Container(
                width: double.infinity,
                decoration: pane(
                  fill: colors.surface(context),
                  radius: large ? 24 : 100,
                ),
                padding: const EdgeInsets.all(3),
                child: large
                    ? Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: values.entries.map(item).toList(),
                      )
                    : Row(
                        children: [
                          for (final v in values.entries)
                            Expanded(child: item(v)),
                        ],
                      ),
              );
            },
          ),
        ],
      ),
    );
  }
}
