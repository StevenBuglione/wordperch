import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/reader_slider.dart';
import '../ui/wp_glyph.dart';
import 'display_options.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'reading_session.dart';
import 'spacing_options.dart';

class PageTypography extends StatelessWidget {
  const PageTypography(this.reader, {super.key});
  final ReadingSession reader;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final look = reader.look;
    final stored = look.get('font') ?? 'newsreader';
    final choices = spacingChoices(look, w);
    Widget toggle(String label, String key, bool value) =>
        SwitchListTile.adaptive(
          title: text(label, 16),
          value: value,
          onChanged: (v) => reader.adjust(key, v ? 'on' : 'off'),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Preview(reader),
        gap(14),
        _Group([
          FutureBuilder(
            future: reader.fonts?.ensure(),
            builder: (c, data) => _Choice(
              w.settingsTypeface,
              reader.fonts?.catalog?.current(stored) ?? stored,
              {
                'newsreader': 'Newsreader',
                'inter': 'Inter',
                if (data.hasData)
                  for (final name in data.data!.families.keys)
                    'font:$name': name,
              },
              (value) => reader.adjust('font', value),
            ),
          ),
          toggle(w.clientDropCaps, 'dropCaps', look.dropCaps),
          toggle(w.clientJustifyText, 'justify', look.justify),
          if (androidHyphenation)
            toggle(w.readerHyphenation, 'hyphens', look.hyphens),
        ]),
        gap(14),
        _Group([
          for (final kind in Spacing.values)
            _spacing(w, kind, choices[kind.key]!),
        ]),
        if (look.customized) ...[
          gap(14),
          _Group([
            TextButton(
              onPressed: () => reader.defaults(promote: true),
              child: Text(w.clientMakeDefault),
            ),
            TextButton(
              onPressed: reader.defaults,
              child: Text(w.clientUseDeviceDefaults),
            ),
          ]),
        ],
      ],
    );
  }

  Widget _spacing(
    ReaderStrings w,
    Spacing kind,
    (String, String, Map<String, String>) choice,
  ) {
    final (label, raw, options) = choice;
    final chosen = kind.choice(raw, options);
    final value = kind.value(reader.look).clamp(kind.low, kind.high);
    void set(double v) => reader.adjust(kind.key, kind.store(v));
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Choice(
          label,
          chosen,
          {...options, 'custom': w.readerCustom},
          (key) => key == 'custom' ? set(value) : reader.adjust(kind.key, key),
          detail: chosen == 'custom' ? kind.format(w, value) : null,
        ),
        if (chosen == 'custom')
          Semantics(
            label: label,
            child: ReaderSlider(
              divisions: ((kind.high - kind.low) / kind.step).round(),
              min: kind.low,
              max: kind.high,
              value: value,
              onChanged: set,
              semanticFormatterCallback: (v) => kind.format(w, v),
            ),
          ),
      ],
    );
  }
}

class _Preview extends StatelessWidget {
  const _Preview(this.reader);
  final ReadingSession reader;

  @override
  Widget build(BuildContext context) {
    final look = reader.look;
    final tone = PageTone.of(reader);
    final visible = reader.visiblePage;
    final page =
        visible != null &&
            visible.start >= 0 &&
            visible.start < visible.end &&
            visible.end <= reader.text.length
        ? reader.text.substring(visible.start, visible.end).trim()
        : '';
    final excerpt = page
        .split(RegExp(r'\n\s*\n'))
        .firstWhere((part) => part.trim().length >= 36, orElse: () => page)
        .replaceAll(RegExp(r'\s+'), ' ')
        .trim()
        .characters
        .take(140)
        .toString();

    final style =
        type(
          19 * look.scale,
          height: 1.45 * look.spacing,
          book: look.serif,
          color: tone.ink,
        ).copyWith(
          fontFamily: reader.pageFamily,
          letterSpacing: look.letters,
          wordSpacing: look.wordSpace,
        );
    return Container(
      padding: EdgeInsets.symmetric(
        vertical: 18,
        horizontal: look.pageMargin(true).clamp(12, 50),
      ),
      decoration: pane(radius: 19, fill: tone.background),
      child: Text(
        excerpt.isEmpty ? context.words.settingsPreviewText : excerpt,
        style: style,
        textAlign: look.justify ? TextAlign.justify : TextAlign.start,
        maxLines: 4,
        overflow: TextOverflow.ellipsis,
      ),
    );
  }
}

class _Group extends StatelessWidget {
  const _Group(this.children);
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Material(
    color: Tones.of(context).control,
    borderRadius: BorderRadius.circular(19),
    clipBehavior: Clip.antiAlias,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (index, row) in children.indexed) ...[
          if (index != 0) const Divider(height: 1, thickness: .5, indent: 16),
          row,
        ],
      ],
    ),
  );
}

class _Choice extends StatelessWidget {
  const _Choice(
    this.title,
    this.value,
    this.options,
    this.select, {
    this.detail,
  });

  final String title, value;
  final Map<String, String> options;
  final ValueChanged<String> select;
  final String? detail;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return PopupMenuButton<String>(
      tooltip: title,
      initialValue: value,
      onSelected: select,
      color: tone.raised,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20)),
      itemBuilder: (c) => [
        for (final entry in options.entries)
          CheckedPopupMenuItem(
            value: entry.key,
            checked: entry.key == value,
            child: text(entry.value, 16),
          ),
      ],
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 15),
        child: Row(
          children: [
            Expanded(flex: 3, child: text(title, 16)),
            gap(8),
            Flexible(
              flex: 2,
              child: text(
                detail ?? options[value] ?? options.values.first,
                15,
                color: muted,
                align: TextAlign.end,
              ),
            ),
            gap(4),
            WpGlyph(Icons.unfold_more_rounded, size: 18, color: tone.secondary),
          ],
        ),
      ),
    );
  }
}
