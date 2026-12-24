import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/reader_slider.dart';
import 'display_options.dart';
import 'hyphenation.dart';
import 'i18n/language.dart';
import 'page_type.dart';
import 'paragraph_run.dart';
import 'phone_layout.dart';
import 'reading_session.dart';
import 'settings/phone_rows.dart';
import 'spacing_options.dart';

class PageTypography extends StatelessWidget {
  const PageTypography(this.reader, {this.fullSheet = false, super.key});
  final bool fullSheet;
  final ReadingSession reader;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final look = reader.look;
    final stored = look.get('font') ?? 'newsreader';
    final choices = spacingChoices(look, w);
    Widget toggle(String label, String key, bool value) {
      void set(bool v) => reader.adjust(key, v ? 'on' : 'off');
      return PhoneToggle(label, value, set);
    }

    final typeRows = <Widget>[
      FutureBuilder(
        future: reader.fonts?.ensure(),
        builder: (c, data) => LayoutChoice(
          w.settingsTypeface,
          reader.fonts?.catalog?.current(stored) ?? stored,
          {
            'newsreader': 'Newsreader',
            'inter': 'Inter',
            if (data.hasData)
              for (final name in data.data!.families.keys) 'font:$name': name,
          },
          (value) => reader.adjust('font', value),
          typeface: true,
        ),
      ),
      toggle(w.clientDropCaps, 'dropCaps', look.dropCaps),
      toggle(w.clientJustifyText, 'justify', look.justify),
      if (androidHyphenation)
        toggle(w.readerHyphenation, 'hyphens', look.hyphens),
    ];
    final spacingRows = <Widget>[
      for (final kind in Spacing.values)
        _spacing(context, kind, choices[kind.key]!),
    ];
    Widget reset(String title, VoidCallback run) => PhoneRow(
      title,
      disclosure: false,
      tint: Tones.of(context).accent,
      onTap: run,
    );
    final defaults = [
      reset(w.clientMakeDefault, () => reader.defaults(promote: true)),
      reset(w.clientUseDeviceDefaults, reader.defaults),
    ];
    if (fullSheet) {
      final palette = PageTone.of(context, reader).palette(context);
      return PhoneLayout(
        background: palette.background,
        ink: palette.ink,
        preview: _Preview(reader, pinned: true),
        children: [
          LayoutOptions(w.settingsText, typeRows),
          LayoutOptions(w.readerPageLayout, spacingRows),
          if (look.customized) PhoneGroup(defaults, elevated: true),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Preview(reader),
        gap(14),
        PhoneGroup(typeRows, elevated: true),
        PhoneGroup(spacingRows, elevated: true),
        if (look.customized) PhoneGroup(defaults, elevated: true),
      ],
    );
  }

  Widget _spacing(
    BuildContext context,
    Spacing kind,
    (String, String, Map<String, String>) choice,
  ) {
    final (label, raw, options) = choice;
    final w = context.words;
    final chosen = kind.choice(raw, options);
    final value = kind.value(reader.look).clamp(kind.low, kind.high);
    void set(double v) => reader.adjust(kind.key, kind.store(v));
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutChoice(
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
              activeColor: Tones.of(context).ink,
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
  const _Preview(this.reader, {this.pinned = false});
  final bool pinned;
  final ReadingSession reader;

  TextSpan _sample(BuildContext context, TextStyle style) {
    final source = reader.text;
    final visible = reader.visiblePage;
    if (visible == null ||
        visible.start < 0 ||
        visible.end > source.length ||
        visible.start >= visible.end) {
      return TextSpan(text: context.words.settingsPreviewText, style: style);
    }
    final page = source.substring(visible.start, visible.end);
    final body = page
        .split(RegExp(r'\n\s*\n'))
        .firstWhere((part) => part.trim().length >= 36, orElse: () => page)
        .trim();
    if (body.isEmpty) {
      return TextSpan(text: context.words.settingsPreviewText, style: style);
    }
    if (!pinned) {
      final excerpt = body.replaceAll(RegExp(r'\s+'), ' ').characters.take(140);
      return TextSpan(text: excerpt.toString(), style: style);
    }
    final first = page.indexOf(body);
    final start = visible.start + first;
    final count = page.substring(first).characters.take(240).toString().length;
    final look = reader.look;
    final markup = reader.markup;
    return ParagraphRun(
      source,
      start,
      start + count,
      style,
      markup,
      titleStyle: chapterTitleStyle(style),
      gap: look.paragraphGap ?? .9,
      indent: look.indent,
      dropCaps: look.dropCaps,
      opening: markup?.firstBody ?? 0,
    ).span;
  }

  @override
  Widget build(BuildContext context) {
    final look = reader.look;
    final tone = PageTone.of(context, reader).palette(context);
    final style = pageTextStyle(context, reader);
    final span = _sample(context, style);
    final align = look.justify ? TextAlign.justify : TextAlign.start;
    final solid =
        AccessScope.opaque(context) ||
        Tones.of(context) == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    Widget passage(int? lines) => Text.rich(
      span,
      style: style,
      textAlign: align,
      maxLines: lines,
      overflow: lines == null ? TextOverflow.clip : TextOverflow.ellipsis,
    );
    return Container(
      padding: EdgeInsets.symmetric(
        vertical: pinned ? 0 : 18,
        horizontal: pinned
            ? look
                  .pageMargin(true)
                  .clamp(8.0, MediaQuery.sizeOf(context).width * .22)
            : look.pageMargin(true).clamp(12, 50),
      ),
      decoration: pinned ? null : pane(radius: 19, fill: tone.background),
      child: pinned && solid
          ? LayoutBuilder(
              builder: (context, bounds) {
                final painter = TextPainter(
                  text: span,
                  textDirection: Directionality.of(context),
                  textAlign: align,
                  textScaler: MediaQuery.textScalerOf(context),
                )..layout(maxWidth: bounds.maxWidth);
                final count = painter
                    .computeLineMetrics()
                    .takeWhile(
                      (line) =>
                          line.baseline + line.descent <= bounds.maxHeight,
                    )
                    .length;
                painter.dispose();
                return passage(count == 0 ? 1 : count);
              },
            )
          : passage(pinned ? null : 4),
    );
  }
}
