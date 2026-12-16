import 'speech_prompt.dart';
import 'i18n/language.dart';
import '../domain/reading_pace.dart';
import 'components.dart';
import 'package:flutter/material.dart';
import '../data/reading_settings.dart';
import '../kit.dart';
import 'device_style.dart';

class Welcome extends StatelessWidget {
  const Welcome(this.name, {super.key});
  final String name;
  @override
  Widget build(BuildContext context) {
    final short = MediaQuery.sizeOf(context).height < 540;
    final first = name.trim().split(' ').first;
    final label = first.isEmpty
        ? 'Welcome to WordPerch'
        : 'Welcome, ${first.characters.first.toUpperCase()}${first.characters.skip(1).string}';
    final style = StyleScope.of(context)!;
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
                    children: [
                      Semantics(
                        header: true,
                        child: text(
                          label,
                          short ? 28 : 40,
                          book: true,
                          height: 1.1,
                        ),
                      ),
                      if (!short) ...[
                        gap(10),
                        text(
                          context.words.setupWelcomeBody,
                          17,
                          color: muted,
                          height: 1.45,
                        ),
                      ],
                      gap(short ? 16 : 24),
                      const ReadingChoices(),
                    ],
                  ),
                ),
              ),
              gap(16),
              FilledButton(
                style: FilledButton.styleFrom(minimumSize: const Size(56, 50)),
                onPressed: () => style.change((s) => s.welcome()),
                child: Text(context.words.libraryStartReading),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class ReadingSettingsPage extends StatelessWidget {
  const ReadingSettingsPage({super.key});
  @override
  Widget build(BuildContext context) => Subpage(
    context.words.settingsSectionReading,
    SingleChildScrollView(
      padding: const EdgeInsets.symmetric(vertical: 24, horizontal: 22),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 540),
          child: const Column(
            children: [
              ReadingChoices(),
              SizedBox(height: 24),
              _PaceChoice(),
              SpeechAvailability(),
            ],
          ),
        ),
      ),
    ),
  );
}

class ReadingChoices extends StatelessWidget {
  const ReadingChoices({super.key});
  static final sizes = {
    .92: 'Small',
    1.0: 'Medium',
    1.2: 'Large',
    1.35: 'Larger',
  };
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    final look = style.settings;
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
          {for (final way in ReadingWay.values) way: way.label},
          look.way,
          (v) => style.change((s) => s.chooseWay(v)),
        ),
        gap(space),
        ReadingChoice(
          context.words.readerTheme,
          context.words.setupThemeNote,
          {
            for (final appearance in Appearance.values)
              appearance: appearance.label,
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
          text(subtitle, 14, color: muted),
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

class _PaceChoice extends StatelessWidget {
  const _PaceChoice();
  @override
  Widget build(BuildContext context) {
    final style = StyleScope.of(context)!;
    return ReadingChoice(
      context.words.settingsReadingSpeed,
      context.words.settingsReadingSpeedNote,
      {for (final speed in ReadingPace.choices) speed: '$speed words a minute'},
      style.settings.pace.wpm,
      (v) => style.change((s) => s.setPace(v)),
    );
  }
}
